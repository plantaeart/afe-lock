//! Pieces made of `base` controls and layout only. Screens use these and `base`.

mod cards;
mod layout;
mod lock;
mod nav;
mod need;
mod setup;

pub use cards::{
    AppFace, ComplexFocusCard, ComplexGroupRow, ComplexIconPicker, ComplexIdleRow,
    ComplexProfileRow, ComplexRingPanel, ComplexRuleRow, ComplexRunningCard, ComplexTimeLine,
    GroupChip, app_stack, picked_icon,
};
pub use layout::{
    ComplexCard, ComplexEmptyState, ComplexPageHeader, ComplexPaletteSwatch, ComplexRow,
    ComplexSection, ComplexSyncBar, ComplexVersion,
};
pub use lock::{ComplexBlockScreen, ComplexFocusTimer, ComplexLockWarning, ComplexPhoneBlock};
pub use nav::{ComplexBottomBar, ComplexSideBar, NavItem};
pub use need::{ComplexNeed, ComplexNeedMarks, ComplexStatus, HowTo, NeedState};
pub use setup::{
    AppView, ComplexActions, ComplexAppPicker, ComplexIntervalEditor, ComplexSteps,
    ComplexUnlockEditor, PickApp,
};

use gpui_kit::{Div, IntoElement, ParentElement as _, Styled as _, div};

/// Tiles in columns, each in the middle of its own, so that the grid is centred.
pub(crate) fn centred_grid<E: IntoElement>(
    columns: u16,
    tiles: impl IntoIterator<Item = E>,
) -> Div {
    let cells = tiles
        .into_iter()
        .map(|tile| div().flex().justify_center().min_w_0().child(tile));
    div()
        .grid()
        .grid_cols(columns)
        .gap_1()
        .w_full()
        .children(cells)
}
