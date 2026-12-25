//! Whether an element is still the one that showed the label. Lists and pages
//! use the same element for one thing and then for another.

use std::rc::Rc;
use std::sync::Arc;

use tagleap_core::geometry::Rect;
use tagleap_core::hit::tell_apart;
use tagleap_core::session::Refusal;
use tagleap_core::target::ForeignText;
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
        let row = element.row.as_ref();
        let still = row.is_none_or(|row| is_the_same_row(automation, element, row, others));
        // The cell of a table, or a row with the name of another, may say
        // nothing. What is around it does.
        if !still || !has_the_same_neighbours(automation, element, others) {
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
    // A link says where it goes. If no other says the same, that is enough, and
    // the clock at the end of its line may go on.
    let says_it_all = element.kind == UIA_HyperlinkControlTypeId
        && !element.name.as_str().is_empty()
        && !has_namesake(element, others);
    if says_it_all {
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

/// What is written before and after an element, and around what holds it, as far
/// as it takes to tell it from the others with its name. Pages use one "Delete"
/// for a card and then for another, and only the words around it change.
pub(crate) struct Near(Vec<Around>);

/// What each neighbour says, in order.
type Around = Vec<Vec<ForeignText>>;

/// To each side.
const NEIGHBOURS: usize = 2;
/// From a button to its cell, its line, its table and the item that holds it.
const LEVELS: usize = 6;
/// Elements to look at inside a neighbour without a name, like a paragraph.
const INSIDE: usize = 12;

/// Where an element is among its brothers, as it was read.
pub(crate) struct Spot {
    pub brothers: Rc<Vec<IUIAutomationElement>>,
    pub at: usize,
    pub above: Option<Rc<Spot>>,
}

impl Near {
    /// Fills in what is near the elements that need it. `spots` go with them.
    ///
    /// # Safety
    /// The elements must hold a cache, on this thread.
    pub unsafe fn fill(elements: &mut [Element], spots: &[Option<Rc<Spot>>]) {
        let names: Vec<_> = elements.iter().map(|e| (e.kind.0, e.name.clone())).collect();
        let around = |who: usize, level: usize| {
            let element: &Element = &elements[who];
            if element.writes {
                return Around::new();
            }
            let mut spot = spots[who].as_ref();
            for _ in 0..level {
                spot = spot.and_then(|spot| spot.above.as_ref());
            }
            let Some(spot) = spot else {
                return Around::new();
            };
            let first = spot.at.saturating_sub(NEIGHBOURS);
            let side = spot.brothers.iter().enumerate().skip(first);
            let side = side.take_while(|&(i, _)| i <= spot.at + NEIGHBOURS);
            // SAFETY: as documented above.
            let said = |(_, element)| unsafe { said_when_read(element) };
            side.filter(|&(i, _)| i != spot.at).map(said).collect()
        };
        let known = tell_apart(&names, LEVELS, around);
        for (element, levels) in elements.iter_mut().zip(known) {
            let needed = !levels.is_empty() && !element.writes;
            element.near = needed.then(|| Arc::new(Near(levels)));
        }
    }
}

/// The name of an element or, without one, those of what it holds.
///
/// # Safety
/// The element must hold a cached subtree.
unsafe fn said_when_read(element: &IUIAutomationElement) -> Vec<ForeignText> {
    let mut said = Vec::new();
    let mut stack = vec![element.clone()];
    for _ in 0..INSIDE {
        let Some(element) = stack.pop() else { break };
        // SAFETY: as documented above.
        unsafe {
            let name = name_of(&element);
            if !name.as_str().is_empty() {
                said.push(name);
            } else if let Ok(children) = element.GetCachedChildren() {
                let count = children.Length().unwrap_or(0).min(INSIDE as i32);
                stack.extend((0..count).rev().filter_map(|i| children.GetElement(i).ok()));
            }
        }
    }
    said
}

/// The same, as it is now.
///
/// # Safety
/// On a thread of the multithreaded apartment. The element must hold a cache.
unsafe fn said_now(automation: &Automation, element: &IUIAutomationElement) -> Vec<ForeignText> {
    let walker = &automation.in_sight;
    let mut said = Vec::new();
    let mut stack = vec![(element.clone(), false)];
    for _ in 0..INSIDE {
        let Some((element, has_brothers)) = stack.pop() else {
            break;
        };
        // SAFETY: as documented above.
        unsafe {
            if has_brothers
                && let Ok(next) = walker.GetNextSiblingElementBuildCache(&element, &automation.single)
            {
                stack.push((next, true));
            }
            let name = name_of(&element);
            if !name.as_str().is_empty() {
                said.push(name);
            } else if let Ok(first) = walker.GetFirstChildElementBuildCache(&element, &automation.single) {
                stack.push((first, true));
            }
        }
    }
    said
}

/// Asked only when another one has the same name: the rest are told apart by it.
///
/// # Safety
/// On a thread of the multithreaded apartment.
unsafe fn has_the_same_neighbours(automation: &Automation, element: &Element, others: &[Element]) -> bool {
    let Some(near) = &element.near else {
        return true;
    };
    if !has_namesake(element, others) {
        return true;
    }
    let walker = &automation.in_sight;
    let mut place = element.reference.clone();
    for (level, before) in near.0.iter().enumerate() {
        // SAFETY: as documented above.
        unsafe {
            if level > 0 {
                match walker.GetParentElement(&place) {
                    Ok(parent) => place = parent,
                    // Nothing was above it either.
                    Err(_) => return before.is_empty(),
                }
            }
            if around_now(automation, &place) != *before {
                return false;
            }
        }
    }
    true
}

fn has_namesake(element: &Element, others: &[Element]) -> bool {
    let mut others = others.iter();
    others.any(|other| other.kind == element.kind && other.name == element.name)
}

/// # Safety
/// As `has_the_same_neighbours`.
unsafe fn around_now(automation: &Automation, place: &IUIAutomationElement) -> Around {
    let walker = &automation.in_sight;
    let side = |forward: bool| {
        let mut side = Vec::new();
        let mut current = place.clone();
        while side.len() < NEIGHBOURS {
            // SAFETY: as documented above.
            let next = unsafe {
                if forward {
                    walker.GetNextSiblingElementBuildCache(&current, &automation.single)
                } else {
                    walker.GetPreviousSiblingElementBuildCache(&current, &automation.single)
                }
            };
            let Ok(next) = next else { break };
            // SAFETY: as documented above.
            side.push(unsafe { said_now(automation, &next) });
            current = next;
        }
        side
    };
    let mut around = side(false);
    around.reverse();
    around.extend(side(true));
    around
}
