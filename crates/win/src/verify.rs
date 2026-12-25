//! The central rule: the click lands on the element that showed the label, or
//! it does not happen.

use std::time::Duration;

use keyleap_core::geometry::Point;
use keyleap_core::hit::{Layer, Under, whose};
use keyleap_core::session::Refusal;
use keyleap_core::target::{click_points, fills, link_points};
use windows::Win32::Foundation::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::kinds::{is_item, is_pressed_on_its_own, name_of};
use crate::tree::{Automation, Element};
use crate::windows_list::rect_of;

/// Parents to climb from what is under the point, looking for our element.
const MAX_CLIMB: usize = 24;

/// Longer than the pages of these tests take to say what is on a point.
const ASK_AGAIN: Duration = Duration::from_millis(25);

/// A point where a click reaches this element and nothing else.
pub(crate) fn safe_point(
    automation: &Automation,
    element: &Element,
    others: &[Element],
) -> Result<Point, Refusal> {
    let ours = |point: Point| under(automation, element, others, point, true) == Under::Ours;
    let points = if element.in_page && element.kind == UIA_HyperlinkControlTypeId {
        link_points(&element.area)
    } else {
        click_points(&element.area)
    };
    // Chromium answers at once with what it knew, or with a guess from the
    // rectangles, and only then asks the page. The first answer may miss what
    // covers the element, or say that there is something where there is not.
    let settled = |point: Point| {
        ours(point);
        (0..2).all(|_| {
            std::thread::sleep(ASK_AGAIN);
            ours(point)
        })
    };
    let reaches = |&point: &Point| {
        if element.in_page {
            settled(point)
        } else {
            ours(point)
        }
    };
    points.into_iter().find(reaches).ok_or(Refusal::Covered)
}

/// A point where the wheel turns this panel and not one inside it. Some apps
/// do not say what is where: then any place that is not of another one will do.
pub(crate) fn wheel_point(automation: &Automation, panel: &Element, others: &[Element]) -> Option<Point> {
    let points = click_points(&panel.area);
    let mut unknown = None;
    for point in points {
        match under(automation, panel, others, point, false) {
            Under::Ours => return Some(point),
            Under::Unknown => unknown = unknown.or(Some(point)),
            Under::Another => {}
        }
    }
    unknown
}

/// The top-level window a click on this point would reach.
pub(crate) fn window_at(point: Point) -> HWND {
    // SAFETY: handles and plain values only.
    unsafe { GetAncestor(WindowFromPoint(at(point)), GA_ROOT) }
}

fn at(point: Point) -> POINT {
    POINT {
        x: point.x,
        y: point.y,
    }
}

/// What a click on a point would reach.
fn under(automation: &Automation, element: &Element, others: &[Element], point: Point, click: bool) -> Under {
    if window_at(point) != element.window {
        return Under::Another;
    }
    // SAFETY: interfaces of the multithreaded apartment, which is ours.
    unsafe {
        let Ok(hit) = automation
            .uia
            .ElementFromPointBuildCache(at(point), &automation.single)
        else {
            return Under::Unknown;
        };
        let place = hit.CachedBoundingRectangle().map(rect_of).unwrap_or_default();
        // The frame's own buttons come from another provider, so they are
        // never "the same element" even when they are. Inside the window that
        // would let a new button with the same name pass for the old one.
        let twin = click
            && !element.in_page
            && is_in_frame(element, point)
            && hit.CachedControlType() == Ok(element.kind)
            && !element.name.as_str().is_empty()
            && name_of(&hit) == element.name
            && (fills(&place, &element.reported) || fills(&element.reported, &place));
        if twin || (click && !element.in_page && is_caption_button(element, point)) {
            return Under::Ours;
        }
        let others: Vec<&Element> = others.iter().filter(|o| o.area.contains(point)).collect();
        climb(automation, element, &others, hit, click)
    }
}

/// The elements from `hit` to the top, and what each one means for a click.
///
/// # Safety
/// On a thread of the multithreaded apartment. `hit` must hold a cache.
unsafe fn climb(
    automation: &Automation,
    element: &Element,
    others: &[&Element],
    hit: IUIAutomationElement,
    click: bool,
) -> Under {
    // SAFETY: as documented above.
    unsafe {
        let Ok(walker) = automation.uia.RawViewWalker() else {
            return Under::Unknown;
        };
        let same = |a: &IUIAutomationElement, b: &IUIAutomationElement| {
            automation
                .uia
                .CompareElements(a, b)
                .is_ok_and(|same| same.as_bool())
        };
        // Some answer for the whole of a button in two halves, never for one.
        if click
            && hit.CachedControlType() == Ok(UIA_SplitButtonControlTypeId)
            && walker
                .GetParentElement(&element.reference)
                .is_ok_and(|parent| same(&parent, &hit))
        {
            return Under::Ours;
        }
        // Only what is around ours, never what is beside it: of two in the same
        // place, one covers the other.
        let around = if click && (element.writes || others.iter().any(|o| is_twin(o, element))) {
            wrappers(automation, &walker, element)
        } else {
            Vec::new()
        };
        let layer = |current: &IUIAutomationElement| {
            let ours = same(current, &element.reference);
            let known = others.iter().find(|other| same(current, &other.reference));
            let wraps_ours = around.iter().any(|wrapper| same(current, wrapper));
            let rect = current.CachedBoundingRectangle().map(rect_of).unwrap_or_default();
            let kind = current.CachedControlType().unwrap_or_default();
            let pressed = click && is_pressed_on_its_own(kind);
            // A list box is made of a field and buttons that do what it does.
            // But a button with a label of its own is for something else, and
            // so may be any in a page, like the one that removes a choice.
            let halves = element.kind == UIA_SplitButtonControlTypeId;
            let own = if element.is_made_of_parts() {
                pressed && (element.in_page || (known.is_some() && !halves))
            } else {
                pressed || known.is_some()
            };
            let expected = || {
                let name = name_of(current);
                let as_it_was = known.is_some_and(|known| known.name == name);
                // Two of them with the same place: nobody knows which was on top.
                let rival = |o: &&Element| {
                    is_twin(o, element) && is_pressed_on_its_own(o.kind) && !is_item(o.kind) && o.name != name
                };
                name == element.name || (as_it_was && !others.iter().any(rival))
            };
            Layer {
                ours,
                wraps_ours: wraps_ours && (element.writes || known.is_some()),
                control: !ours && !wraps_ours && own,
                fills: fills(&rect, &element.area),
                expected: !click || expected(),
            }
        };
        let mut next = Some(hit);
        let layers = std::iter::from_fn(|| {
            let current = next.take()?;
            let layer = layer(&current);
            next = walker
                .GetParentElementBuildCache(&current, &automation.single)
                .ok();
            Some(layer)
        });
        whose(layers.take(MAX_CLIMB))
    }
}

/// In the same place, so both got one label.
fn is_twin(other: &Element, element: &Element) -> bool {
    fills(&other.area, &element.area) && fills(&element.area, &other.area)
}

/// What is around an element with its same size. Editors draw their text there,
/// beside the field where it is written.
///
/// # Safety
/// As `climb`.
unsafe fn wrappers(
    automation: &Automation,
    walker: &IUIAutomationTreeWalker,
    element: &Element,
) -> Vec<IUIAutomationElement> {
    const LEVELS: usize = 4;
    let mut found = Vec::new();
    let mut current = element.reference.clone();
    for _ in 0..LEVELS {
        // SAFETY: as documented above.
        let next = unsafe { walker.GetParentElementBuildCache(&current, &automation.single) };
        let Ok(parent) = next else {
            break;
        };
        // SAFETY: as documented above.
        let rect = unsafe { parent.CachedBoundingRectangle() };
        if !fills(&element.reported, &rect.map(rect_of).unwrap_or_default()) {
            break;
        }
        found.push(parent.clone());
        current = parent;
    }
    found
}

/// Browsers and editors draw their own minimise, maximise and close, and UI
/// Automation answers for the whole window there. The window itself knows.
fn is_caption_button(element: &Element, point: Point) -> bool {
    let buttons = [HTMINBUTTON, HTMAXBUTTON, HTCLOSE];
    element.kind == UIA_ButtonControlTypeId && frame_says(element, point, |part| buttons.contains(&part))
}

/// The title bar, its buttons and the menu bar of old programs.
fn is_in_frame(element: &Element, point: Point) -> bool {
    let inside = [HTCLIENT, HTNOWHERE, HTTRANSPARENT as u32];
    frame_says(element, point, |part| !inside.contains(&part))
}

fn frame_says(element: &Element, point: Point, wanted: impl Fn(u32) -> bool) -> bool {
    // SAFETY: a handle and a plain value. It is ours: `under` checked its root.
    let inner = unsafe { WindowFromPoint(at(point)) };
    // Terminal keeps its title bar in a window of its own.
    [element.window, inner]
        .iter()
        .any(|&window| part_of_frame(window, point).is_some_and(&wanted))
}

/// What part of its frame a window says that a point is.
pub(crate) fn part_of_frame(window: HWND, point: Point) -> Option<u32> {
    let position = LPARAM(((point.y as u16 as isize) << 16) | point.x as u16 as isize);
    let mut answer = 0usize;
    // SAFETY: a plain message with a time limit; `answer` outlives the call.
    let replied = unsafe {
        SendMessageTimeoutW(
            window,
            WM_NCHITTEST,
            WPARAM(0),
            position,
            SMTO_ABORTIFHUNG,
            100,
            Some(&mut answer),
        )
    };
    (replied.0 != 0).then_some(answer as u32)
}
