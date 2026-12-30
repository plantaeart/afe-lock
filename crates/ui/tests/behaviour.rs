//! What a user can and cannot do with a component (S-UI-002).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::cell::Cell;
use std::rc::Rc;

use afe_lock_ui::base::{self, BaseDialog, BaseTitleBar};
use afe_lock_ui::complex::ComplexActions;
use afe_lock_ui::design::Look;
use afe_lock_ui::face::Face;
use gpui_kit::{
    AppContext as _, Context, FocusHandle, InteractiveElement as _, IntoElement, KeyUpEvent,
    Keystroke, ParentElement as _, PlatformInput, Render, Styled as _, TestAppContext, Window,
    WindowDecorations, div,
};

/// The box of a setup step, or a dialog, whose action counts how often it ran.
struct View {
    dialog: bool,
    error: bool,
    ran: Rc<Cell<u32>>,
    focus: FocusHandle,
}

impl Render for View {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let ran = self.ran.clone();
        let act = move |_: &gpui_kit::ClickEvent, _: &mut Window, _: &mut gpui_kit::App| {
            ran.set(ran.get() + 1);
        };
        let view = div().track_focus(&self.focus);
        if self.dialog {
            let dialog =
                BaseDialog::new("d", "Delete?", "Gone for good.", "Delete").on_confirm(act);
            view.child(match self.error {
                true => dialog.error("This profile is locked"),
                false => dialog,
            })
        } else {
            let actions = ComplexActions::new("g").primary("Next", act);
            view.child(match self.error {
                true => actions.error("Choose at least one group"),
                false => actions,
            })
        }
    }
}

/// Tabs to each control in turn and presses Enter on it.
fn runs(dialog: bool, error: bool) -> u32 {
    let mut cx = TestAppContext::single();
    cx.update(|cx| {
        gpui_kit::init(cx);
        base::apply(Look::default(), false, false, cx);
    });
    let ran = Rc::new(Cell::new(0));
    let counter = ran.clone();
    let window = cx.add_window(|window, cx| {
        let view = cx.new(|cx| {
            let focus = cx.focus_handle();
            focus.focus(window, cx);
            View {
                dialog,
                error,
                ran: counter,
                focus,
            }
        });
        gpui_kit::base::Root::new(view, window, cx)
    });
    cx.run_until_parked();
    for key in ["tab", "enter"].repeat(4) {
        cx.update_window(window.into(), |_, window, cx| {
            let keystroke = Keystroke::parse(key).unwrap();
            window.dispatch_keystroke(keystroke.clone(), cx);
            window.dispatch_event(PlatformInput::KeyUp(KeyUpEvent { keystroke }), cx);
            window.refresh();
        })
        .unwrap();
        cx.run_until_parked();
    }
    ran.get()
}

#[test]
fn test_t_gui_009_an_error_disables_the_action_it_blocks() {
    for dialog in [false, true] {
        assert!(runs(dialog, false) > 0, "the action works without an error");
        assert_eq!(runs(dialog, true), 0, "dialog: {dialog}");
    }
}

#[test]
fn test_t_gui_042_an_icon_is_kept_at_the_size_shown() {
    let cx = TestAppContext::single();
    let svg = cx.update(|cx| cx.svg_renderer());
    let folder = std::env::temp_dir().join(format!("afe-lock-icons-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let pixels = base::icon_pixels(40., 2.);
    assert_eq!(pixels, 80);

    let big = folder.join("big.svg");
    let drawing = r#"<svg xmlns="http://www.w3.org/2000/svg" width="2400" height="2400">
        <rect width="2400" height="2400" fill="red"/></svg>"#;
    std::fs::write(&big, drawing).unwrap();
    let large = folder.join("large.png");
    image::RgbaImage::from_pixel(256, 256, image::Rgba([255, 0, 0, 255]))
        .save(&large)
        .unwrap();
    for file in [big, large] {
        let picture = base::icon_picture(&file, pixels, &svg).unwrap();
        let size = picture.size(0);
        assert_eq!((size.width.0, size.height.0), (80, 80), "{file:?}");
        // Red stays red, kept as blue, green, red.
        assert_eq!(&picture.as_bytes(0).unwrap()[..4], [0, 0, 255, 255]);
    }
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn test_t_gui_111_the_guard_is_drawn_at_the_size_shown() {
    let cx = TestAppContext::single();
    let svg = cx.update(|cx| cx.svg_renderer());
    let guard = include_bytes!("../../../assets/mascot/happy.svg");
    let pixels = base::icon_pixels(44., 2.);
    let picture = base::drawing_picture(guard, pixels, &svg).unwrap();
    let size = picture.size(0);
    assert_eq!((size.width.0, size.height.0), (88, 88));
}

#[test]
fn test_t_gui_010_the_window_draws_its_own_header() {
    let options = BaseTitleBar::window_options("afe-lock");
    // Without this GNOME shows a window with no way to close, shrink or move it.
    assert_eq!(options.window_decorations, Some(WindowDecorations::Client));
    assert!(options.titlebar.is_some_and(|t| t.appears_transparent));
}

struct Header;

impl Render for Header {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(gpui_kit::px(800.)).child(BaseTitleBar::new())
    }
}

struct Field(gpui_kit::Entity<base::TextState>);

impl Render for Field {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child(base::BaseInput::new(&self.0, "Name"))
    }
}

#[test]
fn test_t_gui_128_a_press_anywhere_in_a_field_gives_it_the_cursor() {
    use gpui_kit::{Focusable as _, Modifiers, point, px};

    let mut cx = TestAppContext::single();
    cx.update(|cx| {
        gpui_kit::init(cx);
        base::apply(Look::default(), true, false, cx);
    });
    let mut state = None;
    let window = cx.add_window(|window, cx| {
        let field = base::text_state(window, cx, "Name", "");
        state = Some(field.clone());
        let view = cx.new(|_| Field(field));
        gpui_kit::base::Root::new(view, window, cx)
    });
    let state = state.unwrap();
    let mut cx = gpui_kit::VisualTestContext::from_window(window.into(), &cx);
    cx.run_until_parked();
    let field = cx.debug_bounds("Name").unwrap();
    // Just inside each corner, then away: far from the line of text.
    let inside = px(4.);
    let corners = [
        field.origin + point(inside, inside),
        field.bottom_right() - point(inside, inside),
    ];
    for corner in corners {
        cx.update(|window, cx| window.blur(cx));
        cx.simulate_click(corner, Modifiers::none());
        cx.run_until_parked();
        let focused = cx.update(|window, cx| state.read(cx).focus_handle(cx).is_focused(window));
        assert!(focused, "{corner:?}");
    }
}

#[test]
fn test_t_gui_130_a_finger_slid_along_a_field_moves_the_cursor() {
    use gpui_kit::{Modifiers, TouchEvent, TouchId, TouchPhase, point, px};

    let mut cx = TestAppContext::single();
    cx.update(|cx| {
        gpui_kit::init(cx);
        base::apply(Look::default(), true, false, cx);
    });
    let mut state = None;
    let window = cx.add_window(|window, cx| {
        let field = base::text_state(window, cx, "Name", "Group 1 focus evening");
        state = Some(field.clone());
        let view = cx.new(|_| Field(field));
        gpui_kit::base::Root::new(view, window, cx)
    });
    let state = state.unwrap();
    let mut cx = gpui_kit::VisualTestContext::from_window(window.into(), &cx);
    cx.run_until_parked();
    cx.update(|window, cx| base::focus_all(&state, window, cx));
    cx.run_until_parked();
    let field = cx.debug_bounds("Name").unwrap();
    let middle = field.origin.y + field.size.height / 2.;
    let at = |x: f32| point(field.origin.x + px(x), middle);

    // Left, then right at once, while the first is still coasting. Each lift is past the last
    // move: that stretch counts too.
    // Then lifts across the whole text, on both halves of its letters.
    let mut slides = vec![(180., 120., 60.), (60., 90., 140.)];
    slides.extend((0..16).map(|step| (190., 170., 25. + 7. * step as f32)));
    let mut slid_to = Vec::new();
    for (touch, &(from, through, lift)) in (1..).zip(&slides) {
        for (phase, position) in [
            (TouchPhase::Started, at(from)),
            (TouchPhase::Moved, at(through)),
            (TouchPhase::Ended, at(lift)),
        ] {
            cx.simulate_event(TouchEvent {
                id: TouchId(touch),
                phase,
                position,
                ..Default::default()
            });
            cx.run_until_parked();
        }
        slid_to.push(cx.update(|_, cx| state.read(cx).selected_range()));
    }

    for (&(_, _, lift), slid_to) in slides.iter().zip(slid_to) {
        cx.simulate_click(at(lift), Modifiers::none());
        cx.run_until_parked();
        let tapped = cx.update(|_, cx| state.read(cx).selected_range());
        assert!(tapped.is_empty() && tapped.start > 0, "{tapped:?}");
        assert_eq!(slid_to, tapped, "lifted at {lift}");
    }
}

/// A field on a page that counts the scrolls the field leaves to it.
struct Page(gpui_kit::Entity<base::TextState>, Rc<Cell<u32>>);

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let scrolled = self.1.clone();
        div()
            .on_scroll_wheel(move |_, _, _| scrolled.set(scrolled.get() + 1))
            .child(base::BaseInput::new(&self.0, "Name"))
    }
}

#[test]
fn test_t_gui_132_a_page_dragged_under_a_field_after_a_slide_still_scrolls() {
    use gpui_kit::{ScrollDelta, ScrollWheelEvent, TouchPhase, point, px};

    let mut cx = TestAppContext::single();
    cx.update(|cx| {
        gpui_kit::init(cx);
        base::apply(Look::default(), true, false, cx);
    });
    let mut state = None;
    let scrolled = Rc::new(Cell::new(0));
    let window = cx.add_window(|window, cx| {
        let field = base::text_state(window, cx, "Name", "Group 1 focus evening");
        state = Some(field.clone());
        let view = cx.new(|_| Page(field, scrolled.clone()));
        gpui_kit::base::Root::new(view, window, cx)
    });
    let state = state.unwrap();
    let mut cx = gpui_kit::VisualTestContext::from_window(window.into(), &cx);
    cx.run_until_parked();
    cx.update(|window, cx| base::focus_all(&state, window, cx));
    cx.run_until_parked();
    let field = cx.debug_bounds("Name").unwrap();
    let at = |x: f32| {
        point(
            field.origin.x + px(x),
            field.origin.y + field.size.height / 2.,
        )
    };
    let mut drag = |position, (x, y): (f32, f32), touch_phase| {
        cx.simulate_event(ScrollWheelEvent {
            position,
            delta: ScrollDelta::Pixels(point(px(x), px(y))),
            touch_phase,
            ..Default::default()
        });
        cx.run_until_parked();
    };

    drag(at(120.), (-30., 0.), TouchPhase::Started);
    drag(at(120.), (-10., 0.), TouchPhase::Ended);
    assert_eq!(scrolled.get(), 0, "a slide is the field's");
    // A later drag began above the field: its steps all say where it began.
    drag(at(80.), (0., -30.), TouchPhase::Moved);
    assert_eq!(scrolled.get(), 1, "the page takes it");
}

#[test]
fn test_t_gui_129_every_icon_one_can_pick_has_a_drawing_of_its_own() {
    let drawn: std::collections::BTreeSet<&str> = afe_lock_core::ICONS
        .iter()
        .map(|icon| base::art(icon).unwrap_or_else(|| panic!("{icon} is drawn as a folder")))
        .collect();
    // No two alike: the picker tells them apart by their drawing alone.
    assert_eq!(drawn.len(), afe_lock_core::ICONS.len());
    let cx = TestAppContext::single();
    let svg = cx.update(|cx| cx.svg_renderer());
    for drawing in drawn {
        let shown = base::drawing_picture(drawing.as_bytes(), 64, &svg);
        assert!(shown.is_some(), "{drawing}");
    }
}

#[test]
fn test_t_gui_123_the_header_has_the_logo_in_the_middle() {
    let mut cx = TestAppContext::single();
    cx.update(|cx| {
        gpui_kit::init(cx);
        base::apply(Look::default(), false, false, cx);
    });
    let window = cx.add_window(|_, _| Header);
    let mut cx = gpui_kit::VisualTestContext::from_window(window.into(), &cx);
    cx.run_until_parked();

    let logo = cx.debug_bounds("title-logo").unwrap();
    assert_eq!(logo.center().x, gpui_kit::px(400.));
}

#[test]
fn test_t_gui_011_every_expression_is_in_the_mascot() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/mascot");
    let mut files: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|f| {
            f.unwrap()
                .path()
                .file_stem()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    // The roaring face is the logo, kept with the logo files.
    let mut faces: Vec<String> = Face::ALL
        .iter()
        .filter(|&&face| face != Face::Roar)
        .map(|face| face.name().to_lowercase())
        .collect();
    files.sort();
    faces.sort();
    assert_eq!(faces, files);
}
