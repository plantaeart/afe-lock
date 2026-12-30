//! The main window: the screens on the running service.

use std::process::ExitCode;

use afe_lock_desktop::{Link, reduced_motion};
use afe_lock_ui::base::{self, BaseTitleBar};
use afe_lock_ui::screens::Screens;
use gpui_kit::assets::AllAssets;
use gpui_kit::{AppContext as _, Bounds, WindowBounds, px, size};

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
            .args(["--user", "start", afe_lock_desktop::install_linux::UNIT])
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
            let mut options = BaseTitleBar::window_options("AFE lock");
            options.app_id = Some("afe-lock".into());
            options.window_bounds = Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(1080.), px(760.)),
                cx,
            )));
            let opened = cx.open_window(options, |window, cx| {
                let remote = Remote::new(client, start_service);
                let backend = update::Updating::new(remote);
                let screens = cx.new(|cx| Screens::new(backend, window, cx));
                let title = cx.new(|_| Titled(screens.into()));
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
struct Titled(gpui_kit::AnyView);

impl gpui_kit::Render for Titled {
    fn render(
        &mut self,
        _: &mut gpui_kit::Window,
        _: &mut gpui_kit::Context<Self>,
    ) -> impl gpui_kit::IntoElement {
        use gpui_kit::{ParentElement as _, Styled as _, div};
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(BaseTitleBar)
            .child(div().flex_1().min_h_0().child(self.0.clone()))
    }
}
