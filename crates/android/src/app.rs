//! The phone app: the screens in Tauri, the service in the same process, and the calls
//! to and from Kotlin (S-AND-003 D1).

use std::borrow::Cow;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use afe_lock_app::backend::Remote;
use afe_lock_app::view::{free_words, hour_of, twelve};
use afe_lock_core::{AppKind, Method, RELEASES, Target, Tick, newer, tr};
use afe_lock_desktop::{Answer, Entry, Host, Link, Node, Reach, Request, Response, Service};
use afe_lock_ui::base;
use afe_lock_ui::design::Look;
use afe_lock_ui::screens::fake::{Fake, PAGES, Scenario};
use afe_lock_ui::screens::{
    Action, Backend, Brand, Model, Notice, Permission, Screens, Update, said,
};
use gpui_kit::assets::AllAssets;
use gpui_kit::{
    AnyView, AnyWindowHandle, App, AppContext as _, Context, Entity, IntoElement, Render, Window,
};
use jni::JNIEnv;
use jni::objects::{JObject, JString};
use jni::sys::jstring;
use serde::Deserialize;
use serde_json::{Value, json};
use tauri::Manager as _;
use tauri::plugin::PluginHandle;
use tauri_plugin_gpui::{GpuiConfig, GpuiOptions, GpuiWindowExt as _, on_back, set_back_enabled};

use crate::{Phone, Read, Seen, Trouble, look, notice, take_key};

/// The service of this process: the accessibility service and the screens share it.
static SERVICE: Mutex<Option<Service<Phone>>> = Mutex::new(None);
/// Reaches the paired devices, while the screen is on: asleep, it costs nothing.
static NODE: Mutex<Option<Node>> = Mutex::new(None);

struct Here;

impl Host for Here {
    type S = Phone;

    fn with<R>(&self, f: impl FnOnce(&mut Service<Phone>) -> R) -> Option<R> {
        locked(&SERVICE).as_mut().map(f)
    }
}

fn reach(screen_on: bool) {
    let mut node = locked(&NODE);
    if !screen_on || Here.with(|service| service.wants_network()) != Some(true) {
        *node = None;
    } else if node.is_none() {
        *node = Node::start(Arc::new(Here), Reach::Internet)
            .inspect_err(|error| log::error!("paired devices cannot be reached: {error}"))
            .ok();
    }
}
/// What the screens show that only the phone knows.
static SCREEN: Mutex<OnScreen> = Mutex::new(OnScreen {
    update: None,
    missing: Vec::new(),
    unsure: Vec::new(),
    local_off: false,
    brand: Brand::Other,
    android: 0,
    blocked: None,
});

struct OnScreen {
    /// A newer release, once looked for.
    update: Option<Update>,
    missing: Vec<Permission>,
    unsure: Vec<Permission>,
    local_off: bool,
    brand: Brand,
    android: u32,
    blocked: Option<Notice>,
}

/// The made-up screen asked for by name; empty or `live` for the real ones.
static PICTURE: Mutex<String> = Mutex::new(String::new());
/// Set by `Call::Settled`.
static SETTLED: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Seconds of real time since the phone started, and which start that is.
#[derive(Clone, Copy, Deserialize)]
struct Clock {
    boot: u64,
    mono: u64,
}

impl Clock {
    fn tick(self) -> Tick {
        Tick {
            utc: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs().cast_signed()),
            offset: chrono::Local::now().offset().local_minus_utc(),
            boot: self.boot,
            mono: self.mono,
            synced: false,
        }
    }
}

#[derive(Deserialize)]
struct Installed {
    id: String,
    name: String,
    icon: Option<PathBuf>,
    /// Android's own category of the app; -1 when it has none.
    #[serde(default)]
    category: i32,
}

/// Android's `ApplicationInfo.CATEGORY_*` values the ready-made Focus know.
fn kind(category: i32) -> Option<AppKind> {
    match category {
        0 => Some(AppKind::Games),
        2 => Some(AppKind::Video),
        4 => Some(AppKind::Social),
        5 => Some(AppKind::News),
        _ => None,
    }
}

/// What Kotlin says.
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Call {
    /// At start, and when apps or default apps change.
    Apps {
        /// What the phone is called, and its maker and model: paired devices show them.
        name: String,
        brand: String,
        model: String,
        dir: PathBuf,
        apps: Vec<Installed>,
        protected: Vec<String>,
        clock: Clock,
    },
    Look {
        seen: Seen,
        clock: Clock,
    },
    /// The first screen has nothing more waiting for it: the app can be set up.
    Settled,
    /// The user has left the app's screens.
    Away,
    /// Debug builds only: locks an app for a try, or with none ends that lock.
    #[cfg(debug_assertions)]
    Dev {
        app: Option<String>,
    },
    /// The user has closed the countdown.
    Dismiss,
    /// The permissions not given and those the phone cannot read, by name, with its maker
    /// and Android API level.
    Missing {
        permissions: Vec<String>,
        unsure: Vec<String>,
        brand: String,
        android: u32,
        #[serde(default)]
        local_off: bool,
    },
    /// Shows a screen on made-up data, for pictures. Only a debug build asks.
    Picture {
        name: String,
    },
}

const PERMISSIONS: [(Permission, &str); 3] = [
    (Permission::Accessibility, "accessibility"),
    (Permission::Battery, "battery"),
    (Permission::Startup, "startup"),
];

fn named(names: &[String]) -> Vec<Permission> {
    PERMISSIONS
        .into_iter()
        .filter(|(_, name)| names.iter().any(|n| n == name))
        .map(|(permission, _)| permission)
        .collect()
}

fn answer(call: Call) -> Value {
    match call {
        Call::Apps {
            name,
            brand,
            model,
            dir,
            apps,
            protected,
            clock,
        } => {
            let apps = apps
                .into_iter()
                .map(|a| Entry {
                    id: a.id,
                    name: a.name,
                    wm_class: None,
                    icon: a.icon,
                    kind: kind(a.category),
                })
                .collect();
            let protected = protected.into_iter().collect();
            // Also when Android starts the app without its screens.
            afe_lock_app::tell_language();
            let mut service = locked(&SERVICE);
            match service.as_mut() {
                Some(service) => service.system_mut().set_apps(apps, protected),
                None => {
                    if let Err(error) = fs::create_dir_all(&dir) {
                        log::error!("no data folder: {error}");
                    }
                    let mut phone = Phone::new(apps, protected);
                    phone.name = name;
                    phone.about = (brand, model);
                    let mut opened = Service::open(&dir, phone, clock.tick());
                    if cfg!(debug_assertions) {
                        join_from_file(&dir, &mut opened);
                    }
                    *service = Some(opened);
                }
            }
            Value::Null
        }
        Call::Look { seen, clock } => {
            reach(!seen.screen_off);
            let mut service = locked(&SERVICE);
            let Some(service) = service.as_mut() else {
                return Value::Null;
            };
            let orders = look(service, seen, clock.tick());
            if let Some(blocked) = &orders.blocked {
                locked(&SCREEN).blocked = Some(Notice {
                    name: blocked.name.clone(),
                    free: free_words(blocked.free_at, twelve(service.settings())),
                    message: blocked.messages.first().cloned(),
                    unlockable: blocked.unlockable,
                });
            }
            // Said as the block screen says it, with the hours the user chose.
            let chosen = twelve(service.settings());
            let free = free_words(orders.free_at, chosen);
            let open = orders.open_until.and_then(|at| hour_of(at, chosen));
            // Kotlin has no words of its own: they go with the orders.
            let soon = orders
                .soon
                .as_ref()
                .and_then(|soon| Some((soon.name.as_str(), hour_of(soon.at, chosen)?)));
            let notice = notice(
                &orders.profiles,
                soon.as_ref().map(|(name, hour)| (*name, hour.as_str())),
                &free,
                orders.focus.as_deref(),
                open.as_deref(),
            );
            let closes = orders
                .countdown
                .as_ref()
                .map(|warned| tr!("phone.closes_in", name = warned.name));
            let mut answer = serde_json::to_value(orders).unwrap_or_default();
            answer["notice"] = notice;
            if let Some(closes) = closes {
                answer["countdown"]["closes"] = closes.into();
                answer["countdown"]["close"] = tr!("phone.close").into();
            }
            answer
        }
        Call::Picture { name } => {
            *locked(&PICTURE) = name;
            Value::Null
        }
        Call::Dismiss => {
            if let Some(service) = locked(&SERVICE).as_mut() {
                service.dismiss_warning();
            }
            Value::Null
        }
        Call::Settled => {
            let (settled, said) = &SETTLED;
            *locked(settled) = true;
            said.notify_all();
            Value::Null
        }
        #[cfg(debug_assertions)]
        Call::Dev { app } => {
            use crate::phone::dev;
            if let Some(service) = locked(&SERVICE).as_mut()
                && let Err(refusal) = dev(service, app)
            {
                log::warn!("test lock: {refusal}");
            }
            Value::Null
        }
        Call::Away => {
            locked(&SCREEN).blocked = None;
            Value::Null
        }
        Call::Missing {
            permissions,
            unsure,
            brand,
            android,
            local_off,
        } => {
            let mut screen = locked(&SCREEN);
            screen.missing = named(&permissions);
            screen.unsure = named(&unsure);
            screen.brand = match brand.to_lowercase().as_str() {
                "oneplus" => Brand::OnePlus,
                "samsung" => Brand::Samsung,
                _ => Brand::Other,
            };
            screen.android = android;
            screen.local_off = local_off;
            Value::Null
        }
    }
}

/// A debug build pairs with the code a test has left in the app's private folder, as the
/// virtual phone's camera cannot scan one. Only the app and adb can write there.
fn join_from_file(dir: &Path, service: &mut Service<Phone>) {
    let file = dir.join("join");
    if let Ok(code) = fs::read_to_string(&file) {
        let _ = fs::remove_file(file);
        if let Err(refusal) = service.handle(Request::Join(code.trim().to_owned())) {
            log::error!("join: {refusal}");
        }
    }
}

/// The code Kotlin has scanned on a computer's screen, and what came of it to tell.
fn join(answer: Value) -> Value {
    let text = if let Some(code) = answer.get("code").and_then(Value::as_str) {
        match Inside.call(&Request::Join(code.to_owned())) {
            Some(Ok(Response::Done(text))) => text.unwrap_or_default(),
            Some(Err(refusal)) => said(refusal),
            _ => return Value::Null,
        }
    } else if answer.get("trouble").is_some() {
        tr!("error.camera_code").into()
    } else {
        return Value::Null;
    };
    json!({ "text": text })
}

/// A screen of [`PAGES`] on made-up data, or one of the two only a phone has.
fn scene(name: &str, window: &mut Window, cx: &mut Context<Stage>) -> AnyView {
    let listed = PAGES.iter().find(|page| page.0 == name);
    let scenario = listed.map_or(Scenario::Locked, |page| page.1);
    let fake = match name {
        "26-block" => Fake::new(scenario, Look::default())
            .phone(&[])
            .blocked(Notice {
                name: "Calculator".into(),
                free: tr!("lock.free_at", time = "18:30"),
                message: Some("Back to the report.".into()),
                unlockable: true,
            }),
        "27-permissions" => Fake::new(Scenario::FirstRun, Look::default())
            .phone(&[Permission::Battery])
            .brand(Brand::OnePlus, &[Permission::Startup]),
        _ => Fake::new(scenario, Look::default()).phone(&[]),
    };
    let screens = cx.new(|cx| Screens::new(fake, window, cx));
    screens.update(cx, |screens, cx| screens.picture(name, window, cx));
    screens.into()
}

/// The real screens, unless a picture of a made-up one is asked for.
struct Stage {
    live: AnyView,
    made_up: Option<AnyView>,
    asked: String,
}

impl Stage {
    fn new(live: AnyView, window: &mut Window, cx: &mut Context<Self>) -> Stage {
        // A picture is asked for by an intent, which brings the app to the front.
        cx.observe_window_activation(window, Self::follow).detach();
        let mut stage = Stage {
            live,
            made_up: None,
            asked: String::new(),
        };
        stage.follow(window, cx);
        stage
    }

    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let asked = locked(&PICTURE).clone();
        if asked == self.asked {
            return;
        }
        let made_up = !asked.is_empty() && asked != "live";
        self.made_up = made_up.then(|| scene(&asked, window, cx));
        self.asked = asked;
        cx.notify();
    }
}

impl Render for Stage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.made_up.clone().unwrap_or_else(|| self.live.clone())
    }
}

/// `Core.call` in Kotlin: a question in JSON, the answer in JSON.
// A JNI name is the only way in, and needs an unmangled symbol.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_plantaeart_afelock_Core_call(
    mut env: JNIEnv,
    _this: JObject,
    call: JString,
) -> jstring {
    let text: String = env.get_string(&call).map(Into::into).unwrap_or_default();
    // A panic must not cross into Kotlin: it would end the process and its locks.
    let answered = std::panic::catch_unwind(|| match serde_json::from_str(&text) {
        Ok(call) => answer(call).to_string(),
        Err(error) => {
            log::error!("unknown call: {error}");
            "null".into()
        }
    });
    env.new_string(answered.unwrap_or_else(|_| "null".into()))
        .map_or(std::ptr::null_mut(), JString::into_raw)
}

/// The screens ask the service of this process.
struct Inside;

impl Link for Inside {
    fn call(&mut self, request: &Request) -> Option<Answer> {
        locked(&SERVICE).as_mut().map(|s| s.handle(request.clone()))
    }
}

type Native = PluginHandle<tauri::Wry>;

/// Calls Kotlin, off the screens' thread: the call waits for Android's own. What `then`
/// makes of the answer is told to the user.
fn native(
    app: &tauri::AppHandle,
    name: &'static str,
    payload: Value,
    then: impl FnOnce(Value) -> Value + Send + 'static,
) {
    let plugin = app.state::<Native>().inner().clone();
    thread::spawn(
        move || match plugin.run_mobile_plugin::<Value>(name, payload) {
            Ok(answer) => {
                let told = then(answer);
                if !told.is_null()
                    && let Err(error) = plugin.run_mobile_plugin::<Value>("tell", told)
                {
                    log::error!("tell: {error}");
                }
            }
            Err(error) => log::error!("{name}: {error}"),
        },
    );
}

/// An object Kotlin has read, or why not; nothing when the user gave up.
fn read(answer: Value, method: Method, target: Option<Target>) -> Value {
    let read = if let Some(code) = answer.get("code").and_then(Value::as_str) {
        Read::Code(code.to_owned())
    } else if let Some(trouble) = answer.get("trouble") {
        match Trouble::deserialize(trouble) {
            Ok(trouble) => Read::Trouble(trouble),
            Err(_) => return Value::Null,
        }
    } else {
        return Value::Null;
    };
    let text = locked(&SERVICE)
        .as_mut()
        .and_then(|service| take_key(service, method, target, read));
    text.map_or(Value::Null, |text| json!({ "text": said(text) }))
}

/// A backup Kotlin has read: imported, and what came of it to tell the user.
fn import(answer: Value) -> Value {
    let Some(backup) = answer.get("content").and_then(Value::as_str) else {
        return Value::Null;
    };
    let text = match Inside.call(&Request::Import(backup.to_owned())) {
        Some(Ok(Response::Done(text))) => text.unwrap_or_default(),
        Some(Err(refusal)) => said(refusal),
        _ => tr!("error.not_read").into(),
    };
    json!({ "text": text })
}

struct Pocket {
    remote: Remote<Inside>,
    app: tauri::AppHandle,
}

impl Backend for Pocket {
    fn model(&self) -> Model {
        let mut model = self.remote.model();
        let screen = locked(&SCREEN);
        model.missing.clone_from(&screen.missing);
        model.unsure.clone_from(&screen.unsure);
        model.local_off = screen.local_off;
        model.update.clone_from(&screen.update);
        (model.brand, model.android) = (screen.brand, screen.android);
        model.blocked.clone_from(&screen.blocked);
        model
    }

    fn new_id(&mut self, kind: &str) -> String {
        self.remote.new_id(kind)
    }

    fn run(&mut self, action: Action) -> Result<Option<String>, String> {
        match action {
            Action::Allow(permission) => {
                let name = PERMISSIONS.iter().find(|p| p.0 == permission);
                let payload = json!({ "permission": name.map(|p| p.1) });
                native(&self.app, "allow", payload, |_| Value::Null);
            }
            Action::CloseBlock { leave } => {
                locked(&SCREEN).blocked = None;
                if leave {
                    native(&self.app, "leave", Value::Null, |_| Value::Null);
                }
            }
            Action::CheckUpdate => {
                let mut screen = locked(&SCREEN);
                if !Update::may_check(screen.update.as_ref()) {
                    return Ok(None);
                }
                screen.update = Update::checking(screen.update.take());
                drop(screen);
                let payload = json!({ "content": format!("{RELEASES}/latest") });
                native(&self.app, "latest", payload, |answer| {
                    // Empty when the release page could not be reached.
                    let url = answer.get("url").and_then(Value::as_str);
                    let found = url
                        .filter(|url| !url.is_empty())
                        .map(|url| newer(url, env!("CARGO_PKG_VERSION")))
                        .ok_or_else(|| tr!("error.no_release_answer").to_owned());
                    let mut screen = locked(&SCREEN);
                    screen.update = Some(Update::checked(screen.update.take(), found));
                    Value::Null
                });
            }
            Action::Update => {
                let payload = json!({ "content": format!("{RELEASES}/latest") });
                native(&self.app, "update", payload, |_| Value::Null);
            }
            Action::AllowLocalNetwork => {
                let payload = json!({ "permission": "local" });
                native(&self.app, "allow", payload, |_| Value::Null);
            }
            // An app cannot take a permission back from itself at once: its page can.
            Action::StopLocalNetwork => {
                let payload = json!({ "permission": "page" });
                native(&self.app, "allow", payload, |_| Value::Null);
            }
            Action::Export(_) => {
                let Some(Ok(Response::Done(Some(backup)))) = Inside.call(&Request::Export) else {
                    return Err(tr!("error.no_backup").into());
                };
                let payload = json!({
                    "content": backup,
                    "written": tr!("service.backup_written"),
                    "failed": tr!("error.not_written"),
                });
                native(&self.app, "save", payload, |answer| answer);
            }
            Action::Import(_) => native(&self.app, "open", Value::Null, import),
            Action::ScanCode => {
                let payload = json!({
                    "nfc": false,
                    "local": true,
                    "prompt": tr!("phone.scan_code"),
                });
                native(&self.app, "read", payload, join);
            }
            Action::ReadKey { method, target } => {
                let payload = json!({
                    "nfc": method == Method::Nfc,
                    "prompt": tr!("phone.scan_barcode"),
                    "hold": tr!("phone.hold_tag"),
                    "cancel": tr!("common.cancel"),
                });
                native(&self.app, "read", payload, move |answer| {
                    read(answer, method, target)
                });
            }
            other => return self.remote.run(other),
        }
        Ok(None)
    }

    fn tick(&mut self) {
        self.remote.tick();
    }
}

/// The phone's Roboto is one variable font, drawn at its regular weight only: without a
/// bold face of our own, nothing is bold.
fn add_bold(cx: &App) {
    let bold = Cow::Borrowed(include_bytes!("../fonts/Roboto-Bold.ttf").as_slice());
    if let Err(error) = cx.text_system().add_fonts(vec![bold]) {
        log::error!("no bold face: {error}");
    }
}

/// Android's bars take the screens' colour, with icons that show on it.
fn dress_bars(app: &tauri::AppHandle, cx: &App) {
    let tokens = base::tokens(cx);
    let payload = json!({ "color": tokens.c.background, "dark": tokens.dark });
    native(app, "bars", payload, |_| Value::Null);
}

/// Android's back goes back in the screens first, then to where the user came from.
fn back(screens: Entity<Screens<Pocket>>, window: AnyWindowHandle, app: tauri::AppHandle) {
    set_back_enabled(true);
    on_back(move |cx| {
        let stayed = window.update(cx, |_, window, cx| {
            screens.update(cx, |screens, cx| screens.back(window, cx))
        });
        if !stayed.unwrap_or(false) {
            native(&app, "leave", Value::Null, |_| Value::Null);
        }
    });
}

#[tauri::mobile_entry_point]
pub fn run() {
    afe_lock_app::tell_language();
    // This runs on a thread of its own, started with the first screen. Set up at once, the
    // app could land on a screen Android is replacing: it would be blank, or crash.
    let (settled, said) = &SETTLED;
    let longest = Duration::from_secs(2);
    drop(said.wait_timeout_while(locked(settled), longest, |settled| !*settled));
    android_logger::init_once(
        android_logger::Config::default()
            // Above this, the network library writes several lines a second.
            .with_max_level(log::LevelFilter::Warn)
            .with_tag("afe-lock"),
    );
    let kotlin = tauri::plugin::Builder::<tauri::Wry, ()>::new("lock")
        .setup(|app, api| {
            app.manage(api.register_android_plugin("io.github.plantaeart.afelock", "LockPlugin")?);
            Ok(())
        })
        .build();
    let result = tauri::Builder::default()
        .plugin(kotlin)
        .setup(|app| {
            let config = GpuiConfig::new().assets(AllAssets).on_launch(|cx| {
                gpui_kit::init(cx);
                add_bold(cx);
            });
            tauri_plugin_gpui::init_with(app, config)?;
            let window = tauri::WindowBuilder::new(app, "main").build()?;
            let handle = app.handle().clone();
            window.attach_gpui_view(GpuiOptions::default(), move |window, cx| {
                let backend = Pocket {
                    remote: Remote::new(Inside, || {}),
                    app: handle.clone(),
                };
                let screens = cx.new(|cx| Screens::new(backend, window, cx));
                let bars = handle.clone();
                dress_bars(&bars, cx);
                cx.observe_global::<base::Tokens>(move |cx| dress_bars(&bars, cx))
                    .detach();
                back(screens.clone(), window.window_handle(), handle);
                let stage = cx.new(|cx| Stage::new(screens.into(), window, cx));
                base::root(stage, window, cx)
            })?;
            Ok(())
        })
        .build(tauri::generate_context!());
    match result {
        Ok(app) => app.run(|_, event| {
            // The last screen gone is not the end: the blocking service lives in this process.
            if let tauri::RunEvent::ExitRequested {
                code: None, api, ..
            } = event
            {
                api.prevent_exit();
            }
        }),
        Err(error) => log::error!("run failed: {error}"),
    }
}
