//! Reads one window in a single trip and keeps what can be clicked.

use std::sync::{Arc, Mutex};

use keyleap_core::geometry::Rect;
use keyleap_core::session::Purpose;
use keyleap_core::target::{ForeignText, is_reachable, is_taken};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::{HTCAPTION, HTTOP, HTTOPLEFT};
use windows::core::{Interface, Result};

use crate::verify::part_of_frame;
use crate::windows_list::{Visible, area_of, class_of, rect_of};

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
    /// A place to write in. What is around its text is still the place.
    pub writes: bool,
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
    menu_item: IUIAutomationCondition,
    pub single: IUIAutomationCacheRequest,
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
            subtree.SetTreeFilter(
                &uia.CreatePropertyCondition(UIA_IsOffscreenPropertyId, &VARIANT::from(false))?,
            )?;
            let single = request(&uia)?;
            single.SetTreeScope(TreeScope_Element)?;
            let kind = VARIANT::from(UIA_MenuItemControlTypeId.0);
            let menu_item = uia.CreatePropertyCondition(UIA_ControlTypePropertyId, &kind)?;
            Ok(Automation {
                uia,
                subtree,
                single,
                menu_item,
            })
        }
    }

    /// Where the entries of a menu are now. They move while it unfolds.
    pub fn menu_items(&self, window: HWND) -> Result<Vec<Rect>> {
        // SAFETY: interfaces used on a thread of their apartment.
        unsafe {
            let root = self.uia.ElementFromHandle(window)?;
            let items = root.FindAllBuildCache(TreeScope_Subtree, &self.menu_item, &self.single)?;
            let seen = (0..items.Length()?).filter_map(|i| {
                let item = items.GetElement(i).ok()?;
                let hidden = item.CachedIsOffscreen().is_ok_and(|hidden| hidden.as_bool());
                let place = item.CachedBoundingRectangle().ok()?;
                (!hidden).then(|| rect_of(place))
            });
            Ok(seen.collect())
        }
    }

    /// `screens` are the monitors: a window may hang out of all of them.
    pub fn read(&self, visible: &Visible, screens: &[Rect], purpose: Purpose) -> Result<Reading> {
        let mut walk = Walk {
            visible,
            screens,
            purpose,
            elements: Vec::new(),
            maybe: Vec::new(),
            pages: 0,
            full_pages: 0,
        };
        // SAFETY: interfaces created and used on this thread.
        unsafe {
            // Asked for again every time: VS Code replaces its root as it starts.
            let root = self.uia.ElementFromHandle(visible.window)?;
            walk.visit(&root.BuildUpdatedCache(&self.subtree)?);
        }
        // Firefox does not say what scrolls.
        if walk.elements.is_empty() {
            walk.elements = walk.maybe;
        }
        walk.elements.retain(|element| !is_missing_icon(element));
        let pressed = |e: &&Element| is_pressed_on_its_own(e.kind);
        let controls: Vec<Rect> = walk.elements.iter().filter(pressed).map(|e| e.area).collect();
        walk.elements.retain(|e| {
            let holds_others = e.kind == UIA_GroupControlTypeId && !e.writes;
            !(purpose == Purpose::Click && holds_others && is_taken(&e.area, &controls))
        });
        let class = class_of(visible.window);
        let browser = class.starts_with("Chrome_WidgetWin") || class == "MozillaWindowClass";
        Ok(Reading {
            incomplete: walk.full_pages < walk.pages || (browser && walk.pages == 0),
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
    /// What may scroll, for when nothing says that it does.
    maybe: Vec<Element>,
    pages: u32,
    full_pages: u32,
}

/// Deeper than any real window. Guards the stack against a broken app.
const MAX_DEPTH: usize = 400;

impl Walk<'_> {
    /// # Safety
    /// The element must hold a cached subtree, on this thread.
    unsafe fn visit(&mut self, root: &IUIAutomationElement) {
        let start = Place {
            row: None,
            clip: self.visible.area,
            holder: None,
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
                if is_item(kind) {
                    place.row = Some(Arc::new(Row {
                        reference: element.clone(),
                        name: name_of(&element),
                    }));
                }
                let _ = self.consider(&element, kind, &place, &children);
                if kind == UIA_DocumentControlTypeId {
                    self.pages += 1;
                    self.full_pages += u32::from(!children.is_empty());
                }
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
                let inside = children.into_iter().rev();
                stack.extend(inside.map(|child| (child, place.clone(), depth + 1)));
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
                Purpose::Scroll => (
                    holder.is_some() || says_it_scrolls(element),
                    may_scroll(kind, focusable),
                ),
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
                writes,
            });
        }
        Ok(())
    }
}

/// What an element inherits from the ones around it.
#[derive(Clone)]
struct Place {
    row: Option<Arc<Row>>,
    /// What the panels around it let see.
    clip: Rect,
    /// The closest one big enough to be clicked.
    holder: Option<IUIAutomationElement>,
}

/// # Safety
/// The element must hold a cache.
unsafe fn says_it_scrolls(element: &IUIAutomationElement) -> bool {
    // SAFETY: as documented above.
    let says = unsafe { element.GetCachedPropertyValue(UIA_IsScrollPatternAvailablePropertyId) };
    says.is_ok_and(|says| bool::try_from(&says).unwrap_or(false))
}

/// # Safety
/// The element must hold a cache.
unsafe fn toolkit_of(element: &IUIAutomationElement) -> String {
    // SAFETY: as documented above.
    let id = unsafe { element.CachedFrameworkId() };
    id.map_or(String::new(), |id| String::from_utf16_lossy(&id))
}

/// A page is not something to click. A document in Notepad or Word is.
///
/// # Safety
/// The element must hold a cache.
unsafe fn is_web(element: &IUIAutomationElement) -> bool {
    // SAFETY: as documented above.
    let toolkit = unsafe { toolkit_of(element) };
    ["Chrome", "Gecko", "InternetExplorer"].contains(&toolkit.as_str())
}

/// Lower than this, a panel does not even hold a line of text.
const ONE_LINE: i32 = 16;

/// Smaller than this, a panel that may scroll is not worth a label.
const PANEL: i32 = 80;

fn may_scroll(kind: UIA_CONTROLTYPE_ID, focusable: impl Fn() -> bool) -> bool {
    const PANELS: [UIA_CONTROLTYPE_ID; 5] = [
        UIA_DocumentControlTypeId,
        UIA_ListControlTypeId,
        UIA_TreeControlTypeId,
        UIA_TableControlTypeId,
        UIA_DataGridControlTypeId,
    ];
    PANELS.contains(&kind) || (kind == UIA_GroupControlTypeId && focusable())
}

/// # Safety
/// The element must hold a cache.
pub(crate) unsafe fn name_of(element: &IUIAutomationElement) -> ForeignText {
    // SAFETY: as documented above.
    ForeignText::new(
        unsafe { element.CachedName() }.map_or(String::new(), |name| String::from_utf16_lossy(&name)),
    )
}

/// An open branch of a tree may count its children as part of itself, and WPF
/// only hears clicks on its text. That is its own line.
///
/// # Safety
/// The children must hold a cache.
unsafe fn own_line(
    kind: UIA_CONTROLTYPE_ID,
    whole: Rect,
    children: &[IUIAutomationElement],
    only_text: bool,
) -> Rect {
    if kind != UIA_TreeItemControlTypeId {
        return whole;
    }
    // SAFETY: as documented above.
    unsafe {
        let branch = |child: &IUIAutomationElement| child.CachedControlType() == Ok(kind);
        if !only_text && !children.iter().any(branch) {
            return whole;
        }
        let mut all = children.iter();
        let text = all.find(|child| child.CachedControlType() == Ok(UIA_TextControlTypeId));
        let text = text.and_then(|text| text.CachedBoundingRectangle().ok());
        text.map_or(whole, |text| rect_of(text).intersect(&whole))
    }
}

/// Every window says that it has a system menu at its corner, also the ones
/// that draw their own frame and have something else there.
fn is_missing_icon(element: &Element) -> bool {
    let (area, window) = (element.area, element.window);
    let at_the_corner = || {
        let whole = area_of(window).unwrap_or_default();
        area.left - whole.left < 16 && area.bottom - whole.top < 48
    };
    element.kind == UIA_MenuItemControlTypeId
        && at_the_corner()
        && part_of_frame(window, area.center())
            .is_some_and(|part| [HTCAPTION, HTTOPLEFT, HTTOP].contains(&part))
}

fn is_item(kind: UIA_CONTROLTYPE_ID) -> bool {
    [
        UIA_ListItemControlTypeId,
        UIA_DataItemControlTypeId,
        UIA_TreeItemControlTypeId,
    ]
    .contains(&kind)
}

const ALWAYS: [UIA_CONTROLTYPE_ID; 13] = [
    UIA_ButtonControlTypeId,
    UIA_SplitButtonControlTypeId,
    UIA_HyperlinkControlTypeId,
    UIA_MenuItemControlTypeId,
    UIA_TabItemControlTypeId,
    UIA_ListItemControlTypeId,
    UIA_TreeItemControlTypeId,
    UIA_CheckBoxControlTypeId,
    UIA_RadioButtonControlTypeId,
    UIA_ComboBoxControlTypeId,
    UIA_HeaderItemControlTypeId,
    UIA_SliderControlTypeId,
    UIA_SpinnerControlTypeId,
];

/// Whatever it is on, a click on it is its own.
pub(crate) fn is_pressed_on_its_own(kind: UIA_CONTROLTYPE_ID) -> bool {
    ALWAYS.contains(&kind)
}

/// Explorer reports each column of a row as a text field, and says that the
/// keyboard reaches them. A click on any of them is a click on the row.
///
/// # Safety
/// The element must hold a cache.
unsafe fn is_column(element: &IUIAutomationElement, kind: UIA_CONTROLTYPE_ID) -> bool {
    // SAFETY: as documented above.
    kind == UIA_EditControlTypeId && unsafe { toolkit_of(element) } == "DirectUI"
}

fn is_clickable(kind: UIA_CONTROLTYPE_ID, focusable: impl Fn() -> bool) -> bool {
    /// Labels only when the app says the keyboard can reach them too: every
    /// cell of a table is a data item, and a clickable card is just a group.
    const IF_FOCUSABLE: [UIA_CONTROLTYPE_ID; 6] = [
        UIA_DocumentControlTypeId,
        UIA_DataItemControlTypeId,
        UIA_CustomControlTypeId,
        UIA_GroupControlTypeId,
        UIA_ImageControlTypeId,
        UIA_TextControlTypeId,
    ];
    kind == UIA_EditControlTypeId || ALWAYS.contains(&kind) || (IF_FOCUSABLE.contains(&kind) && focusable())
}
