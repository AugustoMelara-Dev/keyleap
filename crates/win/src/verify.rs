//! The central rule: the click lands on the element that showed the label, or
//! it does not happen.

use keyleap_core::geometry::{Point, Rect};
use keyleap_core::session::Refusal;
use keyleap_core::target::click_points;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::tree::{Automation, Element};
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

/// A point where a click reaches this element and nothing else.
pub(crate) fn safe_point(automation: &Automation, element: &Element) -> Result<Point, Refusal> {
    // SAFETY: interfaces used on the thread that created them.
    unsafe {
        let now = element
            .reference
            .BuildUpdatedCache(&automation.single)
            .map_err(|_| Refusal::Gone)?;
        let rect = now.CachedBoundingRectangle().map_err(|_| Refusal::Gone)?;
        let hidden = now.CachedIsOffscreen().is_ok_and(|hidden| hidden.as_bool());
        if hidden || !IsWindow(Some(element.window)).as_bool() {
            return Err(Refusal::Gone);
        }
        if moved(&element.reported, &rect_of(rect)) {
            return Err(Refusal::Moved);
        }
    }
    click_points(&element.area)
        .into_iter()
        .find(|&point| is_hit(automation, element, point))
        .ok_or(Refusal::Covered)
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

fn is_hit(automation: &Automation, element: &Element, point: Point) -> bool {
    if window_at(point) != element.window {
        return false;
    }
    // SAFETY: interfaces used on the thread that created them.
    unsafe {
        let Ok(hit) = automation
            .uia
            .ElementFromPointBuildCache(at(point), &automation.single)
        else {
            return false;
        };
        // The frame's own buttons come from another provider, so they are
        // never "the same element" even when they are.
        let twin = hit.CachedControlType().is_ok_and(|kind| kind == element.kind)
            && hit
                .CachedBoundingRectangle()
                .is_ok_and(|rect| !moved(&element.reported, &rect_of(rect)));
        twin || is_inside(automation, element, hit) || is_caption_button(element, point)
    }
}

/// Whether `hit` is our element or something within it, like the text of a link.
///
/// # Safety
/// On the thread that created the interfaces.
unsafe fn is_inside(automation: &Automation, element: &Element, hit: IUIAutomationElement) -> bool {
    // SAFETY: as documented above.
    unsafe {
        let Ok(walker) = automation.uia.RawViewWalker() else {
            return false;
        };
        let mut current = hit;
        for _ in 0..MAX_CLIMB {
            let same = automation.uia.CompareElements(&current, &element.reference);
            if same.is_ok_and(|same| same.as_bool()) {
                return true;
            }
            match walker.GetParentElement(&current) {
                Ok(parent) => current = parent,
                Err(_) => return false,
            }
        }
        false
    }
}

/// Browsers and editors draw their own minimise, maximise and close, and UI
/// Automation answers for the whole window there. The window itself knows.
fn is_caption_button(element: &Element, point: Point) -> bool {
    if element.kind != UIA_ButtonControlTypeId {
        return false;
    }
    let position = LPARAM(((point.y as u16 as isize) << 16) | point.x as u16 as isize);
    let mut answer = 0usize;
    // SAFETY: a plain message with a time limit; `answer` outlives the call.
    let replied = unsafe {
        SendMessageTimeoutW(
            element.window,
            WM_NCHITTEST,
            WPARAM(0),
            position,
            SMTO_ABORTIFHUNG,
            100,
            Some(&mut answer),
        )
    };
    let buttons = [HTMINBUTTON, HTMAXBUTTON, HTCLOSE];
    replied.0 != 0 && buttons.contains(&(answer as u32))
}
