//! The main window: the screens on the running service.

use std::process::ExitCode;

use afe_lock_desktop::{APP_WINDOW, Link, class, reduced_motion};
use afe_lock_ui::base::{self, BaseButton, BaseTitleBar};
use afe_lock_ui::screens::{Backend, Screens, Update};
use gpui_kit::assets::{AllAssets, IconName};
use gpui_kit::{
    AppContext as _, Bounds, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Window, WindowBounds, div, px, size,
};

use super::{start_apart, update};
use crate::backend::Remote;

#[cfg(target_os = "linux")]
fn client() -> Result<impl Link, String> {
    zbus::blocking::connection::Builder::session()
        .and_then(afe_lock_desktop::Client::new)
        .map_err(|error| format!("no desktop session: {error}"))
}

#[cfg(windows)]
fn client() -> Result<impl Link, String> {
    Ok(afe_lock_desktop::PipeClient::new(
        &afe_lock_desktop::pipe_name(),
    ))
}

/// The installed service, or without one a service of the same program.
fn start_service() {
    #[cfg(target_os = "linux")]
    {
        let installed = std::process::Command::new("systemctl")
            .args([
                "--user",
                "start",
                &afe_lock_desktop::install_linux::unit_name(),
            ])
            .status()
            .is_ok_and(|status| status.success());
        if installed {
            return;
        }
    }
    // Windows has no one to restart it, so it is started under its own supervisor.
    let role = if cfg!(windows) {
        "supervise"
    } else {
        "service"
    };
    let started = std::env::current_exe().and_then(|program| start_apart(&program, &[role]));
    if let Err(error) = started {
        eprintln!("the service could not be started: {error}");
    }
}

pub fn run() -> ExitCode {
    let client = match client() {
        Ok(client) => client,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    gpui_platform::application()
        .with_assets(AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            cx.set_reduce_motion(reduced_motion());
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let mut options = BaseTitleBar::window_options(afe_lock_desktop::title());
            options.app_id = Some(class(APP_WINDOW).into());
            options.window_bounds = Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(1080.), px(760.)),
                cx,
            )));
            let opened = cx.open_window(options, |window, cx| {
                let remote = Remote::new(client, start_service);
                let backend = update::Updating::new(remote);
                let screens = cx.new(|cx| Screens::new(backend, window, cx));
                let title = cx.new(|cx| Titled::new(screens, cx));
                base::root(title, window, cx)
            });
            if let Err(error) = opened {
                eprintln!("the window could not be opened: {error}");
                cx.quit();
            }
            cx.activate(true);
        });
    ExitCode::SUCCESS
}

/// The screens under a header of their own: GNOME draws none.
struct Titled<B: Backend>(Entity<Screens<B>>);

impl<B: Backend> Titled<B> {
    fn new(screens: Entity<Screens<B>>, cx: &mut Context<Self>) -> Titled<B> {
        // The header follows what the screens know of a newer release.
        cx.observe(&screens, |_, _, cx| cx.notify()).detach();
        Titled(screens)
    }
}

impl<B: Backend> Render for Titled<B> {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let update = self.0.read(cx).model().update.as_ref();
        // It says what it would do, and leads to the card that does it.
        let offer = update.and_then(Update::action).map(|label| {
            let screens = self.0.clone();
            BaseButton::new("title-update", label)
                .primary()
                .small()
                .icon(IconName::Download)
                .on_click(move |_, _, cx| screens.update(cx, |screens, cx| screens.show_update(cx)))
        });
        let bar = BaseTitleBar::new();
        let bar = match offer {
            Some(offer) => bar.action(offer),
            None => bar,
        };
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(bar)
            .child(div().flex_1().min_h_0().child(self.0.clone()))
    }
}
