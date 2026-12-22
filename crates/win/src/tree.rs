//! Reads one window in a single trip and keeps what can be clicked.

use keyleap_core::geometry::Rect;
use keyleap_core::session::Purpose;
use keyleap_core::target::{ForeignText, is_reachable};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::core::{Interface, Result};

use crate::windows_list::{Visible, class_of, rect_of};

/// An element and what we knew about it when its label was shown.
pub(crate) struct Element {
    pub reference: IUIAutomationElement,
    pub kind: UIA_CONTROLTYPE_ID,
    /// As the app reported it, to notice if it moves.
    pub reported: Rect,
    /// The part inside its window.
    pub area: Rect,
    pub name: ForeignText,
    pub window: HWND,
}

pub(crate) struct Reading {
    pub elements: Vec<Element>,
    /// A browser that is still building its page answers with an empty one.
    pub incomplete: bool,
}

/// UI Automation with its requests prepared. Lives on one MTA thread.
pub(crate) struct Automation {
    pub uia: IUIAutomation,
    subtree: IUIAutomationCacheRequest,
    pub single: IUIAutomationCacheRequest,
}

/// How long an app may take to hand over an element, and then its contents.
const CONNECTION_LIMIT_MS: u32 = 1000;
const TRANSACTION_LIMIT_MS: u32 = 2500;

impl Automation {
    pub fn new() -> Result<Self> {
        // SAFETY: COM is initialised once per worker thread, before anything
        // else, and every interface stays on that thread.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let uia: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
            if let Ok(limits) = uia.cast::<IUIAutomation2>() {
                limits.SetConnectionTimeout(CONNECTION_LIMIT_MS)?;
                limits.SetTransactionTimeout(TRANSACTION_LIMIT_MS)?;
            }
            let subtree = request(&uia)?;
            subtree.SetTreeScope(TreeScope_Subtree)?;
            subtree.SetTreeFilter(
                &uia.CreatePropertyCondition(UIA_IsOffscreenPropertyId, &VARIANT::from(false))?,
            )?;
            let single = request(&uia)?;
            single.SetTreeScope(TreeScope_Element)?;
            Ok(Automation { uia, subtree, single })
        }
    }

    pub fn read(&self, visible: &Visible, purpose: Purpose) -> Result<Reading> {
        let mut walk = Walk {
            visible,
            purpose,
            elements: Vec::new(),
            pages: 0,
            full_pages: 0,
        };
        // SAFETY: interfaces created and used on this thread.
        unsafe {
            // Asked for again every time: VS Code replaces its root as it starts.
            let root = self.uia.ElementFromHandle(visible.window)?;
            walk.visit(&root.BuildUpdatedCache(&self.subtree)?, None);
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
        ] {
            request.AddProperty(property)?;
        }
        request.SetAutomationElementMode(AutomationElementMode_Full)?;
        Ok(request)
    }
}

struct Walk<'a> {
    visible: &'a Visible,
    purpose: Purpose,
    elements: Vec<Element>,
    pages: u32,
    full_pages: u32,
}

/// Deeper than any real window. Guards the stack against a broken app.
const MAX_DEPTH: usize = 400;

impl Walk<'_> {
    /// # Safety
    /// The element must hold a cached subtree, on this thread.
    unsafe fn visit(&mut self, root: &IUIAutomationElement, item: Option<UIA_CONTROLTYPE_ID>) {
        let mut stack = vec![(root.clone(), item, 0)];
        while let Some((element, item, depth)) = stack.pop() {
            // SAFETY: as documented above.
            unsafe {
                let kind = element.CachedControlType().unwrap_or_default();
                let _ = self.consider(&element, kind, item);
                let children = element
                    .GetCachedChildren()
                    .and_then(|c| Ok((c.Length()?, c)))
                    .ok()
                    .filter(|_| depth < MAX_DEPTH);
                if kind == UIA_DocumentControlTypeId {
                    self.pages += 1;
                    self.full_pages += u32::from(children.as_ref().is_some_and(|c| c.0 > 0));
                }
                let item = if is_item(kind) { Some(kind) } else { item };
                if let Some((count, children)) = children {
                    for i in (0..count).rev() {
                        if let Ok(child) = children.GetElement(i) {
                            stack.push((child, item, depth + 1));
                        }
                    }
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
        item: Option<UIA_CONTROLTYPE_ID>,
    ) -> Result<()> {
        // SAFETY: as documented above.
        unsafe {
            let focusable = || element.CachedIsKeyboardFocusable().is_ok_and(|f| f.as_bool());
            let wanted = match self.purpose {
                Purpose::Click => is_clickable(kind, item.is_some(), focusable),
                Purpose::Scroll => {
                    let available = element.GetCachedPropertyValue(UIA_IsScrollPatternAvailablePropertyId)?;
                    bool::try_from(&available).unwrap_or(false)
                }
            };
            if !wanted || !element.CachedIsEnabled()?.as_bool() {
                return Ok(());
            }
            let reported = rect_of(element.CachedBoundingRectangle()?);
            let area = reported.intersect(&self.visible.area);
            if area.is_empty() || !is_reachable(&area, &self.visible.in_front) {
                return Ok(());
            }
            self.elements.push(Element {
                reference: element.clone(),
                kind,
                reported,
                area,
                name: ForeignText::new(String::from_utf16_lossy(&element.CachedName()?)),
                window: self.visible.window,
            });
        }
        Ok(())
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

fn is_clickable(kind: UIA_CONTROLTYPE_ID, in_item: bool, focusable: impl Fn() -> bool) -> bool {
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
    /// Labels only when the app says the keyboard can reach them too: every
    /// cell of a table is a data item, and a clickable card is just a group.
    const IF_FOCUSABLE: [UIA_CONTROLTYPE_ID; 5] = [
        UIA_DataItemControlTypeId,
        UIA_CustomControlTypeId,
        UIA_GroupControlTypeId,
        UIA_ImageControlTypeId,
        UIA_TextControlTypeId,
    ];
    if kind == UIA_EditControlTypeId {
        // Explorer reports each column of a row as a text field.
        return !in_item || focusable();
    }
    ALWAYS.contains(&kind) || (IF_FOCUSABLE.contains(&kind) && focusable())
}
