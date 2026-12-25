//! A second opinion: asks UI Automation the same questions as the app, with
//! code of its own, to know what kind of thing each label is on and what an
//! app says can be used but got none. It keeps kinds and places, never names.

use tagleap_core::geometry::Rect;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
use windows::core::{Interface, Result};

use crate::hands::windows as top_level;

pub struct Part {
    pub kind: UIA_CONTROLTYPE_ID,
    pub rect: Rect,
    pub enabled: bool,
    /// It can be pressed, chosen, opened or written in, says its app.
    pub usable: bool,
}

/// The kinds, in the order of their numbers.
const KINDS: [&str; 39] = [
    "button",
    "calendar",
    "check box",
    "combo box",
    "text field",
    "link",
    "image",
    "list item",
    "list",
    "menu",
    "menu bar",
    "menu item",
    "progress bar",
    "radio button",
    "scroll bar",
    "slider",
    "spinner",
    "status bar",
    "tabs",
    "tab",
    "text",
    "toolbar",
    "tooltip",
    "tree",
    "tree item",
    "custom",
    "group",
    "thumb",
    "table grid",
    "cell",
    "document",
    "split button",
    "window",
    "pane",
    "header",
    "column header",
    "table",
    "title bar",
    "separator",
];

pub fn name_of(kind: UIA_CONTROLTYPE_ID) -> &'static str {
    let place = kind.0 - UIA_ButtonControlTypeId.0;
    KINDS.get(place as usize).copied().unwrap_or("unknown")
}

/// Everything on screen in that window and in the ones it opened.
pub fn read(window: HWND) -> std::result::Result<Vec<Part>, String> {
    let process = |window| {
        let mut id = 0;
        // SAFETY: `id` outlives the call.
        unsafe { GetWindowThreadProcessId(window, Some(&mut id)) };
        id
    };
    let ours = process(window);
    // Menus are windows of their own, in front of their app. What is behind,
    // like the desktop behind Explorer, is another matter.
    let mut family = top_level(|other| process(other) == ours);
    if let Some(place) = family.iter().position(|&other| other == window) {
        family.truncate(place + 1);
    }
    let family: Vec<isize> = family.iter().map(|w| w.0 as isize).collect();
    // A thread of its own: UI Automation must not share one with windows.
    let reading = std::thread::spawn(move || {
        // SAFETY: COM is initialised on this thread before it is used, and
        // nothing created here leaves it.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let uia: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
            read_all(&uia, &family)
        }
    });
    let parts = reading.join().map_err(|_| "the reader broke".to_owned())?;
    parts.map_err(|e| format!("UI Automation: {}", e.message()))
}

const PATTERNS: [UIA_PROPERTY_ID; 5] = [
    UIA_IsInvokePatternAvailablePropertyId,
    UIA_IsTogglePatternAvailablePropertyId,
    UIA_IsSelectionItemPatternAvailablePropertyId,
    UIA_IsExpandCollapsePatternAvailablePropertyId,
    UIA_IsRangeValuePatternAvailablePropertyId,
];

/// # Safety
/// COM must be initialised on this thread.
unsafe fn read_all(uia: &IUIAutomation, windows: &[isize]) -> Result<Vec<Part>> {
    // SAFETY: interfaces created and used on this thread.
    unsafe {
        if let Ok(limits) = uia.cast::<IUIAutomation2>() {
            limits.SetConnectionTimeout(2000)?;
            limits.SetTransactionTimeout(10_000)?;
        }
        let request = uia.CreateCacheRequest()?;
        for property in [
            UIA_ControlTypePropertyId,
            UIA_BoundingRectanglePropertyId,
            UIA_IsEnabledPropertyId,
        ]
        .into_iter()
        .chain(PATTERNS)
        {
            request.AddProperty(property)?;
        }
        request.SetTreeScope(TreeScope_Subtree)?;
        let visible = VARIANT::from(false);
        request.SetTreeFilter(&uia.CreatePropertyCondition(UIA_IsOffscreenPropertyId, &visible)?)?;
        request.SetAutomationElementMode(AutomationElementMode_None)?;
        let mut parts = Vec::new();
        for &window in windows {
            // A menu may close meanwhile: what is left still counts.
            let root = uia.ElementFromHandleBuildCache(HWND(window as _), &request);
            let mut stack: Vec<_> = root.into_iter().collect();
            while let Some(element) = stack.pop() {
                parts.extend(part(&element));
                if let Ok(children) = element.GetCachedChildren() {
                    let places = 0..children.Length()?;
                    stack.extend(places.filter_map(|i| children.GetElement(i).ok()));
                }
            }
        }
        Ok(parts)
    }
}

/// # Safety
/// As `read_all`; the element needs its values cached.
unsafe fn part(element: &IUIAutomationElement) -> Result<Part> {
    // SAFETY: as documented above.
    unsafe {
        let kind = element.CachedControlType()?;
        let r = element.CachedBoundingRectangle()?;
        let has = |pattern| {
            let answer = element.GetCachedPropertyValue(pattern);
            answer.is_ok_and(|value| bool::try_from(&value).unwrap_or(false))
        };
        let writes = kind == UIA_EditControlTypeId;
        Ok(Part {
            kind,
            rect: Rect::new(r.left, r.top, r.right, r.bottom),
            enabled: element.CachedIsEnabled()?.as_bool(),
            usable: element.CachedIsEnabled()?.as_bool() && (writes || PATTERNS.into_iter().any(has)),
        })
    }
}

/// Where the entries of the open menus that can be used are.
pub fn menu_items(window: HWND) -> Vec<Rect> {
    let parts = read(window).unwrap_or_default().into_iter();
    let items = parts.filter(|part| part.kind == UIA_MenuItemControlTypeId && part.enabled);
    items.map(|part| part.rect).collect()
}

/// Presses the button with that name, wherever it is. For what other programs
/// ask in front of the one under test.
pub fn answer(name: &'static str) -> bool {
    let pressing = std::thread::spawn(move || -> Result<()> {
        // SAFETY: as in `read`.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let uia: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
            let name = uia.CreatePropertyCondition(UIA_NamePropertyId, &VARIANT::from(name))?;
            let windows = uia
                .GetRootElement()?
                .FindAll(TreeScope_Children, &uia.CreateTrueCondition()?)?;
            for i in 0..windows.Length()? {
                if let Ok(button) = windows.GetElement(i)?.FindFirst(TreeScope_Descendants, &name) {
                    let press: IUIAutomationInvokePattern =
                        button.GetCurrentPatternAs(UIA_InvokePatternId)?;
                    return press.Invoke();
                }
            }
            Err(windows::core::Error::empty())
        }
    });
    pressing.join().is_ok_and(|pressed| pressed.is_ok())
}

/// Why a click was refused: what is at the middle of a place, and everything
/// that says to be there, from the inside out. Kinds and places, no names.
pub fn story(place: Rect) -> String {
    let telling = std::thread::spawn(move || -> Result<String> {
        // SAFETY: as in `read`.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let uia: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
            let walker = uia.RawViewWalker()?;
            let up = |first: IUIAutomationElement| {
                let mut said = String::new();
                let mut current = Some(first);
                for _ in 0..12 {
                    let Some(element) = current else { break };
                    let kind = element.CurrentControlType().unwrap_or_default().0;
                    let r = element.CurrentBoundingRectangle().unwrap_or_default();
                    said += &format!(" < {kind} {},{},{},{}", r.left, r.top, r.right, r.bottom);
                    current = walker.GetParentElement(&element).ok();
                }
                said
            };
            let center = place.center();
            let point = windows::Win32::Foundation::POINT {
                x: center.x,
                y: center.y,
            };
            let mut said = format!("hit{}", up(uia.ElementFromPoint(point)?));
            if let Ok(focused) = uia.GetFocusedElement() {
                said += &format!("; focus{}", up(focused));
            }
            let window = uia.ElementFromPoint(point)?;
            let mut root = window;
            while let Ok(parent) = walker.GetParentElement(&root)
                && walker.GetParentElement(&parent).is_ok()
            {
                root = parent;
            }
            let request = uia.CreateCacheRequest()?;
            request.AddProperty(UIA_BoundingRectanglePropertyId)?;
            request.SetTreeFilter(&uia.RawViewCondition()?)?;
            let all = root.FindAllBuildCache(TreeScope_Descendants, &uia.RawViewCondition()?, &request)?;
            for i in 0..all.Length()? {
                let element = all.GetElement(i)?;
                let r = element.CachedBoundingRectangle()?;
                let rect = Rect::new(r.left, r.top, r.right, r.bottom);
                if rect.intersect(&place).area() * 2 >= rect.area().max(place.area()) {
                    said += &format!("; there{}", up(element));
                }
            }
            Ok(said)
        }
    });
    match telling.join() {
        Ok(Ok(said)) => said,
        Ok(Err(error)) => error.message(),
        Err(_) => "the reader broke".into(),
    }
}

/// The page inside a browser: what is around it is not ours.
/// Browsers draw their own bars as pages too, from the top of the window.
pub fn page(parts: &[Part], window: Rect) -> Option<Rect> {
    let documents = parts.iter().filter(|part| part.kind == UIA_DocumentControlTypeId);
    let below_the_bars = documents.filter(|part| part.rect.top > window.top + 40);
    below_the_bars.map(|part| part.rect).max_by_key(Rect::area)
}
