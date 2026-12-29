//! A QR code, black on white whatever the theme: a camera reads nothing else as surely.

use gpui_kit::{
    App, Bounds, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    SharedString, Styled as _, Window, black, canvas, div, fill, point, px, size, white,
};
use qrcode::{Color, QrCode};

/// The widest it is drawn.
const SIDE: f32 = 320.;
/// The white margin a reader needs, in modules.
const QUIET: usize = 4;

#[derive(IntoElement)]
pub struct BaseQr {
    text: SharedString,
}

impl BaseQr {
    pub fn new(text: impl Into<SharedString>) -> BaseQr {
        BaseQr { text: text.into() }
    }
}

impl RenderOnce for BaseQr {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        // Too long a text for any QR code shows nothing: a pairing code is far shorter.
        let Ok(code) = QrCode::new(self.text.as_bytes()) else {
            return div();
        };
        let across = code.width();
        let dark = code.to_colors();
        // Whole points a module, so that no seam shows between two.
        let module = (SIDE / (across + 2 * QUIET) as f32).floor().max(1.);
        let side = px(module * (across + 2 * QUIET) as f32);
        let drawing = canvas(
            |_, _, _| (),
            move |bounds, (), window, _| {
                window.paint_quad(fill(bounds, white()));
                for (at, _) in dark.iter().enumerate().filter(|(_, c)| **c == Color::Dark) {
                    let corner = |n: usize| px(module * (n + QUIET) as f32);
                    let origin = bounds.origin + point(corner(at % across), corner(at / across));
                    let square = Bounds::new(origin, size(px(module), px(module)));
                    window.paint_quad(fill(square, black()));
                }
            },
        );
        div()
            .debug_selector(|| "pairing-code".into())
            .child(drawing.size(side))
    }
}
