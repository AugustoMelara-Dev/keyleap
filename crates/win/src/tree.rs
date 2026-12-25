//! Reads one window in a single trip and keeps what can be clicked.

use std::rc::Rc;
use std::sync::{Arc, Mutex};

use tagleap_core::geometry::Rect;
use tagleap_core::session::Purpose;
use tagleap_core::target::{ForeignText, fills, is_reachable, is_taken};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::core::{Interface, Result};

use crate::kinds::*;
use crate::same::{Near, Spot};
use crate::windows_list::{Visible, class_of, rect_of};

/// The item of a list that an element is in, or is.
pub(crate) struct Row {
    /// With everything inside it cached.
    pub reference: IUIAutomationElement,
    pub name: ForeignText,
}

// SAFETY: created on threads of the multithreaded apartment and used only on
// those, where COM lets any thread call them. A row never changes.
unsafe impl Send for Row {}
// SAFETY: as above.
unsafe impl Sync for Row {}

/// An element and what we knew about it when its label was shown.
#[derive(Clone)]
pub(crate) struct Element {
    pub reference: IUIAutomationElement,
    pub kind: UIA_CONTROLTYPE_ID,
    /// As the app reported it, to notice if it moves.
    pub reported: Rect,
    /// The part inside its window.
    pub area: Rect,
    pub name: ForeignText,
    pub window: HWND,
    pub row: Option<Arc<Row>>,
    /// For the ones outside of rows with a name that others have too.
    pub near: Option<Arc<Near>>,
    /// What holds the tiny field of an editor. What is around its text is still
    /// the place to write in.
    pub writes: bool,
    /// Part of a web page, not of the browser.
    pub in_page: bool,
    in_menu: bool,
}

// SAFETY: as for `Row`; the window handle is a plain number.
unsafe impl Send for Element {}

impl Element {
    pub fn is_row(&self) -> bool {
        is_item(self.kind)
    }

    /// A click on the arrow of a list box is a click on the list box.
    pub fn is_made_of_parts(&self) -> bool {
        [
            UIA_ComboBoxControlTypeId,
            UIA_SpinnerControlTypeId,
            UIA_SplitButtonControlTypeId,
            UIA_SliderControlTypeId,
        ]
        .contains(&self.kind)
    }
}

pub(crate) struct Reading {
    pub elements: Vec<Element>,
    /// A browser that is still building its page answers with an empty one.
    pub incomplete: bool,
}

/// UI Automation with its requests prepared. Lives on one MTA thread.
pub(crate) struct Automation {
    pub uia: IUIAutomation,
    pub subtree: IUIAutomationCacheRequest,
    /// The same, and whether each panel has somewhere to scroll to.
    panels: IUIAutomationCacheRequest,
    menu_item: IUIAutomationCondition,
    pub single: IUIAutomationCacheRequest,
    /// Only where it is, without a way to ask it for more: the cheapest one.
    place: IUIAutomationCacheRequest,
    /// Goes through the same elements that `subtree` reads.
    pub in_sight: IUIAutomationTreeWalker,
}

/// How long an app may take to hand over an element, and then its contents.
const CONNECTION_LIMIT_MS: u32 = 1000;
const TRANSACTION_LIMIT_MS: u32 = 2500;

impl Automation {
    pub fn new() -> Result<Self> {
        /// Two threads preparing it at the same time make one of them fail.
        static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
        let _turn = ONE_AT_A_TIME.lock();
        // SAFETY: COM is initialised once per worker thread, before anything
        // else, and every interface stays on that thread.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let uia: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
            if let Ok(limits) = uia.cast::<IUIAutomation2>() {
                // Without them it still works, and Esc still cancels.
                let _ = limits.SetConnectionTimeout(CONNECTION_LIMIT_MS);
                let _ = limits.SetTransactionTimeout(TRANSACTION_LIMIT_MS);
            }
            let subtree = request(&uia)?;
            subtree.SetTreeScope(TreeScope_Subtree)?;
            let seen = uia.CreatePropertyCondition(UIA_IsOffscreenPropertyId, &VARIANT::from(false))?;
            subtree.SetTreeFilter(&seen)?;
            let in_sight = uia.CreateTreeWalker(&seen)?;
            let panels = subtree.Clone()?;
            for property in [
                UIA_ScrollVerticallyScrollablePropertyId,
                UIA_ScrollVerticalViewSizePropertyId,
                UIA_ScrollHorizontallyScrollablePropertyId,
                UIA_ScrollHorizontalViewSizePropertyId,
            ] {
                panels.AddProperty(property)?;
            }
            let single = request(&uia)?;
            single.SetTreeScope(TreeScope_Element)?;
            let place = uia.CreateCacheRequest()?;
            place.AddProperty(UIA_BoundingRectanglePropertyId)?;
            place.SetTreeScope(TreeScope_Element)?;
            place.SetAutomationElementMode(AutomationElementMode_None)?;
            let kind = VARIANT::from(UIA_MenuItemControlTypeId.0);
            let menu_item = uia.CreatePropertyCondition(UIA_ControlTypePropertyId, &kind)?;
            Ok(Automation {
                uia,
                subtree,
                panels,
                single,
                place,
                in_sight,
                menu_item,
            })
        }
    }

    /// Where the entries of a menu are now. They move while it unfolds.
    pub fn menu_items(&self, window: HWND) -> Result<(Vec<Rect>, usize)> {
        // SAFETY: interfaces used on a thread of their apartment.
        unsafe {
            let root = self.uia.ElementFromHandle(window)?;
            let items = root.FindAllBuildCache(TreeScope_Subtree, &self.menu_item, &self.single)?;
            let count = items.Length()?;
            let seen = (0..count).filter_map(|i| {
                let item = items.GetElement(i).ok()?;
                let hidden = item.CachedIsOffscreen().is_ok_and(|hidden| hidden.as_bool());
                let place = item.CachedBoundingRectangle().ok()?;
                (!hidden).then(|| rect_of(place))
            });
            let seen: Vec<Rect> = seen.collect();
            let hidden = count as usize - seen.len();
            Ok((seen, hidden))
        }
    }

    /// The place of what is drawn at the middle of an element.
    fn drawn_at(&self, element: &Element) -> Option<Rect> {
        let center = element.area.center();
        let point = POINT {
            x: center.x,
            y: center.y,
        };
        let started = std::time::Instant::now();
        // SAFETY: as in `read`.
        let hit = unsafe {
            self.uia
                .ElementFromPointBuildCache(point, &self.place)
                .and_then(|hit| hit.CachedBoundingRectangle())
        };
        eprintln!(
            "HIT {:?} kind {} {:?} -> {hit:?}",
            started.elapsed(),
            element.kind.0,
            element.reported
        );
        hit.ok().map(rect_of)
    }

    /// Browsers report buttons over the page that they are not showing.
    fn is_there(&self, element: &Element) -> bool {
        // Itself or a part of it.
        self.drawn_at(element)
            .is_some_and(|place| element.reported.encloses(&place))
    }

    /// Edge keeps a button that it does not use under the one of its corner.
    fn is_under_another(&self, element: &Element, all: &[Element]) -> bool {
        let button = |e: &Element| e.kind == UIA_ButtonControlTypeId && !e.in_page;
        let same_place = |other: &&Element| {
            button(other)
                && other.reported != element.reported
                && fills(&other.area, &element.area)
                && fills(&element.area, &other.area)
        };
        let Some(other) = all.iter().find(same_place).filter(|_| button(element)) else {
            return false;
        };
        self.drawn_at(element)
            .is_some_and(|place| other.reported.encloses(&place) && !element.reported.encloses(&place))
    }

    /// `screens` are the monitors: a window may hang out of all of them.
    pub fn read(&self, visible: &Visible, screens: &[Rect], purpose: Purpose) -> Result<Reading> {
        let mut walk = Walk {
            visible,
            screens,
            purpose,
            elements: Vec::new(),
            spots: Vec::new(),
            maybe: Vec::new(),
            pages: Vec::new(),
            full_pages: 0,
        };
        // SAFETY: interfaces created and used on this thread.
        unsafe {
            // Asked for again every time: VS Code replaces its root as it starts.
            let root = self.uia.ElementFromHandle(visible.window)?;
            let request = match purpose {
                Purpose::Click => &self.subtree,
                Purpose::Scroll => &self.panels,
            };
            walk.visit(&root.BuildUpdatedCache(request)?);
            Near::fill(&mut walk.elements, &walk.spots);
        }
        // Firefox does not say what scrolls.
        if walk.elements.is_empty() {
            walk.elements = walk.maybe;
        }
        let class = class_of(visible.window);
        // Firefox answers for its menus with its whole window, page included.
        let of_menu = |e: &Element| e.in_menu && !e.in_page;
        let menu_only = class.starts_with("Mozilla")
            && class != "MozillaWindowClass"
            && walk.elements.iter().any(of_menu);
        if menu_only {
            walk.elements.retain(of_menu);
            walk.pages.clear();
            walk.full_pages = 0;
        }
        let missing: Vec<bool> = walk
            .elements
            .iter()
            .map(|element| {
                let center = element.area.center();
                let over_page = !element.in_page && walk.pages.iter().any(|p| p.contains(center));
                is_missing_icon(element, &walk.elements)
                    || self.is_under_another(element, &walk.elements)
                    || (over_page && !self.is_there(element))
            })
            .collect();
        let mut missing = missing.into_iter();
        walk.elements.retain(|_| !missing.next().unwrap_or(false));
        let pressed = |e: &&Element| is_pressed_on_its_own(e.kind);
        let controls: Vec<Rect> = walk.elements.iter().filter(pressed).map(|e| e.area).collect();
        walk.elements.retain(|e| {
            let holds_others = e.kind == UIA_GroupControlTypeId && !e.writes;
            !(purpose == Purpose::Click && holds_others && is_taken(&e.area, &controls))
        });
        let browser = class.starts_with("Chrome_WidgetWin") || class == "MozillaWindowClass";
        Ok(Reading {
            incomplete: walk.full_pages < walk.pages.len() || (browser && walk.pages.is_empty()),
            elements: walk.elements,
        })
    }
}

/// # Safety
/// COM must be initialised on this thread.
unsafe fn request(uia: &IUIAutomation) -> Result<IUIAutomationCacheRequest> {
    // SAFETY: as documented above.
    unsafe {
        let request = uia.CreateCacheRequest()?;
        for property in [
            UIA_NamePropertyId,
            UIA_ControlTypePropertyId,
            UIA_BoundingRectanglePropertyId,
            UIA_IsOffscreenPropertyId,
            UIA_IsEnabledPropertyId,
            UIA_IsKeyboardFocusablePropertyId,
            UIA_IsScrollPatternAvailablePropertyId,
            UIA_RuntimeIdPropertyId,
            UIA_FrameworkIdPropertyId,
        ] {
            request.AddProperty(property)?;
        }
        request.SetAutomationElementMode(AutomationElementMode_Full)?;
        Ok(request)
    }
}

struct Walk<'a> {
    visible: &'a Visible,
    screens: &'a [Rect],
    purpose: Purpose,
    elements: Vec<Element>,
    /// Where each one of them is.
    spots: Vec<Option<Rc<Spot>>>,
    /// What may scroll, for when nothing says that it does.
    maybe: Vec<Element>,
    pages: Vec<Rect>,
    full_pages: usize,
}

/// Deeper than any real window. Guards the stack against a broken app.
const MAX_DEPTH: usize = 400;

impl Walk<'_> {
    /// # Safety
    /// The element must hold a cached subtree, on this thread.
    unsafe fn visit(&mut self, root: &IUIAutomationElement) {
        let start = Place {
            row: None,
            in_line: false,
            spot: None,
            clip: self.visible.area,
            holder: None,
            in_page: false,
            in_menu: false,
        };
        let mut stack = vec![(root.clone(), start, 0)];
        while let Some((element, mut place, depth)) = stack.pop() {
            // SAFETY: as documented above.
            unsafe {
                let kind = element.CachedControlType().unwrap_or_default();
                let children: Vec<_> = element
                    .GetCachedChildren()
                    .and_then(|all| (0..all.Length()?).map(|i| all.GetElement(i)).collect())
                    .unwrap_or_default();
                // The cells of a table are items too, but it is the line that says
                // what a button in one of them is for.
                let cell = place.in_line && kind == UIA_DataItemControlTypeId;
                if is_item(kind) && !cell {
                    place.row = Some(Arc::new(Row {
                        reference: element.clone(),
                        name: name_of(&element),
                    }));
                }
                if kind == UIA_DataItemControlTypeId {
                    place.in_line = true;
                } else if [UIA_TableControlTypeId, UIA_DataGridControlTypeId].contains(&kind) {
                    place.in_line = false;
                }
                let _ = self.consider(&element, kind, &place, &children);
                if kind == UIA_DocumentControlTypeId {
                    self.pages
                        .push(element.CachedBoundingRectangle().map(rect_of).unwrap_or_default());
                    self.full_pages += usize::from(!children.is_empty());
                    place.in_page = true;
                }
                place.in_menu |= kind == UIA_MenuControlTypeId;
                // Their arrows and thumbs move with the wheel and the letters.
                let whole = [UIA_ScrollBarControlTypeId, UIA_SliderControlTypeId].contains(&kind);
                if depth >= MAX_DEPTH || whole {
                    continue;
                }
                let rect = element.CachedBoundingRectangle().map(rect_of).unwrap_or_default();
                // WPF counts as visible what its panels have scrolled away.
                if !rect.is_empty() && toolkit_of(&element) == "WPF" && says_it_scrolls(&element) {
                    place.clip = place.clip.intersect(&rect);
                }
                if rect.width() >= PANEL && rect.height() >= ONE_LINE {
                    place.holder = Some(element);
                }
                let (brothers, above) = (Rc::new(children), place.spot.take());
                stack.extend(brothers.iter().enumerate().rev().map(|(at, child)| {
                    let spot = Some(Rc::new(Spot {
                        brothers: brothers.clone(),
                        at,
                        above: above.clone(),
                    }));
                    let place = Place {
                        spot,
                        ..place.clone()
                    };
                    (child.clone(), place, depth + 1)
                }));
            }
        }
    }

    /// # Safety
    /// As `visit`.
    unsafe fn consider(
        &mut self,
        element: &IUIAutomationElement,
        mut kind: UIA_CONTROLTYPE_ID,
        place: &Place,
        children: &[IUIAutomationElement],
    ) -> Result<()> {
        // SAFETY: as documented above.
        unsafe {
            let focusable = || element.CachedIsKeyboardFocusable().is_ok_and(|f| f.as_bool());
            // Inside a row, not the row itself.
            let in_row = place.row.is_some() && !is_item(kind);
            let writes = kind == UIA_EditControlTypeId;
            let mut element = element;
            let mut reported = rect_of(element.CachedBoundingRectangle()?);
            // Editors like the one in VS Code write in a field as small as the
            // cursor. What people click, and scroll, is what holds it.
            let holder = place
                .holder
                .as_ref()
                .filter(|_| writes && reported.width().min(reported.height()) < 3 && focusable());
            let (wanted, maybe) = match self.purpose {
                Purpose::Click => {
                    let page = || kind == UIA_DocumentControlTypeId && is_web(element);
                    let column = || in_row && is_column(element, kind);
                    (is_clickable(kind, focusable) && !page() && !column(), false)
                }
                Purpose::Scroll => (holder.is_some() || has_more(element), may_scroll(kind, focusable)),
            };
            if !(wanted || maybe) || !element.CachedIsEnabled()?.as_bool() {
                return Ok(());
            }
            if let Some(holder) = holder {
                element = holder;
                kind = holder.CachedControlType()?;
                reported = rect_of(holder.CachedBoundingRectangle()?);
            }
            let shown =
                own_line(kind, reported, children, toolkit_of(element) == "WPF").intersect(&place.clip);
            let pieces = self.screens.iter().map(|screen| shown.intersect(screen));
            let area = pieces.max_by_key(|piece| piece.area()).unwrap_or(shown);
            if area.is_empty() || !is_reachable(&area, &self.visible.in_front) {
                return Ok(());
            }
            if !wanted && (area.width() < PANEL || area.height() < PANEL) {
                return Ok(());
            }
            let list = if wanted {
                self.spots.push(place.spot.clone());
                &mut self.elements
            } else {
                &mut self.maybe
            };
            list.push(Element {
                reference: element.clone(),
                kind,
                reported,
                area,
                name: name_of(element),
                window: self.visible.window,
                row: place.row.clone(),
                near: None,
                writes: holder.is_some(),
                in_page: place.in_page,
                in_menu: place.in_menu || kind == UIA_MenuItemControlTypeId,
            });
        }
        Ok(())
    }
}

/// What an element inherits from the ones around it.
#[derive(Clone)]
struct Place {
    row: Option<Arc<Row>>,
    /// That row is a line of a table, and no other table is in between.
    in_line: bool,
    spot: Option<Rc<Spot>>,
    /// What the panels around it let see.
    clip: Rect,
    /// The closest one big enough to be clicked.
    holder: Option<IUIAutomationElement>,
    /// Part of a web page, not of the browser.
    in_page: bool,
    in_menu: bool,
}
