//! App icons, rasterised once at the size they are shown (S-UI-002): smooth, and no larger
//! picture stays in memory.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::{
    AnyElement, App, Asset, DevicePixels, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderImage, RenderOnce, Styled as _, SvgRenderer, SvgSize, Window, div, img, px, size,
};
use image::imageops::{FilterType, resize};
use image::{Frame, RgbaImage};

use super::theme::{hex, icon, tokens};

/// Screen pixels of an icon `shown` wide on a screen with `scale` pixels per unit.
pub fn icon_pixels(shown: f32, scale: f32) -> u32 {
    (shown * scale).round().max(1.) as u32
}

/// A square SVG rasterised `pixels` wide.
pub fn drawing_picture(bytes: &[u8], pixels: u32, svg: &SvgRenderer) -> Option<Arc<RenderImage>> {
    let drawing = svg.parse_svg(bytes).ok()?;
    let side = DevicePixels(i32::try_from(pixels).ok()?);
    svg.render_parsed(&drawing, SvgSize::Size(size(side, side)))
        .ok()
}

/// The picture of an icon file, at most `pixels` wide, ready to draw; `None` if unreadable.
pub fn icon_picture(file: &Path, pixels: u32, svg: &SvgRenderer) -> Option<Arc<RenderImage>> {
    let bytes = std::fs::read(file).ok()?;
    if file.extension().is_some_and(|e| e == "svg") {
        return drawing_picture(&bytes, pixels, svg);
    }
    let mut picture = image::load_from_memory(&bytes).ok()?.into_rgba8();
    let (width, height) = picture.dimensions();
    if width > pixels || height > pixels {
        let longest = width.max(height) as f32;
        let fit = |side: u32| ((side as f32 * pixels as f32 / longest).round() as u32).max(1);
        picture = shrunk(picture, fit(width), fit(height));
    }
    // GPUI draws blue, green, red.
    for pixel in picture.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new(vec![Frame::new(picture)])))
}

/// Smaller, with colours weighed by how opaque they are, so that edges get no dark fringe.
fn shrunk(mut picture: RgbaImage, width: u32, height: u32) -> RgbaImage {
    for pixel in picture.as_chunks_mut::<4>().0 {
        let alpha = u16::from(pixel[3]);
        for colour in &mut pixel[..3] {
            *colour = ((u16::from(*colour) * alpha + 127) / 255) as u8;
        }
    }
    let mut picture = resize(&picture, width, height, FilterType::Lanczos3);
    for pixel in picture.as_chunks_mut::<4>().0 {
        let alpha = u16::from(pixel[3]);
        for colour in &mut pixel[..3] {
            let straight = (u16::from(*colour) * 255 + alpha / 2).checked_div(alpha);
            *colour = straight.map_or(0, |c| c.min(255) as u8);
        }
    }
    picture
}

/// The cache of pictures, one per file and size.
struct Icon;

impl Asset for Icon {
    type Source = (PathBuf, u32);
    type Output = Option<Arc<RenderImage>>;

    fn load(
        (file, pixels): Self::Source,
        cx: &mut App,
    ) -> impl Future<Output = Self::Output> + Send + 'static {
        let svg = cx.svg_renderer();
        async move { icon_picture(&file, pixels, &svg) }
    }
}

/// The cache of the program's own drawings, one per drawing and size.
struct Drawing;

impl Asset for Drawing {
    type Source = (&'static str, u32);
    type Output = Option<Arc<RenderImage>>;

    fn load(
        (drawn, pixels): Self::Source,
        cx: &mut App,
    ) -> impl Future<Output = Self::Output> + Send + 'static {
        let svg = cx.svg_renderer();
        async move { drawing_picture(drawn.as_bytes(), pixels, &svg) }
    }
}

/// One of the program's own SVG drawings, sharp at the size shown.
#[derive(IntoElement)]
pub struct BaseDrawing {
    svg: &'static str,
    size: f32,
}

pub fn drawing(svg: &'static str, size: f32) -> BaseDrawing {
    BaseDrawing { svg, size }
}

impl RenderOnce for BaseDrawing {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let side = px(self.size);
        let pixels = icon_pixels(self.size, window.scale_factor());
        match window.use_asset::<Drawing>(&(self.svg, pixels), cx) {
            Some(Some(picture)) => img(picture).flex_none().size(side).into_any_element(),
            // Not drawn yet: its place is kept.
            _ => div().flex_none().size(side).into_any_element(),
        }
    }
}

/// Something being fetched.
pub fn spinner(size: f32, cx: &App) -> impl IntoElement {
    Spinner::new()
        .with_size(px(size))
        .color(hex(tokens(cx).c.muted))
}

/// An app's own icon, or a plain one when it has none.
#[derive(IntoElement)]
pub struct BaseAppIcon {
    file: Option<PathBuf>,
    size: f32,
    away: bool,
    coming: bool,
}

pub fn app_icon(file: Option<&Path>, size: f32) -> BaseAppIcon {
    BaseAppIcon {
        file: file.map(Path::to_path_buf),
        size,
        away: false,
        coming: false,
    }
}

impl BaseAppIcon {
    /// Marks an app that no device here has with a red cross.
    pub fn away(mut self, away: bool) -> Self {
        self.away = away;
        self
    }

    /// Spins in the place of an icon that is on its way; still under reduced motion.
    pub fn coming(mut self, coming: bool) -> Self {
        self.coming = coming;
        self
    }
}

impl RenderOnce for BaseAppIcon {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (size, away) = (self.size, self.away);
        let picture = self.picture(window, cx);
        if !away {
            return picture;
        }
        let c = tokens(cx).c;
        // A cross in a red dot: a shape as well as a colour (S-UI-002 I2).
        let cross = div()
            .debug_selector(|| "away".into())
            .absolute()
            // The top corner: a locked app has its padlock in the bottom one.
            .right(px(-2.))
            .top(px(-2.))
            .flex()
            .items_center()
            .justify_center()
            .size(px(size * 0.5))
            .rounded_full()
            .bg(hex(c.danger))
            .text_color(hex(c.background))
            .child(icon(IconName::X, size * 0.38));
        div()
            .relative()
            .flex_none()
            .size(px(size))
            .child(picture)
            .child(cross)
            .into_any_element()
    }
}

impl BaseAppIcon {
    /// The app's own icon, or a plain one.
    fn picture(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let side = px(self.size);
        if self.coming {
            return div()
                .debug_selector(|| "coming".into())
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(side)
                .child(spinner(self.size * 0.6, cx))
                .into_any_element();
        }
        if let Some(file) = self.file {
            let pixels = icon_pixels(self.size, window.scale_factor());
            match window.use_asset::<Icon>(&(file, pixels), cx) {
                Some(Some(picture)) => {
                    return img(picture).flex_none().size(side).into_any_element();
                }
                // Not read yet: its place is kept.
                None => return div().flex_none().size(side).into_any_element(),
                Some(None) => {}
            }
        }
        let c = tokens(cx).c;
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(side)
            .rounded(px(self.size * 0.28))
            .bg(hex(c.raised))
            .text_color(hex(c.muted))
            .child(icon(IconName::AppWindow, self.size * 0.62))
            .into_any_element()
    }
}
