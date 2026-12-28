//! The command line, and the two windows a lock shows: the warning and the block screen.

use std::collections::{BTreeMap, BTreeSet};
use std::process::ExitCode;

use afe_lock_core::{App as LockedApp, *};
use afe_lock_desktop::*;
use afe_lock_ui::base::{self, BaseTitleBar, Root, hex, tokens};
use afe_lock_ui::complex::{ComplexBlockScreen, ComplexLockWarning};
use afe_lock_ui::design::Look;
use gpui_kit::assets::AllAssets;
use gpui_kit::{
    AnyView, App, AppContext as _, Bounds, Context, IntoElement, ParentElement as _, QuitMode,
    Render, SharedString, Styled as _, Window, WindowAppearance, WindowBackgroundAppearance,
    WindowBounds, WindowHandle, WindowOptions, div, px, size,
};

const USAGE: &str = "usage:
  just try --list
  just try <app id>... [--minutes N] [--warning 0-10] [--fold]
Ctrl+C ends the try and its lock: nothing is saved.";

struct Trial {
    apps: Vec<String>,
    minutes: u32,
    warning: u32,
    on_open: OnOpen,
}

fn parse(args: impl Iterator<Item = String>) -> Option<Trial> {
    let mut trial = Trial {
        apps: Vec::new(),
        minutes: 2,
        warning: 1,
        on_open: OnOpen::Close,
    };
    let mut args = args;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--fold" => trial.on_open = OnOpen::Fold,
            "--minutes" => trial.minutes = args.next()?.parse().ok()?,
            "--warning" => trial.warning = args.next()?.parse().ok()?,
            _ if arg.starts_with('-') => return None,
            _ => trial.apps.push(arg),
        }
    }
    (!trial.apps.is_empty()).then_some(trial)
}

pub fn run(args: impl Iterator<Item = String>) -> ExitCode {
    let args: Vec<String> = args.collect();
    let system = match Linux::new() {
        Ok(system) => system,
        Err(error) => return fail(&format!("no desktop session: {error}")),
    };
    let mut desk = Desk::new(Core::new(config("this computer"), Linux::now()), system);
    if args == ["--list"] {
        let open = desk.observe().open;
        let mut apps = desk.apps();
        apps.sort_by_key(|a| a.name.to_lowercase());
        for app in apps {
            let mark = if open.contains(&app.id) { "open" } else { "" };
            println!("{mark:4}  {}  ({})", app.name, app.id);
        }
        return ExitCode::SUCCESS;
    }
    let Some(trial) = parse(args.into_iter()) else {
        return fail(USAGE);
    };
    match start(&mut desk, &trial) {
        Ok(()) => {
            println!("locked {} for {} min", trial.apps.join(", "), trial.minutes);
            show(desk, trial.apps);
            ExitCode::SUCCESS
        }
        Err(error) => fail(&error.to_string()),
    }
}

fn fail(message: &str) -> ExitCode {
    eprintln!("{message}");
    ExitCode::FAILURE
}

fn start(desk: &mut Desk<Linux>, trial: &Trial) -> Result<(), DeskError> {
    let known: BTreeSet<String> = desk.apps().into_iter().map(|a| a.id).collect();
    if let Some(unknown) = trial.apps.iter().find(|a| !known.contains(*a)) {
        eprintln!("`{unknown}` is not in `just try --list`");
        return Err(Refusal::Unknown.into());
    }
    desk.core_mut().save_group(Group {
        id: "try".into(),
        name: "try".into(),
        apps: trial
            .apps
            .iter()
            .map(|id| LockedApp {
                platform: Platform::Desktop,
                id: id.clone(),
            })
            .collect(),
        ..Group::default()
    })?;
    desk.save_profile(Profile {
        id: "try".into(),
        name: "try".into(),
        groups: BTreeMap::from([(
            "try".to_owned(),
            Rule {
                on_open: trial.on_open,
                warning_minutes: trial.warning,
                ..Rule::default()
            },
        )]),
        message: Some("This is a try of afe-lock.".into()),
        ..Profile::default()
    })?;
    // The first look is taken before locking, so that open apps get their warning.
    desk.tick(Linux::now());
    desk.lock_now("try", trial.minutes, false)
}

struct Warning {
    countdowns: Vec<Countdown>,
    part: f32,
}

impl Render for Warning {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let rows = self
            .countdowns
            .iter()
            .map(|c| (SharedString::from(&c.name), c.seconds));
        ComplexLockWarning::new(rows)
            .part(self.part)
            .on_close(|_, window, _| window.remove_window())
    }
}

struct BlockView {
    blocked: Blocked,
}

impl Render for BlockView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let until = self
            .blocked
            .free_at
            .and_then(|at| chrono::DateTime::from_timestamp(at, 0))
            .map_or_else(
                || "until the session is stopped".to_owned(),
                |at| {
                    format!(
                        "free at {}",
                        at.with_timezone(&chrono::Local).format("%H:%M")
                    )
                },
            );
        let screen = ComplexBlockScreen::new("blocked", &self.blocked.name, until)
            .without_unlock()
            .frameless()
            .on_back(|_, window, _| window.remove_window());
        let screen = match self.blocked.messages.first() {
            Some(message) => screen.message(message),
            None => screen,
        };
        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(hex(tokens(cx).c.background))
            .child(BaseTitleBar::new("afe-lock"))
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
    let mut options = BaseTitleBar::window_options("afe-lock");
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

/// The warning has no frame of its own: the card is the whole window.
fn open_warning(
    countdowns: Vec<Countdown>,
    part: f32,
    cx: &mut App,
) -> Option<WindowHandle<Warning>> {
    let height = ComplexLockWarning::height(countdowns.len());
    let mut options = options(WARNING_WINDOW, (ComplexLockWarning::WIDTH, height), cx);
    // The card has round corners.
    options.window_background = WindowBackgroundAppearance::Transparent;
    report_failure(cx.open_window(options, |window, cx| {
        // The size the rest of the app gets from its window root, which this one goes without.
        window.set_rem_size(px(15.));
        cx.new(|_| Warning { countdowns, part })
    }))
}

fn open_block_screen(blocked: Blocked, cx: &mut App) -> Option<WindowHandle<Root>> {
    let options = options(BLOCK_WINDOW, (340., 520.), cx);
    report_failure(cx.open_window(options, |window, cx| {
        let view: AnyView = cx.new(|_| BlockView { blocked }).into();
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

/// Looks every second and keeps the windows matching what it saw, until the lock ends.
fn show(mut desk: Desk<Linux>, apps: Vec<String>) {
    gpui_platform::application()
        .with_assets(AllAssets)
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx| {
            gpui_kit::init(cx);
            cx.set_reduce_motion(reduced_motion());
            let mut dark = is_dark(cx);
            base::apply(Look::default(), false, dark, cx);
            cx.spawn(async move |cx| {
                let mut warning: Option<WindowHandle<Warning>> = None;
                let mut screens: Vec<(String, WindowHandle<Root>)> = Vec::new();
                loop {
                    cx.background_executor().timer(LOOK_EVERY).await;
                    // Gone without the loop removing it: the user closed it.
                    if warning.is_some_and(|w| !cx.update(|cx| alive(&w, cx))) {
                        desk.dismiss_warning();
                        warning = None;
                    }
                    // shortcut: the desktop is asked from the window thread; move it off
                    // if the windows ever stutter.
                    let report = desk.tick(Linux::now());
                    let over = apps.iter().all(|app| desk.core().block(app).is_none());
                    cx.update(|cx| {
                        // The desktop tells its light or dark setting a little after the start.
                        if dark != is_dark(cx) {
                            dark = !dark;
                            base::apply(Look::default(), false, dark, cx);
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
                            None if report.show_warning => open_warning(listed, part, cx),
                            None => None,
                        };
                        screens.retain(|(_, window)| alive(window, cx));
                        for blocked in report.blocked {
                            if screens.iter().any(|(name, _)| *name == blocked.name) {
                                continue;
                            }
                            let name = blocked.name.clone();
                            if let Some(window) = open_block_screen(blocked, cx) {
                                screens.push((name, window));
                            }
                        }
                        if over {
                            println!("the lock is over");
                            cx.quit();
                        }
                    });
                    if over {
                        break;
                    }
                }
            })
            .detach();
        });
}
