//! What a user can and cannot do with a component (S-UI-002).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::cell::Cell;
use std::rc::Rc;

use afe_lock_ui::base::{self, BaseDialog, BaseTitleBar};
use afe_lock_ui::complex::ComplexSetupGuide;
use afe_lock_ui::design::Look;
use afe_lock_ui::face::Face;
use gpui_kit::{
    AppContext as _, Context, FocusHandle, InteractiveElement as _, IntoElement, KeyUpEvent,
    Keystroke, ParentElement as _, PlatformInput, Render, TestAppContext, Window,
    WindowDecorations, div,
};

/// A guide or a dialog whose action counts how often it ran.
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
            let guide = ComplexSetupGuide::new("g", &["Name", "Groups", "Unlock"], 1).on_next(act);
            view.child(match self.error {
                true => guide.error("Choose at least one group"),
                false => guide,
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
fn test_t_gui_010_the_window_draws_its_own_header() {
    let options = BaseTitleBar::window_options("afe-lock");
    // Without this GNOME shows a window with no way to close, shrink or move it.
    assert_eq!(options.window_decorations, Some(WindowDecorations::Client));
    assert!(options.titlebar.is_some_and(|t| t.appears_transparent));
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
