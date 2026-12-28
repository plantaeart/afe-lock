//! One control each. The only code that touches the component library; sizes, colours and
//! accessibility live here.

mod button;
mod field;
mod overlay;
mod progress;
mod theme;
mod toggle;
mod window;

pub use button::{BaseButton, BaseIconButton};
pub use field::{BaseDropdown, BaseInput, TextState, text_state};
pub use overlay::{BaseDialog, BaseToast, BaseTooltip};
pub use progress::BaseProgressRing;
pub use theme::{Tokens, apply, heading, hex, icon, note, tokens};
pub use toggle::{BaseCheckbox, BaseSegmented, BaseSwitch};
pub use window::BaseTitleBar;

use gpui_kit::{AnyView, App, AppContext as _, Context, Entity, Window};

/// What a window needs around its view for focus, keys and pop-ups.
pub type Root = gpui_kit::base::Root;

pub fn root(view: impl Into<AnyView>, window: &mut Window, cx: &mut App) -> Entity<Root> {
    let view = view.into();
    cx.new(|cx: &mut Context<Root>| Root::new(view, window, cx))
}
