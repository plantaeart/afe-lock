//! Colours and backup (S-UI-005).

use gpui_kit::assets::IconName;
use gpui_kit::{AnyElement, Context, IntoElement, ParentElement as _, Styled as _, Window, div};

use super::{Action, Backend, Screens, dark_window};
use crate::base::{BaseButton, BaseSegmented, hex, tokens};
use crate::complex::{ComplexPaletteSwatch, ComplexSection};
use crate::design::{Mode, PALETTES, is_dark, palette};

const MODES: [Mode; 3] = [Mode::System, Mode::Light, Mode::Dark];

impl<B: Backend> Screens<B> {
    pub(super) fn settings(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let look = self.model.look;
        let dark = is_dark(look.mode, dark_window(window));
        let chosen = palette(look.palette).key;
        let swatches: Vec<_> = PALETTES
            .iter()
            .map(|p| {
                ComplexPaletteSwatch::new(p.key, p, dark)
                    .chosen(p.key == chosen)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let mut look = this.model.look;
                        look.palette = p.key;
                        this.run(Action::SetLook(look), window, cx);
                    }))
            })
            .collect();
        let modes = BaseSegmented::new("mode", ["System", "Light", "Dark"])
            .chosen(MODES.iter().position(|&m| m == look.mode).unwrap_or(0))
            .on_pick(cx.listener(|this, index: &usize, window, cx| {
                let mut look = this.model.look;
                look.mode = MODES.get(*index).copied().unwrap_or_default();
                this.run(Action::SetLook(look), window, cx);
            }));
        let export = BaseButton::new("export", "Export...")
            .secondary()
            .icon(IconName::Upload)
            .on_click(self.on(Action::Export, cx));
        let import = BaseButton::new("import", "Import...")
            .secondary()
            .icon(IconName::Download)
            .on_click(self.on(Action::Import, cx));
        let error = self
            .error
            .clone()
            .map(|text| div().text_color(hex(tokens(cx).c.danger)).child(text));
        div()
            .flex()
            .flex_col()
            .gap_6()
            .child(Self::header("Settings", "Colours and your data."))
            .child(
                ComplexSection::new("Colours")
                    .child(div().flex().flex_wrap().gap_1().children(swatches))
                    .child(modes),
            )
            .child(
                ComplexSection::new("Backup")
                    .child(
                        "Everything you set up, in one file. Importing is refused during a lock.",
                    )
                    .child(div().flex().gap_2().child(export).child(import))
                    .children(error),
            )
            .into_any_element()
    }
}
