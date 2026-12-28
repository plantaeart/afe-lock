//! The main window: the screens on the running service.

use std::os::unix::process::CommandExt as _;
use std::process::{Command, ExitCode, Stdio};

use afe_lock_desktop::{Client, reduced_motion};
use afe_lock_ui::base::{self, BaseTitleBar};
use afe_lock_ui::screens::Screens;
use gpui_kit::assets::AllAssets;
use gpui_kit::{AppContext as _, Bounds, WindowBounds, px, size};
use zbus::blocking::connection::Builder;

use crate::backend::Remote;
use crate::install::UNIT;

/// The installed service, or without one a service of the same program.
fn start_service() {
    let installed = Command::new("systemctl")
        .args(["--user", "start", UNIT])
        .status()
        .is_ok_and(|status| status.success());
    if installed {
        return;
    }
    let started = std::env::current_exe().and_then(|program| {
        let mut service = Command::new(program)
            .arg("service")
            // Its own group: closing what started the window leaves it running.
            .process_group(0)
            .stdin(Stdio::null())
            .spawn()?;
        std::thread::spawn(move || service.wait());
        Ok(())
    });
    if let Err(error) = started {
        eprintln!("the service could not be started: {error}");
    }
}

pub fn run() -> ExitCode {
    let client = match Builder::session().and_then(Client::new) {
        Ok(client) => client,
        Err(error) => {
            eprintln!("no desktop session: {error}");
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
            let mut options = BaseTitleBar::window_options("afe-lock");
            options.app_id = Some("afe-lock".into());
            options.window_bounds = Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(1080.), px(760.)),
                cx,
            )));
            let opened = cx.open_window(options, |window, cx| {
                let backend = Remote::new(client, start_service);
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
            .child(BaseTitleBar::new("afe-lock"))
            .child(div().flex_1().min_h_0().child(self.0.clone()))
    }
}
