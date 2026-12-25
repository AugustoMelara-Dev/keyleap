//! What each thing that UI Automation tells about is for us.

use tagleap_core::geometry::Rect;
use tagleap_core::target::{ForeignText, fills};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::{HTCAPTION, HTTOP, HTTOPLEFT};

use crate::tree::Element;
use crate::verify::part_of_frame;
use crate::windows_list::{area_of, is_lesson, rect_of};

/// With more than this in sight, what is left is a border.
const NEARLY_ALL: f64 = 97.0;

/// Whether there is something out of sight in a panel. VS Code says that its
/// whole window scrolls, and it has nowhere to go.
///
/// # Safety
/// The element must hold the cache that `panels` asks for.
pub(crate) unsafe fn has_more(element: &IUIAutomationElement) -> bool {
    let ways = [
        (
            UIA_ScrollVerticallyScrollablePropertyId,
            UIA_ScrollVerticalViewSizePropertyId,
        ),
        (
            UIA_ScrollHorizontallyScrollablePropertyId,
            UIA_ScrollHorizontalViewSizePropertyId,
        ),
    ];
    // SAFETY: as documented above.
    let says = |property| unsafe { element.GetCachedPropertyValue(property) };
    let any = ways.into_iter().any(|(way, size)| {
        let moves = says(way).is_ok_and(|s| bool::try_from(&s).unwrap_or(false));
        // What part of the whole is in sight, in percent.
        let seen = says(size).map_or(0.0, |s| f64::try_from(&s).unwrap_or(0.0));
        moves && seen < NEARLY_ALL
    });
    // SAFETY: as documented above.
    any && unsafe { says_it_scrolls(element) }
}

/// # Safety
/// The element must hold a cache.
pub(crate) unsafe fn says_it_scrolls(element: &IUIAutomationElement) -> bool {
    // SAFETY: as documented above.
    let says = unsafe { element.GetCachedPropertyValue(UIA_IsScrollPatternAvailablePropertyId) };
    says.is_ok_and(|says| bool::try_from(&says).unwrap_or(false))
}

/// # Safety
/// The element must hold a cache.
pub(crate) unsafe fn toolkit_of(element: &IUIAutomationElement) -> String {
    // SAFETY: as documented above.
    let id = unsafe { element.CachedFrameworkId() };
    id.map_or(String::new(), |id| String::from_utf16_lossy(&id))
}

/// A page is not something to click. A document in Notepad or Word is.
///
/// # Safety
/// The element must hold a cache.
pub(crate) unsafe fn is_web(element: &IUIAutomationElement) -> bool {
    // SAFETY: as documented above.
    let toolkit = unsafe { toolkit_of(element) };
    ["Chrome", "Gecko", "InternetExplorer"].contains(&toolkit.as_str())
}

/// Lower than this, a panel does not even hold a line of text.
pub(crate) const ONE_LINE: i32 = 16;

/// Smaller than this, a panel that may scroll is not worth a label.
pub(crate) const PANEL: i32 = 80;

pub(crate) fn may_scroll(kind: UIA_CONTROLTYPE_ID, focusable: impl Fn() -> bool) -> bool {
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
pub(crate) unsafe fn own_line(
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
/// that draw their own frame and have something else there. The one of the first
/// run is no button to practise with.
pub(crate) fn is_missing_icon(element: &Element, all: &[Element]) -> bool {
    let (area, window) = (element.area, element.window);
    let at_the_corner = || {
        let whole = area_of(window).unwrap_or_default();
        area.left - whole.left < 16 && area.bottom - whole.top < 48
    };
    let drawn_over = |other: &Element| {
        other.kind == UIA_ButtonControlTypeId && fills(&other.area, &area) && fills(&area, &other.area)
    };
    element.kind == UIA_MenuItemControlTypeId
        && at_the_corner()
        && (is_lesson(window)
            || all.iter().any(drawn_over)
            || part_of_frame(window, area.center())
                .is_some_and(|part| [HTCAPTION, HTTOPLEFT, HTTOP].contains(&part)))
}

pub(crate) fn is_item(kind: UIA_CONTROLTYPE_ID) -> bool {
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
pub(crate) unsafe fn is_column(element: &IUIAutomationElement, kind: UIA_CONTROLTYPE_ID) -> bool {
    // SAFETY: as documented above.
    kind == UIA_EditControlTypeId && unsafe { toolkit_of(element) } == "DirectUI"
}

pub(crate) fn is_clickable(kind: UIA_CONTROLTYPE_ID, focusable: impl Fn() -> bool) -> bool {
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
