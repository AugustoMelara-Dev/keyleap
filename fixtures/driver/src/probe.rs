//! Where the time of a reading goes. Prints numbers, checks nothing.

use std::time::Instant;

use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::core::Result;

const ALL: [UIA_PROPERTY_ID; 9] = [
    UIA_NamePropertyId,
    UIA_ControlTypePropertyId,
    UIA_BoundingRectanglePropertyId,
    UIA_IsOffscreenPropertyId,
    UIA_IsEnabledPropertyId,
    UIA_IsKeyboardFocusablePropertyId,
    UIA_IsScrollPatternAvailablePropertyId,
    UIA_RuntimeIdPropertyId,
    UIA_FrameworkIdPropertyId,
];

pub fn run(window: HWND) {
    if let Err(why) = all(window) {
        println!("PROBE {why}");
    }
}

fn all(window: HWND) -> Result<()> {
    const ROUNDS: usize = 25;
    // SAFETY: everything is created and used on this thread, already in COM.
    unsafe {
        let uia: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
        let seen = uia.CreatePropertyCondition(UIA_IsOffscreenPropertyId, &VARIANT::from(false))?;
        let control = uia.ControlViewCondition()?;
        let request = |without: &[UIA_PROPERTY_ID], filter: &IUIAutomationCondition, full: bool| {
            let request = uia.CreateCacheRequest()?;
            for property in ALL.iter().filter(|p| !without.contains(p)) {
                request.AddProperty(*property)?;
            }
            request.SetTreeScope(TreeScope_Subtree)?;
            request.SetTreeFilter(filter)?;
            let mode = if full {
                AutomationElementMode_Full
            } else {
                AutomationElementMode_None
            };
            request.SetAutomationElementMode(mode)?;
            Ok::<_, windows::core::Error>(request)
        };
        let raw = uia.RawViewCondition()?;
        let both = uia.CreateAndCondition(&seen, &control)?;
        let mut cases = vec![("as now".to_owned(), request(&[], &seen, true)?)];
        for property in ALL {
            cases.push((
                format!("without {}", property.0),
                request(&[property], &seen, true)?,
            ));
        }
        let extra = [
            UIA_IsScrollPatternAvailablePropertyId,
            UIA_RuntimeIdPropertyId,
            UIA_FrameworkIdPropertyId,
        ];
        cases.push(("without the last three".into(), request(&extra, &seen, true)?));
        cases.push((
            "only type and place".into(),
            request(
                &[ALL[0], ALL[3], ALL[4], ALL[5], ALL[6], ALL[7], ALL[8]],
                &seen,
                true,
            )?,
        ));
        cases.push(("no references".into(), request(&[], &seen, false)?));
        cases.push(("control view, hidden too".into(), request(&[], &control, true)?));
        cases.push(("control view, visible".into(), request(&[], &both, true)?));
        cases.push(("raw view, hidden too".into(), request(&[], &raw, true)?));
        let mut times = vec![Vec::new(); cases.len()];
        for _ in 0..ROUNDS {
            for ((_, request), times) in cases.iter().zip(&mut times) {
                let started = Instant::now();
                let root = uia.ElementFromHandle(window)?;
                let _ = root.BuildUpdatedCache(request)?;
                times.push(started.elapsed().as_secs_f64() * 1000.0);
            }
        }
        for ((name, _), times) in cases.iter().zip(&mut times) {
            times.sort_by(f64::total_cmp);
            println!(
                "PROBE {:6.1} ms, p95 {:6.1}  {name}",
                times[ROUNDS / 2],
                times[ROUNDS * 19 / 20]
            );
        }
        // Which branches cost, two levels down.
        let walker = uia.CreateTreeWalker(&seen)?;
        let root = uia.ElementFromHandle(window)?;
        branch(&walker, &root, &cases[0].1, 0)
    }
}

unsafe fn count(element: &IUIAutomationElement) -> usize {
    // SAFETY: a cached element of this thread.
    unsafe {
        let Ok(children) = element.GetCachedChildren() else {
            return 1;
        };
        1 + (0..children.Length().unwrap_or(0))
            .filter_map(|i| children.GetElement(i).ok())
            .map(|child| count(&child))
            .sum::<usize>()
    }
}

unsafe fn branch(
    walker: &IUIAutomationTreeWalker,
    parent: &IUIAutomationElement,
    request: &IUIAutomationCacheRequest,
    depth: usize,
) -> Result<()> {
    // SAFETY: as in `all`.
    unsafe {
        let mut next = walker.GetFirstChildElement(parent).ok();
        while let Some(element) = next {
            let mut best = f64::MAX;
            let mut parts = 0;
            for _ in 0..5 {
                let started = Instant::now();
                let built = element.BuildUpdatedCache(request)?;
                best = best.min(started.elapsed().as_secs_f64() * 1000.0);
                parts = count(&built);
            }
            let (class, handle) = (element.CurrentClassName()?, element.CurrentNativeWindowHandle()?);
            println!(
                "PROBE {:indent$}{best:.1} ms, {parts} parts, {class:?}, window {}",
                "",
                !handle.is_invalid(),
                indent = depth * 2
            );
            if depth < 5 && best > 4.0 {
                branch(walker, &element, request, depth + 1)?;
            }
            next = walker.GetNextSiblingElement(&element).ok();
        }
    }
    Ok(())
}
