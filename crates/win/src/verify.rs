//! The central rule: the click lands on the element that showed the label, or
//! it does not happen.

use std::time::Duration;

use keyleap_core::geometry::{Point, Rect};
use keyleap_core::session::Refusal;
use keyleap_core::target::{ForeignText, click_points, fills, link_points};
use windows::Win32::Foundation::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::kinds::{is_pressed_on_its_own, name_of};
use crate::tree::{Automation, Element, Row};
use crate::windows_list::rect_of;

/// Sub-pixel layouts report a pixel more or less from one reading to the next.
const TOLERANCE_PX: i32 = 2;
/// Parents to climb from what is under the point, looking for our element.
const MAX_CLIMB: usize = 24;

fn moved(before: &Rect, now: &Rect) -> bool {
    [
        before.left - now.left,
        before.top - now.top,
        before.right - now.right,
        before.bottom - now.bottom,
    ]
    .iter()
    .any(|difference| difference.abs() > TOLERANCE_PX)
}

/// The element as it is now, if it is still what the label was on.
pub(crate) fn unchanged(
    automation: &Automation,
    element: &Element,
    others: &[Element],
) -> Result<IUIAutomationElement, Refusal> {
    // SAFETY: interfaces of the multithreaded apartment, which is ours.
    unsafe {
        let now = element
            .reference
            .BuildUpdatedCache(&automation.single)
            .map_err(|_| Refusal::Gone)?;
        let rect = now.CachedBoundingRectangle().map_err(|_| Refusal::Gone)?;
        let hidden = now.CachedIsOffscreen().is_ok_and(|hidden| hidden.as_bool());
        // Lists use the same element for one item and then for another.
        let another = now.CachedControlType() != Ok(element.kind) || name_of(&now) != element.name;
        if hidden || another || !IsWindow(Some(element.window)).as_bool() {
            return Err(Refusal::Gone);
        }
        if moved(&element.reported, &rect_of(rect)) {
            return Err(Refusal::Moved);
        }
        if let Some(row) = &element.row
            && !is_the_same_row(automation, element, row, others)
        {
            return Err(Refusal::Gone);
        }
        Ok(now)
    }
}

/// "Delete" says nothing about what it deletes: the row does.
///
/// # Safety
/// On a thread of the multithreaded apartment.
unsafe fn is_the_same_row(automation: &Automation, element: &Element, row: &Row, others: &[Element]) -> bool {
    let same_name = |other: &Element| other.name == row.name && other.is_row();
    let tells_apart = !row.name.as_str().is_empty() && others.iter().filter(|o| same_name(o)).count() < 2;
    if tells_apart && element.is_row() {
        // Its own name, already compared.
        return true;
    }
    // SAFETY: as documented above.
    unsafe {
        let request = if tells_apart {
            &automation.single
        } else {
            &automation.subtree
        };
        row.reference.BuildUpdatedCache(request).is_ok_and(|now| {
            if tells_apart {
                name_of(&now) == row.name
            } else {
                texts(&now) == texts(&row.reference)
            }
        })
    }
}

/// The first names inside a row, in order.
///
/// # Safety
/// The element must hold a cached subtree.
unsafe fn texts(row: &IUIAutomationElement) -> Vec<ForeignText> {
    const ENOUGH: usize = 48;
    let mut found = Vec::new();
    let mut stack = vec![row.clone()];
    while let Some(element) = stack.pop()
        && found.len() < ENOUGH
    {
        // SAFETY: as documented above.
        unsafe {
            found.push(name_of(&element));
            if let Ok(children) = element.GetCachedChildren() {
                let count = children.Length().unwrap_or(0);
                stack.extend((0..count).rev().filter_map(|i| children.GetElement(i).ok()));
            }
        }
    }
    found
}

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
#[derive(Clone, Copy, PartialEq, Eq)]
enum Under {
    Ours,
    Another,
    Unknown,
}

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
        if twin || (click && is_caption_button(element, point)) {
            return Under::Ours;
        }
        let others: Vec<&Element> = others.iter().filter(|o| o.area.contains(point)).collect();
        climb(automation, element, &others, hit, click)
    }
}

/// Whether `hit` is our element or a mere part of it, like the text of a link.
/// A button on a card is not part of the card: it has a life of its own.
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
        let around = if click && element.writes {
            holders(automation, &walker, element)
        } else {
            Vec::new()
        };
        let mut current = hit;
        for _ in 0..MAX_CLIMB {
            if same(&current, &element.reference) || around.iter().any(|holder| same(&current, holder)) {
                return Under::Ours;
            }
            let rect = current.CachedBoundingRectangle().map(rect_of).unwrap_or_default();
            // They were one on top of the other when the label was shown, and
            // got one for both.
            let twins = |other: &&&Element| {
                fills(&rect, &element.area) && fills(&element.area, &rect) && same(&current, &other.reference)
            };
            if click && others.iter().any(|other| twins(&other)) {
                return Under::Ours;
            }
            // One that fills ours is ours with another name: `tidy` gave the
            // two of them a single label.
            if !fills(&rect, &element.area) && !element.is_made_of_parts() {
                let kind = current.CachedControlType().unwrap_or_default();
                let labelled = || others.iter().any(|other| same(&current, &other.reference));
                if (click && is_pressed_on_its_own(kind)) || labelled() {
                    return Under::Another;
                }
            }
            match walker.GetParentElementBuildCache(&current, &automation.single) {
                Ok(parent) => current = parent,
                Err(_) => return Under::Unknown,
            }
        }
        Under::Unknown
    }
}

/// Editors draw their text beside the field where it is written: both are in
/// something of the same size.
///
/// # Safety
/// As `climb`.
unsafe fn holders(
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
