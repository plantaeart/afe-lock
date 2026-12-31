//! One control each. The only code that touches the component library; sizes, colours and
//! accessibility live here.

mod button;
mod field;
mod icon;
mod lazy;
mod motion;
mod overlay;
mod progress;
mod qr;
mod theme;
mod tile;
mod toggle;
mod wheel;
mod window;

pub use button::{BaseButton, BaseIconButton, BaseMenu, button_looks};
pub use field::{BaseDropdown, BaseInput, TextEvent, TextState, focus_all, reveal_in, text_state};
pub use icon::{
    BaseAppIcon, app_icon, drawing, drawing_picture, icon_picture, icon_pixels, spinner,
};
pub use lazy::{BaseLazyGrid, Columns};
pub use motion::{BaseFold, BaseLift, appear};
pub use overlay::{BaseDialog, BaseToast, BaseTooltip};
pub use progress::{BaseBusyBar, BaseProgressBar, BaseProgressRing};
pub use qr::BaseQr;
pub use theme::{
    Paint, Paints, Tokens, apply, art, heading, hex, hue, icon, icon_tile, note, subheading, tokens,
};
pub use tile::BaseTile;
pub use toggle::{BaseCheckbox, BaseSegmented, BaseSwitch};
pub use wheel::{BaseDuration, BaseWheel, Turned};
pub use window::BaseTitleBar;

use gpui_kit::{AnyView, App, AppContext as _, Context, Entity, Window};

/// What a window needs around its view for focus, keys and pop-ups.
pub type Root = gpui_kit::base::Root;

pub fn root(view: impl Into<AnyView>, window: &mut Window, cx: &mut App) -> Entity<Root> {
    let view = view.into();
    cx.new(|cx: &mut Context<Root>| Root::new(view, window, cx))
}
