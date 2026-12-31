//! The background service: it looks once a second, answers the window over the bus and
//! shows the warning and block windows (S-DESK-004).

use std::process::ExitCode;
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use super::start_apart;
use crate::view;
use afe_lock_desktop::*;
use afe_lock_ui::base::{self, BaseTitleBar, Root, hex, tokens};
use afe_lock_ui::complex::{ComplexBlockScreen, ComplexLockWarning};
use afe_lock_ui::design::Look;
#[cfg(target_os = "linux")]
use gpui_kit::WindowingModes;
use gpui_kit::assets::AllAssets;
use gpui_kit::{
    AnyView, App, AppContext as _, Application, Bounds, Context, IntoElement, ParentElement as _,
    QuitMode, Render, SharedString, Styled as _, Window, WindowAppearance,
    WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind, WindowOptions, div, point,
    px, size,
};

struct Warning {
    countdowns: Vec<Countdown>,
    part: f32,
    /// In its corner: until then nothing is drawn, so it is never seen anywhere else.
    placed: bool,
}

impl Render for Warning {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let rows = self
            .countdowns
            .iter()
            .map(|c| (SharedString::from(&c.name), c.seconds));
        let card = ComplexLockWarning::new(rows)
            .part(self.part)
            .on_close(|_, window, _| window.remove_window());
        div().children(self.placed.then_some(card))
    }
}

/// The block screen of one app.
pub struct BlockView {
    blocked: Blocked,
    /// Hours are read on a 12 hour clock.
    twelve: bool,
    unlock: Rc<dyn Fn()>,
}

impl BlockView {
    /// `unlock` opens the window, where the lock that can be left is shown first.
    pub fn new(blocked: Blocked, twelve: bool, unlock: impl Fn() + 'static) -> BlockView {
        BlockView {
            blocked,
            twelve,
            unlock: Rc::new(unlock),
        }
    }
}

impl Render for BlockView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let until = crate::view::free_words(self.blocked.free_at, self.twelve);
        let screen = ComplexBlockScreen::new("blocked", &self.blocked.name, until)
            .frameless()
            .on_back(|_, window, _| window.remove_window());
        let screen = if self.blocked.unlockable {
            let unlock = self.unlock.clone();
            screen.on_unlock(move |_, window, _| {
                unlock();
                window.remove_window();
            })
        } else {
            screen.without_unlock()
        };
        let screen = match self.blocked.messages.first() {
            Some(message) => screen.message(message),
            None => screen,
        };
        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(hex(tokens(cx).c.background))
            .child(BaseTitleBar::new())
            .child(
                div()
                    .flex()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .child(screen),
            )
    }
}

/// Options of a small window of its own, with `class` as its window class.
fn options(class: &'static str, (width, height): (f32, f32), cx: &mut App) -> WindowOptions {
    // Windows gives no class to set: the service knows its windows by their title there.
    let mut options = BaseTitleBar::window_options(if cfg!(windows) { class } else { title() });
    options.app_id = Some(class.into());
    options.window_min_size = None;
    options.window_bounds = Some(WindowBounds::Windowed(Bounds::centered(
        None,
        size(px(width), px(height)),
        cx,
    )));
    options
}

fn report_failure<V>(opened: gpui_kit::Result<WindowHandle<V>>) -> Option<WindowHandle<V>> {
    opened
        .inspect_err(|error| eprintln!("the window could not be opened: {error}"))
        .ok()
}

/// The warning has no frame of its own: the card is the whole window. With a `corner`, it is
/// a pop-up that places itself there: it gets no place in the dock and never the keyboard.
fn open_warning(
    countdowns: Vec<Countdown>,
    part: f32,
    corner: Option<Corner>,
    cx: &mut App,
) -> Option<WindowHandle<Warning>> {
    let (width, height) = (
        ComplexLockWarning::WIDTH,
        ComplexLockWarning::height(countdowns.len()),
    );
    let class = afe_lock_desktop::class(WARNING_WINDOW);
    let mut options = options(class, (width, height), cx);
    // The X screen spans the whole layout, in units that differ from the desktop's when its
    // text is scaled.
    let all = cx.primary_display().map(|d| d.bounds().size.width);
    if let Some((corner, all)) = corner.zip(all) {
        let unit = all / px(corner.layout as f32);
        options.kind = WindowKind::PopUp;
        options.window_bounds = Some(WindowBounds::Windowed(Bounds {
            origin: point(
                px(corner.right as f32 * unit - width),
                px(corner.top as f32 * unit),
            ),
            size: size(px(width), px(height)),
        }));
    }
    // The card has round corners.
    options.window_background = WindowBackgroundAppearance::Transparent;
    report_failure(cx.open_window(options, |window, cx| {
        // The size the rest of the app gets from its window root, which this one goes without.
        window.set_rem_size(px(15.));
        cx.new(|_| Warning {
            countdowns,
            part,
            placed: corner.is_some(),
        })
    }))
}

/// GNOME gives every Wayland window a place in the dock, and none to an X11 pop-up: the
/// service draws through X11 where there is a display for it, which is said too.
fn platform() -> (Application, bool) {
    // Asked first: GPUI panics on a display it cannot reach, and the service must block all
    // the same.
    #[cfg(target_os = "linux")]
    if x11rb::connect(None).is_ok() {
        return (gpui_platform::linux(WindowingModes::X11), true);
    }
    (gpui_platform::application(), false)
}

/// Starts the window as a program of its own.
fn open_window() {
    let started = std::env::current_exe().and_then(|program| start_apart(&program, &[]));
    if let Err(error) = started {
        eprintln!("the window could not be started: {error}");
    }
}

fn open_block_screen(blocked: Blocked, twelve: bool, cx: &mut App) -> Option<WindowHandle<Root>> {
    let options = options(afe_lock_desktop::class(BLOCK_WINDOW), (340., 520.), cx);
    report_failure(cx.open_window(options, |window, cx| {
        let view: AnyView = cx
            .new(|_| BlockView::new(blocked, twelve, open_window))
            .into();
        base::root(view, window, cx)
    }))
}

fn alive<V: 'static>(window: &WindowHandle<V>, cx: &mut App) -> bool {
    window.update(cx, |_, _, _| ()).is_ok()
}

fn is_dark(cx: &App) -> bool {
    matches!(
        cx.window_appearance(),
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
}

fn lock<S: System>(service: &Mutex<Service<S>>) -> MutexGuard<'_, Service<S>> {
    service.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Looks every second and keeps the windows matching what it saw.
///
/// `reword` is called when the language changes, for what does not redraw itself.
fn watch<S: System + Send + 'static>(service: Arc<Mutex<Service<S>>>, reword: impl Fn() + 'static) {
    let (application, x11) = platform();
    application
        .with_assets(AllAssets)
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx| {
            gpui_kit::init(cx);
            cx.set_reduce_motion(reduced_motion());
            let mut shown: (Look, bool) = (view::look(lock(&service).settings()), is_dark(cx));
            base::apply(shown.0, false, shown.1, cx);
            cx.spawn(async move |cx| {
                let mut warning: Option<WindowHandle<Warning>> = None;
                let mut screens: Vec<(String, WindowHandle<Root>)> = Vec::new();
                let mut spoken = afe_lock_core::tr!("tray.open");
                loop {
                    cx.background_executor().timer(LOOK_EVERY).await;
                    // Gone without the loop removing it: the user closed it.
                    if warning.is_some_and(|w| !cx.update(|cx| alive(&w, cx))) {
                        lock(&service).dismiss_warning();
                        warning = None;
                    }
                    // shortcut: the desktop is asked from the window thread; move it off
                    // if the windows ever stutter.
                    let (report, look, twelve, corner) = {
                        let mut service = lock(&service);
                        let report = service.tick(now());
                        let settings = service.settings();
                        let (look, twelve) = (view::look(settings), view::twelve(settings));
                        let opens = x11 && warning.is_none() && report.show_warning;
                        let corner = opens.then(|| service.warning_corner()).flatten();
                        (report, look, twelve, corner)
                    };
                    if spoken != afe_lock_core::tr!("tray.open") {
                        spoken = afe_lock_core::tr!("tray.open");
                        reword();
                    }
                    // One that places itself needs no moving once open.
                    let opened = warning.is_none() && report.show_warning && corner.is_none();
                    cx.update(|cx| {
                        // The desktop tells its light or dark setting a little after the start.
                        if shown != (look, is_dark(cx)) {
                            shown = (look, is_dark(cx));
                            base::apply(shown.0, false, shown.1, cx);
                        }
                        let (listed, part) = (report.countdowns, report.warning_part);
                        warning = match warning.take() {
                            Some(window) if !report.show_warning => {
                                let _ = window.update(cx, |_, window, _| window.remove_window());
                                None
                            }
                            Some(window) => {
                                let height = ComplexLockWarning::height(listed.len());
                                let _ = window.update(cx, |view, window, cx| {
                                    view.countdowns = listed;
                                    view.part = part;
                                    window.resize(size(px(ComplexLockWarning::WIDTH), px(height)));
                                    cx.notify();
                                });
                                Some(window)
                            }
                            None if report.show_warning => open_warning(listed, part, corner, cx),
                            None => None,
                        };
                        screens.retain(|(_, window)| alive(window, cx));
                        for blocked in report.blocked {
                            if screens.iter().any(|(name, _)| *name == blocked.name) {
                                continue;
                            }
                            let name = blocked.name.clone();
                            if let Some(window) = open_block_screen(blocked, twelve, cx) {
                                screens.push((name, window));
                            }
                        }
                    });
                    if let Some(window) = warning.filter(|_| opened) {
                        // The desktop lists a window a moment after it opens. After a
                        // second it is shown wherever it is: better there than not at all.
                        for _ in 0..50 {
                            cx.background_executor()
                                .timer(Duration::from_millis(20))
                                .await;
                            if lock(&service).corner_warning() {
                                break;
                            }
                        }
                        cx.update(|cx| {
                            let _ = window.update(cx, |view, _, cx| {
                                view.placed = true;
                                cx.notify();
                            });
                        });
                    }
                }
            })
            .detach();
        });
}

/// Reaches the paired devices for as long as the node is held. Locks hold without it.
fn share<S: System + Send + 'static>(service: &Arc<Mutex<Service<S>>>) -> Option<Node> {
    Node::start(service.clone(), Reach::Internet)
        .inspect_err(|error| eprintln!("paired devices cannot be reached: {error}"))
        .ok()
}

fn fail(message: String) -> ExitCode {
    eprintln!("{message}");
    ExitCode::FAILURE
}

/// Another service answers already: this one is not needed.
fn already() -> ExitCode {
    println!("AFE lock is already running");
    ExitCode::from(ALREADY_RUNNING)
}

/// `afe-lock service`: runs until the session ends.
#[cfg(target_os = "linux")]
pub fn run() -> ExitCode {
    let folder = match afe_lock_desktop::install_linux::Home::of_user() {
        Ok(home) => home.data_folder(),
        Err(error) => return fail(error.to_string()),
    };
    let started = Linux::new().and_then(|system| {
        serve(zbus::blocking::connection::Builder::session()?, || {
            Service::open(&folder, system, now())
        })
    });
    match started {
        // Kept until the end: dropping the connection gives the name up.
        Ok(Some((_connection, service))) => {
            let _paired = share(&service);
            let icon = top_bar(&service);
            watch(service, move || {
                if let Some(icon) = &icon {
                    icon.refresh();
                }
            });
            ExitCode::SUCCESS
        }
        Ok(None) => already(),
        Err(error) => fail(format!("no desktop session: {error}")),
    }
}

/// The top bar's icon, held while the service runs: locking does not depend on it.
#[cfg(target_os = "linux")]
fn top_bar(service: &Arc<Mutex<Service<Linux>>>) -> Option<Tray> {
    let service = service.clone();
    let open = move || {
        let shown = lock(&service).show_window();
        if !shown {
            open_window();
        }
    };
    show_tray(open)
        .inspect_err(|error| eprintln!("no top bar icon: {error}"))
        .ok()
}

/// `afe-lock service`: runs until the user logs out.
#[cfg(windows)]
pub fn run() -> ExitCode {
    let folder = match afe_lock_desktop::install_windows::Places::of_user() {
        Ok(places) => places.data_folder(),
        Err(error) => return fail(error.to_string()),
    };
    let served = serve_pipe(&pipe_name(), || {
        Service::open(&folder, Windows::new(), now())
    });
    match served {
        Ok(Some(service)) => {
            let _paired = share(&service);
            watch(service, || {});
            ExitCode::SUCCESS
        }
        Ok(None) => already(),
        Err(error) => fail(format!("the service could not be reached: {error}")),
    }
}
