//! A QR code, black on white whatever the theme: a camera reads nothing else as surely.

use gpui_kit::{
    App, Bounds, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    SharedString, Styled as _, Window, black, canvas, div, fill, point, px, size, white,
};
use qrcode::{Color, QrCode};

/// The side of the white square it is drawn on, whatever the code holds.
const SIDE: f32 = 280.;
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
        let drawing = canvas(
            |_, _, _| (),
            move |bounds, (), window, _| {
                window.paint_quad(fill(bounds, white()));
                // Whole points a module, so that no seam shows between two: what is left
                // over widens the margin, and the square keeps its size.
                let module = (SIDE / (across + 2 * QUIET) as f32).floor().max(1.);
                let margin = (SIDE - module * across as f32) / 2.;
                for (at, _) in dark.iter().enumerate().filter(|(_, c)| **c == Color::Dark) {
                    let corner = |n: usize| px(margin + module * n as f32);
                    let origin = bounds.origin + point(corner(at % across), corner(at / across));
                    let square = Bounds::new(origin, size(px(module), px(module)));
                    window.paint_quad(fill(square, black()));
                }
            },
        );
        div()
            .debug_selector(|| "pairing-code".into())
            .max_w_full()
            .child(drawing.size(px(SIDE)))
    }
}
