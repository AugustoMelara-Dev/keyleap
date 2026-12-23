//! Reads one window in a single trip and keeps what can be clicked.

use std::sync::{Arc, Mutex};

use keyleap_core::geometry::Rect;
use keyleap_core::session::Purpose;
use keyleap_core::target::{ForeignText, is_reachable};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::core::{Interface, Result};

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
        let mut stack = vec![(root.clone(), None, 0)];
        while let Some((element, row, depth)) = stack.pop() {
            // SAFETY: as documented above.
            unsafe {
                let kind = element.CachedControlType().unwrap_or_default();
                let children: Vec<_> = element
                    .GetCachedChildren()
                    .and_then(|all| (0..all.Length()?).map(|i| all.GetElement(i)).collect())
                    .unwrap_or_default();
                let row = if is_item(kind) {
                    Some(Arc::new(Row {
                        reference: element.clone(),
                        name: name_of(&element),
                    }))
                } else {
                    row
                };
                let _ = self.consider(&element, kind, row.as_ref(), &children);
                if kind == UIA_DocumentControlTypeId {
                    self.pages += 1;
                    self.full_pages += u32::from(!children.is_empty());
                }
                // Their arrows and thumbs move with the wheel and the letters.
                let whole = [UIA_ScrollBarControlTypeId, UIA_SliderControlTypeId].contains(&kind);
                if depth < MAX_DEPTH && !whole {
                    let inside = children.into_iter().rev();
                    stack.extend(inside.map(|child| (child, row.clone(), depth + 1)));
                }
            }
        }
    }

    /// # Safety
    /// As `visit`.
    unsafe fn consider(
        &mut self,
        element: &IUIAutomationElement,
        kind: UIA_CONTROLTYPE_ID,
        row: Option<&Arc<Row>>,
        children: &[IUIAutomationElement],
    ) -> Result<()> {
        // SAFETY: as documented above.
        unsafe {
            let focusable = || element.CachedIsKeyboardFocusable().is_ok_and(|f| f.as_bool());
            // Inside a row, not the row itself.
            let in_row = row.is_some() && !is_item(kind);
            let (wanted, maybe) = match self.purpose {
                Purpose::Click => (
                    is_clickable(kind, focusable) && !(in_row && is_column(element, kind)),
                    false,
                ),
                Purpose::Scroll => {
                    let says = element.GetCachedPropertyValue(UIA_IsScrollPatternAvailablePropertyId)?;
                    (
                        bool::try_from(&says).unwrap_or(false),
                        may_scroll(kind, focusable),
                    )
                }
            };
            if !(wanted || maybe) || !element.CachedIsEnabled()?.as_bool() {
                return Ok(());
            }
            let reported = rect_of(element.CachedBoundingRectangle()?);
            let shown = own_line(kind, reported, children).intersect(&self.visible.area);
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
                row: row.cloned(),
            });
        }
        Ok(())
    }
}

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

/// An open branch of a tree may count its children as part of itself. Its own
/// line is where its text is.
///
/// # Safety
/// The children must hold a cache.
unsafe fn own_line(kind: UIA_CONTROLTYPE_ID, whole: Rect, children: &[IUIAutomationElement]) -> Rect {
    if kind != UIA_TreeItemControlTypeId {
        return whole;
    }
    // SAFETY: as documented above.
    unsafe {
        let of_kind = |kind| {
            children
                .iter()
                .find(|child| child.CachedControlType() == Ok(kind))
        };
        if of_kind(UIA_TreeItemControlTypeId).is_none() {
            return whole;
        }
        let text = of_kind(UIA_TextControlTypeId).and_then(|text| text.CachedBoundingRectangle().ok());
        text.map_or(whole, |text| rect_of(text).intersect(&whole))
    }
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
    let toolkit = || unsafe { element.CachedFrameworkId() };
    kind == UIA_EditControlTypeId && toolkit().is_ok_and(|id| String::from_utf16_lossy(&id) == "DirectUI")
}

fn is_clickable(kind: UIA_CONTROLTYPE_ID, focusable: impl Fn() -> bool) -> bool {
    /// Labels only when the app says the keyboard can reach them too: every
    /// cell of a table is a data item, and a clickable card is just a group.
    const IF_FOCUSABLE: [UIA_CONTROLTYPE_ID; 5] = [
        UIA_DataItemControlTypeId,
        UIA_CustomControlTypeId,
        UIA_GroupControlTypeId,
        UIA_ImageControlTypeId,
        UIA_TextControlTypeId,
    ];
    kind == UIA_EditControlTypeId || ALWAYS.contains(&kind) || (IF_FOCUSABLE.contains(&kind) && focusable())
}
