//! Whether an element is still the one that showed the label. Lists and pages
//! use the same element for one thing and then for another.

use std::rc::Rc;

use keyleap_core::geometry::Rect;
use keyleap_core::session::Refusal;
use keyleap_core::target::ForeignText;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::IsWindow;

use crate::kinds::name_of;
use crate::tree::{Automation, Element, Row};
use crate::windows_list::rect_of;

/// Sub-pixel layouts report a pixel more or less from one reading to the next.
const TOLERANCE_PX: i32 = 2;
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
        let still = match &element.row {
            Some(row) => is_the_same_row(automation, element, row, others),
            None => has_the_same_neighbours(automation, element, others),
        };
        if !still {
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
    let itself = |other: &Element| {
        other
            .row
            .as_ref()
            .is_some_and(|r| std::ptr::eq(&raw const **r, row))
    };
    let namesake = |other: &Element| other.is_row() && other.name == row.name && !itself(other);
    let tells_apart = !row.name.as_str().is_empty() && !others.iter().any(namesake);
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

/// What is written right before and after an element, in the closest place where
/// something is. Pages use one "Delete" for a card and then for another, and
/// only the words beside it change.
pub(crate) struct Near {
    /// How many parents up.
    level: usize,
    names: Vec<ForeignText>,
}

/// To each side.
const NEIGHBOURS: usize = 2;
const LEVELS: usize = 4;

/// Where an element is among its brothers, as it was read.
pub(crate) struct Spot {
    pub brothers: Rc<Vec<IUIAutomationElement>>,
    pub at: usize,
    pub above: Option<Rc<Spot>>,
}

impl Near {
    /// # Safety
    /// The elements must hold a cache, on this thread.
    pub unsafe fn of(spot: Option<&Rc<Spot>>) -> Option<Near> {
        let mut spot = spot?;
        for level in 0..LEVELS {
            let first = spot.at.saturating_sub(NEIGHBOURS);
            let around = spot.brothers.iter().enumerate().skip(first);
            let around = around.take_while(|&(i, _)| i <= spot.at + NEIGHBOURS);
            let around = around.filter(|&(i, _)| i != spot.at);
            // SAFETY: as documented above.
            let names: Vec<_> = around.map(|(_, element)| unsafe { name_of(element) }).collect();
            if names.iter().any(|name| !name.as_str().is_empty()) {
                return Some(Near { level, names });
            }
            spot = spot.above.as_ref()?;
        }
        None
    }
}

/// Asked only when another one has the same name: the rest are told apart by it.
///
/// # Safety
/// On a thread of the multithreaded apartment.
unsafe fn has_the_same_neighbours(automation: &Automation, element: &Element, others: &[Element]) -> bool {
    let Some(near) = &element.near else {
        return true;
    };
    if !others
        .iter()
        .any(|o| o.kind == element.kind && o.name == element.name)
    {
        return true;
    }
    let walker = &automation.in_sight;
    // SAFETY: as documented above.
    unsafe {
        let mut place = element.reference.clone();
        for _ in 0..near.level {
            let Ok(parent) = walker.GetParentElement(&place) else {
                return false;
            };
            place = parent;
        }
        let side = |forward: bool| {
            let mut names = Vec::new();
            let mut current = place.clone();
            while names.len() < NEIGHBOURS {
                let next = if forward {
                    walker.GetNextSiblingElementBuildCache(&current, &automation.single)
                } else {
                    walker.GetPreviousSiblingElementBuildCache(&current, &automation.single)
                };
                let Ok(next) = next else { break };
                names.push(name_of(&next));
                current = next;
            }
            names
        };
        let mut names = side(false);
        names.reverse();
        names.extend(side(true));
        names == near.names
    }
}
