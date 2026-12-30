//! Profiles: the step by step setup (S-UI-001) and editing one (S-UI-004).

use std::collections::{BTreeMap, BTreeSet};

use afe_lock_core::{
    App, Confirm, EMERGENCY_MINUTES, EVERY_DAY, ICONS, Id, Method, OnOpen, Platform, Profile, Rule,
    Weekly, next_name, rule_stricter,
};
use chrono::{NaiveTime, Timelike as _, Weekday};
use gpui_kit::assets::IconName;
use gpui_kit::{
    AnyElement, App as Ui, AppContext as _, Context, ElementId, Entity, InteractiveElement as _,
    IntoElement, ParentElement as _, SharedString, Styled as _, Window, div,
};

use super::editor::Stepper;
use super::folding::Shown;
use super::home::lock_word;
use super::{
    Action, AppItem, Backend, INTERVALS, Page, Question, Screens, Then, hour_words, parse_hour,
};
use crate::base::{
    BaseButton, BaseDialog, BaseDuration, BaseFold, BaseInput, BaseSegmented, BaseSwitch, BaseTile,
    BaseWheel, TextState, app_icon, appear, hex, icon, icon_tile, note, subheading, tokens,
};
use crate::complex::{
    ComplexEmptyState, ComplexIconPicker, ComplexIntervalEditor, ComplexProfileRow, ComplexRuleRow,
    ComplexSection,
};
use crate::design::{Motion, glyph, time_words};

pub(super) const STEPS: [&str; 6] = [
    "Type",
    "Name and icon",
    "Groups",
    "Blocking",
    "Unlock",
    "Review",
];
pub(super) const REVIEW: usize = STEPS.len() - 1;
/// The step that asks for the name.
pub(super) const NAMED: usize = 1;
/// What each group of a new Daily time profile may be used, until set otherwise.
const DAILY_DEFAULT: u32 = 60;
/// Each type: its name, what it does, its icon.
const TYPES: [(&str, &str, IconName); 2] = [
    (
        "Schedule",
        "Locked at set hours of the days you choose.",
        IconName::CalendarClock,
    ),
    (
        "Daily time",
        "Open until the day's time is used up, then locked until midnight.",
        IconName::Timer,
    ),
];
const INTERVAL_IDS: [&str; INTERVALS] = ["when-0", "when-1", "when-2", "when-3"];
const WAITS: [u32; 5] = [1, 5, 15, 30, 60];
const WARNINGS: [(&str, u32); 5] = [("None", 0), ("1m", 1), ("2m", 2), ("5m", 5), ("10m", 10)];
const DAILY: [(&str, Option<u32>); 5] = [
    ("∞", None),
    ("15m", Some(15)),
    ("30m", Some(30)),
    ("1h", Some(60)),
    ("2h", Some(120)),
];
/// Name, icon, days, from, to.
const STARTS: [(&str, &str, usize, &str, &str); 3] = [
    ("Work", "briefcase", 5, "09:00", "17:00"),
    ("Study", "book-open", 5, "18:00", "20:00"),
    ("Sleep", "moon", 7, "23:00", "07:00"),
];

/// A profile being set up or edited. Times stay as typed until it is saved.
pub(super) struct ProfileForm {
    pub(super) profile: Profile,
    /// As it was opened: what a locked profile must not go under.
    before: Profile,
    pub(super) at: Stepper,
    /// The type chosen: both types' settings are kept until it is saved.
    daily: bool,
    /// The days a Daily time profile counts on.
    daily_days: [bool; 7],
    days: Vec<[bool; 7]>,
    /// Groups whose "Advanced" switch is on.
    advanced: BTreeSet<Id>,
    /// Daily times of one's own: of a group, or of one of its apps.
    own: BTreeMap<Timing, BaseDuration>,
    /// The time to confirm within, when it is one of the user's own.
    confirm: Option<BaseDuration>,
}

/// The hour being rolled on a phone.
pub(super) struct HourPick {
    /// Which hours, and whether their start (0) or their end (1).
    interval: usize,
    part: usize,
    hours: Entity<BaseWheel>,
    minutes: Entity<BaseWheel>,
    /// AM or PM, on a 12 hour clock.
    half: Option<Entity<BaseWheel>>,
}

/// What a daily time is for: a group, or with an app, that app of it.
type Timing = (Id, Option<App>);

fn set_time(rule: &mut Rule, app: &Option<App>, minutes: Option<u32>) {
    match (app, minutes) {
        (None, _) => rule.daily_minutes = minutes,
        (Some(app), Some(minutes)) => {
            rule.app_minutes.insert(app.clone(), minutes);
        }
        (Some(app), None) => {
            rule.app_minutes.remove(app);
        }
    }
}

fn days_of(weekly: &Weekly) -> [bool; 7] {
    EVERY_DAY.map(|day| weekly.days.contains(&day))
}

fn day_words(on: [bool; 7]) -> String {
    let names = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    match on {
        [true, true, true, true, true, false, false] => "Mon to Fri".to_owned(),
        [true, true, true, true, true, true, true] => "Every day".to_owned(),
        _ => names
            .iter()
            .zip(on)
            .filter_map(|(name, on)| on.then_some(*name))
            .collect::<Vec<_>>()
            .join(" "),
    }
}

/// The days a Daily time profile counts on, as marks.
fn counted(profile: &Profile) -> [bool; 7] {
    EVERY_DAY.map(|day| profile.daily_days.contains(&day))
}

fn when(profile: &Profile, twelve: bool) -> String {
    if profile.is_daily() {
        return format!("{}, by time used", day_words(counted(profile)));
    }
    if profile.weekly.is_empty() {
        return "Only with \"Lock now\"".to_owned();
    }
    profile
        .weekly
        .iter()
        .map(|weekly| {
            format!(
                "{} {} to {}",
                day_words(days_of(weekly)),
                hour_words(weekly.from, twelve),
                hour_words(weekly.to, twelve)
            )
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

/// Gives each group without a daily time the usual one.
fn time_each(profile: &mut Profile) {
    for rule in profile.groups.values_mut().filter(|r| !r.is_timed()) {
        rule.daily_minutes = Some(DAILY_DEFAULT);
    }
}

fn about(rule: &Rule, name: impl Fn(&App) -> String) -> String {
    let open = match rule.on_open {
        OnOpen::Close => "close",
        OnOpen::Fold => "minimize",
    };
    let warning = match rule.warning_minutes {
        0 => "no warning".to_owned(),
        minutes => format!("{minutes} min warning"),
    };
    let daily = rule
        .daily_minutes
        .map(|minutes| format!(" · {} a day", time_words(minutes)))
        .unwrap_or_default();
    let apps: String = rule
        .app_minutes
        .iter()
        .map(|(app, &minutes)| format!(" · {} {}", name(app), time_words(minutes)))
        .collect();
    format!("{open} · {warning}{daily}{apps}")
}

fn way_out(profile: &Profile) -> String {
    let unlock = &profile.unlock;
    let mut ways = Vec::new();
    if unlock.gate.methods.contains(&Method::Wait) {
        let confirm = match unlock.gate.confirm {
            Confirm::Within => {
                format!("confirm within {}", time_words(unlock.gate.confirm_minutes))
            }
            Confirm::UntilLockEnds => "confirm any time".to_owned(),
        };
        ways.push(format!(
            "wait {} min then {confirm}",
            unlock.gate.wait_minutes
        ));
    }
    // Set up with a paired phone: they can be here without being offered on a computer.
    for (method, words) in [
        (Method::Barcode, "scan the registered barcode"),
        (Method::Nfc, "tap the registered NFC tag"),
        (Method::Code, "enter the printed code"),
    ] {
        if unlock.gate.methods.contains(&method) {
            ways.push(words.to_owned());
        }
    }
    if unlock.emergency {
        ways.push(format!(
            "emergency unlock ({} wait, {} open)",
            length(unlock.emergency_wait),
            length(unlock.emergency_open)
        ));
    }
    if ways.is_empty() {
        "no way out before the end".to_owned()
    } else {
        ways.join(", ")
    }
}

/// 20 min, 30 min, 1 hour.
fn length(minutes: u32) -> String {
    if minutes == 60 {
        "1 hour".to_owned()
    } else {
        format!("{minutes} min")
    }
}

fn set_method(profile: &mut Profile, method: Method, on: bool) {
    if on {
        profile.unlock.gate.methods.insert(method);
    } else {
        profile.unlock.gate.methods.remove(&method);
    }
}

/// What differs between two states of a profile.
struct Changed {
    name: bool,
    kind: bool,
    groups: bool,
    blocking: bool,
    unlock: bool,
}

fn changed(before: &Profile, now: &Profile) -> Changed {
    let hours = |p: &Profile| {
        p.weekly
            .iter()
            .map(|w| (days_of(w), w.from, w.to))
            .collect::<Vec<_>>()
    };
    // A group just added counts here once it is set otherwise than by default.
    let rules = now
        .groups
        .iter()
        .any(|(id, rule)| *rule != before.groups.get(id).cloned().unwrap_or_default());
    Changed {
        name: before.name != now.name || before.icon != now.icon,
        kind: before.is_daily() != now.is_daily(),
        groups: !before.groups.keys().eq(now.groups.keys()),
        blocking: rules
            || hours(before) != hours(now)
            || counted(before) != counted(now)
            || before.message != now.message,
        unlock: before.unlock != now.unlock,
    }
}

impl<B: Backend> Screens<B> {
    pub(super) fn new_profile(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut profile = Profile {
            id: self.backend.new_id("profile"),
            name: next_name(
                "Profile",
                self.model.profiles.iter().map(|p| p.name.as_str()),
            ),
            ..Profile::default()
        };
        profile.icon = "briefcase".into();
        profile.unlock.gate.methods.insert(Method::Wait);
        profile.unlock.gate.wait_minutes = 5;
        profile.unlock.gate.confirm_minutes = 5;
        self.edit_profile(profile, true, 0, window, cx);
    }

    pub(super) fn edit_profile(
        &mut self,
        profile: Profile,
        new: bool,
        step: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        Self::set(&self.fields.name, &profile.name, window, cx);
        let message = profile.message.clone().unwrap_or_default();
        Self::set(&self.fields.message, &message, window, cx);
        for (weekly, (from, to)) in profile.weekly.iter().zip(&self.fields.times) {
            let twelve = self.model.twelve;
            Self::set(from, &hour_words(weekly.from, twelve), window, cx);
            Self::set(to, &hour_words(weekly.to, twelve), window, cx);
        }
        let own = profile.unlock.gate.confirm_minutes;
        let confirm = (own != 5).then(|| Self::duration("confirm", 23, own, cx));
        self.error = None;
        let mut advanced = BTreeSet::new();
        let mut own = BTreeMap::new();
        for (id, rule) in &profile.groups {
            if !rule.app_minutes.is_empty() {
                advanced.insert(id.clone());
            }
            let group = rule.daily_minutes.map(|minutes| (None, minutes));
            let apps = rule
                .app_minutes
                .iter()
                .map(|(app, &minutes)| (Some(app.clone()), minutes));
            for (app, minutes) in group.into_iter().chain(apps) {
                if DAILY.iter().all(|d| d.1 != Some(minutes)) {
                    let wheels = Self::duration("own-time", 23, minutes, cx);
                    own.insert((id.clone(), app), wheels);
                }
            }
        }
        self.profile = Some(ProfileForm {
            daily: profile.is_daily(),
            daily_days: if profile.is_daily() {
                counted(&profile)
            } else {
                [true; 7]
            },
            days: profile.weekly.iter().map(days_of).collect(),
            before: profile.clone(),
            profile,
            at: Stepper::new(new, step, STEPS.len()),
            advanced,
            own,
            confirm,
        });
        cx.notify();
    }

    /// The form with what is typed in the fields, or why it cannot be.
    fn filled(&self, cx: &Ui) -> Result<Profile, String> {
        let Some(form) = &self.profile else {
            return Err("Nothing is being edited".into());
        };
        let mut profile = form.profile.clone();
        // While a group is made from here, the name field is the group's.
        if self.group.is_none() {
            profile.name = Self::typed(&self.fields.name, cx);
        }
        let message = Self::typed(&self.fields.message, cx);
        profile.message = (!message.is_empty()).then_some(message);
        if let Some(wheels) = &form.confirm {
            let minutes = wheels.minutes(cx);
            if minutes == 0 {
                return Err("Choose the time to confirm within".into());
            }
            profile.unlock.gate.confirm_minutes = minutes;
        }
        profile.weekly = Vec::new();
        profile.daily_days = Vec::new();
        if form.daily {
            profile.dated = Vec::new();
            profile.daily_days = EVERY_DAY
                .iter()
                .zip(form.daily_days)
                .filter_map(|(&day, on)| on.then_some(day))
                .collect();
            if profile.daily_days.is_empty() {
                return Err("Choose at least one day".into());
            }
            for ((group, app), wheels) in &form.own {
                if let Some(rule) = profile.groups.get_mut(group) {
                    set_time(rule, app, Some(wheels.minutes(cx)));
                }
            }
            if !profile.groups.values().all(Rule::is_timed) {
                return Err("Give each group a daily time".into());
            }
            return Ok(profile);
        }
        for rule in profile.groups.values_mut() {
            rule.daily_minutes = None;
            rule.app_minutes.clear();
        }
        for (on, (from, to)) in form.days.iter().zip(&self.fields.times) {
            let days: Vec<Weekday> = EVERY_DAY
                .iter()
                .zip(on)
                .filter_map(|(&day, &on)| on.then_some(day))
                .collect();
            let hour = |field| parse_hour(&Self::typed(field, cx));
            let (Some(from), Some(to)) = (hour(from), hour(to)) else {
                let like = if self.model.twelve {
                    "Write times like 9:00 AM"
                } else {
                    "Write times like 09:00"
                };
                return Err(like.into());
            };
            if days.is_empty() {
                return Err("Choose at least one day".into());
            }
            profile.weekly.push(Weekly { days, from, to });
        }
        Ok(profile)
    }

    pub(super) fn profile_unsaved(&self, cx: &Ui) -> bool {
        let Some(form) = &self.profile else {
            return false;
        };
        self.filled(cx).map_or(true, |now| {
            let c = changed(&form.before, &now);
            c.name || c.kind || c.groups || c.blocking || c.unlock
        })
    }

    pub(super) fn profile_why_not(&self, step: usize, cx: &Ui) -> Option<String> {
        let form = self.profile.as_ref()?;
        match step {
            NAMED => Self::typed(&self.fields.name, cx)
                .is_empty()
                .then(|| "Give the profile a name".into()),
            2 => form
                .profile
                .groups
                .is_empty()
                .then(|| "Choose at least one group".into()),
            3 => self.filled(cx).err(),
            _ => None,
        }
    }

    fn set_type(&mut self, daily: bool, cx: &mut Context<Self>) {
        if let Some(form) = &mut self.profile {
            form.daily = daily;
            if daily {
                time_each(&mut form.profile);
            }
        }
        self.error = None;
        cx.notify();
    }

    /// Schedule or Daily time.
    fn type_step(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(form) = &self.profile else {
            return Vec::new();
        };
        let locked = !form.at.new && self.locked(&form.profile.id);
        TYPES
            .into_iter()
            .enumerate()
            .map(|(index, (name, about, mark))| {
                let daily = index == 1;
                let words = div()
                    .flex_1()
                    .min_w_0()
                    .child(div().child(name))
                    .child(note(about, cx));
                BaseTile::new(("type", index), name, form.daily == daily)
                    .row()
                    // A lock keeps the type it began with.
                    .disabled(locked && form.daily != daily)
                    .child(icon(mark, 28.))
                    .child(words)
                    .on_click(cx.listener(move |this, _, _, cx| this.set_type(daily, cx)))
                    .into_any_element()
            })
            .collect()
    }

    pub(super) fn save_profile(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.complete(cx) {
            return;
        }
        match self.filled(cx) {
            Ok(profile) => {
                if self.run(Action::SaveProfile(profile), window, cx) {
                    self.profile = None;
                }
            }
            Err(why) => self.error = Some(why.into()),
        }
        cx.notify();
    }

    /// The name and the icon.
    fn profile_name_part(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(form) = &self.profile else {
            return Vec::new();
        };
        let named = div()
            .flex()
            .items_center()
            .gap_3()
            .child(icon_tile(&form.profile.icon, 56., cx))
            .child(BaseInput::new(&self.fields.name, "Profile name"));
        let icons = ComplexIconPicker::new("profile-icon", &ICONS, form.profile.icon.clone())
            .on_pick(cx.listener(|this, index: &usize, _, cx| {
                if let (Some(form), Some(&icon)) = (&mut this.profile, ICONS.get(*index)) {
                    form.profile.icon = icon.into();
                }
                this.error = None;
                cx.notify();
            }));
        vec![
            named.into_any_element(),
            subheading("Icon").into_any_element(),
            icons.into_any_element(),
        ]
    }

    fn name_step(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let starts: Vec<_> = STARTS
            .iter()
            .enumerate()
            .map(|(index, start)| {
                BaseButton::new(("start", index), start.0)
                    .secondary()
                    .icon(glyph(start.1).0)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let (name, icon, days, from, to) = STARTS[index];
                        Self::set(&this.fields.name, name, window, cx);
                        if let Some((f, t)) = this.fields.times.first() {
                            let twelve = this.model.twelve;
                            let shown = |text| parse_hour(text).map(|at| hour_words(at, twelve));
                            Self::set(f, &shown(from).unwrap_or_default(), window, cx);
                            Self::set(t, &shown(to).unwrap_or_default(), window, cx);
                        }
                        if let Some(form) = &mut this.profile {
                            form.profile.icon = icon.into();
                            form.days = vec![std::array::from_fn(|day| day < days)];
                        }
                        this.error = None;
                        cx.notify();
                    }))
            })
            .collect();
        let mut parts = self.profile_name_part(cx);
        // The starting points are hours: a Daily time profile has none.
        if self
            .profile
            .as_ref()
            .is_some_and(|form| !form.at.new || form.daily)
        {
            return parts;
        }
        parts.push(note("Or start from one of these:", cx).into_any_element());
        parts.push(
            div()
                .flex()
                .flex_wrap()
                .gap_2()
                .children(starts)
                .into_any_element(),
        );
        parts
    }

    /// Keeps what is typed, then goes to make a group.
    fn group_from_profile(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = Self::typed(&self.fields.name, cx);
        if let Some(form) = &mut self.profile {
            form.profile.name = name;
        }
        self.section = super::Section::Groups;
        self.new_group(true, window, cx);
    }

    fn locked(&self, profile: &str) -> bool {
        self.model.locks.iter().any(|l| l.profile == profile)
    }

    /// Opens the wheels on the hour that was tapped.
    pub(super) fn pick_hour(&mut self, interval: usize, part: usize, cx: &mut Context<Self>) {
        let Some(field) = self.hour_field(interval, part) else {
            return;
        };
        let now = parse_hour(&Self::typed(&field, cx)).unwrap_or_default();
        let twelve = self.model.twelve;
        let words = |range: std::ops::Range<u32>| range.map(|n| format!("{n:02}").into());
        let (hours, at): (Vec<_>, _) = if twelve {
            let hours = [12, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11].map(|n| n.to_string().into());
            (hours.to_vec(), now.hour() % 12)
        } else {
            (words(0..24).collect(), now.hour())
        };
        let minutes: Vec<_> = words(0..60).collect();
        let hours = cx.new(|_| BaseWheel::new("wheel-hours", hours, at as usize));
        let minutes = cx.new(|_| BaseWheel::new("wheel-minutes", minutes, now.minute() as usize));
        let half = twelve.then(|| {
            let half = vec!["AM".into(), "PM".into()];
            cx.new(|_| BaseWheel::new("wheel-half", half, usize::from(now.hour() >= 12)))
        });
        self.wheel = Some(HourPick {
            interval,
            part,
            hours,
            minutes,
            half,
        });
        cx.notify();
    }

    fn hour_field(&self, interval: usize, part: usize) -> Option<Entity<TextState>> {
        let (from, to) = self.fields.times.get(interval)?;
        Some(if part == 0 { from } else { to }.clone())
    }

    /// Writes the hour the wheels stopped on.
    fn set_hour(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pick) = self.wheel.take() else {
            return;
        };
        let turned = |wheel: &Entity<BaseWheel>| wheel.read(cx).chosen() as u32;
        let hours = turned(&pick.hours);
        let hours = pick
            .half
            .as_ref()
            .map_or(hours, |half| hours + 12 * turned(half));
        let at = NaiveTime::from_hms_opt(hours, turned(&pick.minutes), 0).unwrap_or_default();
        if let Some(field) = self.hour_field(pick.interval, pick.part) {
            Self::set(&field, &hour_words(at, self.model.twelve), window, cx);
        }
        self.error = None;
        cx.notify();
    }

    pub(super) fn wheel_dialog(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let pick = self.wheel.as_ref()?;
        let title = if pick.part == 0 { "From" } else { "To" };
        let wheels = div()
            .flex()
            .justify_center()
            .items_center()
            .gap_2()
            .child(pick.hours.clone())
            .child(":")
            .child(pick.minutes.clone())
            .children(pick.half.clone());
        let dialog = BaseDialog::new("hour-pick", title, "Roll to the hour.", "Set")
            .child(wheels)
            .on_cancel(cx.listener(|this, _, _, cx| {
                this.wheel = None;
                cx.notify();
            }))
            .on_confirm(cx.listener(|this, _, window, cx| this.set_hour(window, cx)));
        Some(Self::overlay("hour-dialog", dialog, cx))
    }

    fn new_group_button(&self, cx: &mut Context<Self>) -> BaseButton {
        BaseButton::new("guide-group", "New group")
            .secondary()
            .icon(IconName::Plus)
            .on_click(cx.listener(|this, _, window, cx| this.group_from_profile(window, cx)))
    }

    fn groups_step(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(form) = &self.profile else {
            return Vec::new();
        };
        let locked = self.locked(&form.profile.id);
        let tiles = self.group_tiles(
            "profile-groups",
            |id| form.profile.groups.contains_key(id),
            // One added just now can still be taken out.
            |id| locked && form.before.groups.contains_key(id),
            |this, id| {
                if let Some(form) = &mut this.profile {
                    if form.profile.groups.remove(&id).is_none() {
                        form.profile.groups.insert(id, Rule::default());
                        if form.daily {
                            time_each(&mut form.profile);
                        }
                    } else {
                        form.own.retain(|timing, _| timing.0 != id);
                        form.advanced.remove(&id);
                    }
                }
                this.error = None;
            },
            cx,
        );
        let new = self.new_group_button(cx);
        vec![
            tiles.into_any_element(),
            div().flex().justify_center().child(new).into_any_element(),
        ]
    }

    /// The daily time of a group or of one of its apps: a set value, or a typed one. `was` is
    /// the rule as saved, while locked.
    fn daily_choice(
        &self,
        id: String,
        timing: Timing,
        was: Option<&Rule>,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let Some((form, rule)) = self
            .profile
            .as_ref()
            .and_then(|f| Some((f, f.profile.groups.get(&timing.0)?)))
        else {
            return div();
        };
        let now = match &timing.1 {
            None => rule.daily_minutes,
            Some(app) => rule.app_minutes.get(app).copied(),
        };
        let own = form.own.get(&timing);
        let chosen = match own {
            Some(_) => DAILY.len(),
            None => DAILY.iter().position(|d| d.1 == now).unwrap_or(0),
        };
        let barred: Vec<bool> = DAILY
            .iter()
            .map(|&(_, minutes)| {
                was.is_some_and(|was| {
                    let mut changed = rule.clone();
                    set_time(&mut changed, &timing.1, minutes);
                    !rule_stricter(was, &changed)
                })
            })
            .collect();
        let labels = DAILY.iter().map(|d| d.0).chain(["Other"]);
        let wheels = own.map(BaseDuration::element);
        let choices = BaseSegmented::new(id.clone(), labels)
            .chosen(chosen)
            .barred(barred)
            .on_pick(cx.listener(move |this, picked: &usize, _, cx| {
                let wheels = DAILY
                    .get(*picked)
                    .is_none()
                    .then(|| Self::duration(&id, 23, now.unwrap_or(DAILY_DEFAULT), cx));
                let Some(form) = &mut this.profile else {
                    return;
                };
                if let Some(&(_, minutes)) = DAILY.get(*picked) {
                    form.own.remove(&timing);
                    if let Some(rule) = form.profile.groups.get_mut(&timing.0) {
                        set_time(rule, &timing.1, minutes);
                    }
                } else if let Some(wheels) = wheels {
                    form.own.entry(timing.clone()).or_insert(wheels);
                }
                this.error = None;
                cx.notify();
            }));
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(choices)
            .children(wheels)
    }

    /// Each chosen group with its choices.
    fn rule_rows(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(form) = &self.profile else {
            return Vec::new();
        };
        let locked = self.locked(&form.profile.id);
        let chosen = self
            .model
            .groups
            .iter()
            .filter_map(|g| form.profile.groups.get(&g.id).map(|rule| (g, rule)));
        let mut rows = Vec::new();
        for (index, (group, rule)) in chosen.enumerate() {
            // While locked, what would loosen the group as it was saved is greyed.
            let was = form.before.groups.get(&group.id).filter(|_| locked);
            let pick = |name: &'static str,
                        labels: Vec<&'static str>,
                        chosen: usize,
                        set: fn(&mut Rule, usize),
                        cx: &mut Context<Self>| {
                let id: Id = group.id.clone();
                let barred = (0..labels.len()).map(|option| {
                    was.is_some_and(|was| {
                        let mut changed = rule.clone();
                        set(&mut changed, option);
                        !rule_stricter(was, &changed)
                    })
                });
                let barred: Vec<bool> = barred.collect();
                BaseSegmented::new(format!("{name}-{index}"), labels)
                    .chosen(chosen)
                    .barred(barred)
                    .on_pick(cx.listener(move |this, picked: &usize, _, cx| {
                        if let Some(rule) = this
                            .profile
                            .as_mut()
                            .and_then(|f| f.profile.groups.get_mut(&id))
                        {
                            set(rule, *picked);
                        }
                        this.error = None;
                        cx.notify();
                    }))
            };
            let open = pick(
                "rule-open",
                vec!["Close", "Minimize"],
                usize::from(rule.on_open == OnOpen::Fold),
                |rule, i| {
                    rule.on_open = if i == 0 { OnOpen::Close } else { OnOpen::Fold };
                },
                cx,
            );
            let warning = pick(
                "rule-warning",
                WARNINGS.iter().map(|w| w.0).collect(),
                WARNINGS
                    .iter()
                    .position(|w| w.1 == rule.warning_minutes)
                    .unwrap_or(1),
                |rule, i| {
                    if let Some(&(_, minutes)) = WARNINGS.get(i) {
                        rule.warning_minutes = minutes;
                    }
                },
                cx,
            );
            let daily = self.daily_choice(
                format!("rule-daily-{index}"),
                (group.id.clone(), None),
                was,
                cx,
            );
            let advanced = form.daily && form.advanced.contains(&group.id);
            let id = group.id.clone();
            let switch = BaseSwitch::new(
                ("advanced", index),
                format!("Advanced settings of {}", group.name),
                advanced,
            )
            .on_change(cx.listener(move |this, on: &bool, _, cx| {
                if let Some(form) = &mut this.profile {
                    if *on {
                        form.advanced.insert(id.clone());
                    } else {
                        form.advanced.remove(&id);
                    }
                }
                cx.notify();
            }));
            let mut row = ComplexRuleRow::new(group.name.clone(), group.icon.clone())
                .apps(self.faces([&group.id]));
            // A phone cannot minimize an app.
            if !self.model.phone {
                row = row.control("An open app", open);
            }
            row = row.control("Warn first", warning);
            if form.daily {
                row = row
                    .switch("Advanced", switch)
                    .control("Daily time, all its apps", daily);
            }
            if advanced {
                let apps = self.model.apps.iter().filter_map(|item| {
                    let held = |a: &&App| item.is(a);
                    Some((item, group.apps.iter().find(held)?))
                });
                let lines: Vec<_> = apps
                    .enumerate()
                    .map(|(nth, (item, app))| {
                        let name = div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                app_icon(item.icon.as_deref(), 24.)
                                    .away(item.away)
                                    .coming(item.coming),
                            )
                            .child(item.label());
                        let choice = self.daily_choice(
                            format!("app-time-{index}-{nth}"),
                            (group.id.clone(), Some(app.clone())),
                            was,
                            cx,
                        );
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(name)
                            .child(choice)
                    })
                    .collect();
                let more = div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(note("A day, for each app:", cx))
                    .children(lines);
                row = row.more(appear(("advanced-apps", index), Motion::Control, more, cx));
            }
            rows.push(div().id(("rule", index)).child(row).into_any_element());
        }
        rows
    }

    fn blocking_step(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(form) = &self.profile else {
            return Vec::new();
        };
        let locked = self.locked(&form.profile.id);
        let mut parts: Vec<AnyElement> = Vec::new();
        if form.daily {
            let kept = if locked {
                counted(&form.before)
            } else {
                [false; 7]
            };
            let days = ComplexIntervalEditor::new("counted", form.daily_days, "", "")
                .kept(kept)
                .days_only()
                .bare()
                .on_day(cx.listener(|this, day: &usize, _, cx| {
                    if let Some(on) = this
                        .profile
                        .as_mut()
                        .and_then(|f| f.daily_days.get_mut(*day))
                    {
                        *on = !*on;
                    }
                    this.error = None;
                    cx.notify();
                }));
            parts.push(subheading("Days the time is counted").into_any_element());
            parts.push(days.into_any_element());
            return parts;
        }
        for (index, ((days, (from, to)), id)) in form
            .days
            .iter()
            .zip(&self.fields.times)
            .zip(INTERVAL_IDS)
            .enumerate()
        {
            let saved = form.before.weekly.get(index).filter(|_| locked);
            let editor =
                ComplexIntervalEditor::new(id, *days, Self::typed(from, cx), Self::typed(to, cx));
            // A phone rolls the hour; a computer types it.
            let editor = if self.model.phone {
                editor.on_time(cx.listener(move |this, part: &usize, _, cx| {
                    this.pick_hour(index, *part, cx);
                }))
            } else {
                editor.fields(from, to)
            };
            let editor = editor
                .kept(saved.map_or([false; 7], days_of))
                .frozen_times(saved.is_some())
                .bare()
                .on_day(cx.listener(move |this, day: &usize, _, cx| {
                    if let Some(on) = this
                        .profile
                        .as_mut()
                        .and_then(|f| f.days.get_mut(index))
                        .and_then(|d| d.get_mut(*day))
                    {
                        *on = !*on;
                    }
                    this.error = None;
                    cx.notify();
                }));
            let remove = BaseButton::new(("remove-time", index), "Remove these hours")
                .quiet()
                .disabled(saved.is_some())
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.remove_interval(index, window, cx);
                }));
            parts.push(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(editor)
                    .child(div().flex().child(remove))
                    .into_any_element(),
            );
        }
        if form.days.is_empty() {
            parts.push(
                note("No hours: this profile locks only with \"Lock now\".", cx).into_any_element(),
            );
        }
        let add = BaseButton::new("add-time", "Add hours")
            .secondary()
            .icon(IconName::Plus)
            .disabled(form.days.len() >= INTERVALS)
            .on_click(cx.listener(|this, _, window, cx| {
                let Some(form) = &mut this.profile else {
                    return;
                };
                let index = form.days.len();
                form.days.push(std::array::from_fn(|day| day < 5));
                if let Some((from, to)) = this.fields.times.get(index) {
                    let twelve = this.model.twelve;
                    for (field, hour) in [(from, 9), (to, 17)] {
                        let at = NaiveTime::from_hms_opt(hour, 0, 0).unwrap_or_default();
                        Self::set(field, &hour_words(at, twelve), window, cx);
                    }
                }
                cx.notify();
            }));
        parts.push(div().flex().child(add).into_any_element());
        parts
    }

    fn message_part(&self) -> Vec<AnyElement> {
        vec![
            subheading("Message on the block screen").into_any_element(),
            BaseInput::new(&self.fields.message, "Block message").into_any_element(),
        ]
    }

    fn remove_interval(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let typed: Vec<(String, String)> = self
            .fields
            .times
            .iter()
            .map(|(from, to)| (Self::typed(from, cx), Self::typed(to, cx)))
            .collect();
        if let Some(form) = &mut self.profile
            && index < form.days.len()
        {
            form.days.remove(index);
        }
        for (slot, (from, to)) in typed.iter().skip(index + 1).enumerate() {
            if let Some((f, t)) = self.fields.times.get(index + slot) {
                Self::set(f, from, window, cx);
                Self::set(t, to, window, cx);
            }
        }
        self.error = None;
        cx.notify();
    }

    fn unlock_step(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(form) = &self.profile else {
            return Vec::new();
        };
        let unlock = form.profile.unlock.clone();
        let locked = self.locked(&form.profile.id);
        let waits = unlock.gate.methods.contains(&Method::Wait);
        let switch = |id: &'static str,
                      name: &'static str,
                      on: bool,
                      set: fn(&mut Profile, bool),
                      cx: &mut Context<Self>| {
            let switch = BaseSwitch::new(id, name, on)
                .disabled(locked)
                .on_change(cx.listener(move |this, on: &bool, _, cx| {
                    if let Some(form) = &mut this.profile {
                        set(&mut form.profile, *on);
                    }
                    this.error = None;
                    cx.notify();
                }));
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(switch)
                .child(
                    // A long label goes on a second line.
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(name)
                        .debug_selector(move || format!("{id}-label")),
                )
                .into_any_element()
        };
        let mut parts = Vec::new();
        if locked {
            parts.push(note("Frozen while it is locked.", cx).into_any_element());
        }
        if form.daily {
            let only = "These only end a \"Lock now\". A used-up time stays locked until \
                        midnight: only the emergency unlock opens it.";
            let only = div()
                .debug_selector(|| "used-up-note".into())
                .child(note(only, cx));
            parts.push(only.into_any_element());
        }
        // A row of set lengths to pick one from.
        let minutes = |id: &'static str,
                       values: &'static [u32],
                       now: u32,
                       set: fn(&mut Profile, u32),
                       cx: &mut Context<Self>| {
            let labels = values.iter().map(|&v| length(v));
            BaseSegmented::new(id, labels)
                .chosen(values.iter().position(|&v| v == now).unwrap_or(0))
                .disabled(locked)
                .on_pick(cx.listener(move |this, index: &usize, _, cx| {
                    if let (Some(form), Some(&value)) = (&mut this.profile, values.get(*index)) {
                        set(&mut form.profile, value);
                    }
                    this.error = None;
                    cx.notify();
                }))
                .into_any_element()
        };
        parts.extend([switch(
            "by-waiting",
            "Unlock by waiting, then confirming",
            waits,
            |p, on| {
                if on {
                    p.unlock.gate.methods.insert(Method::Wait);
                } else {
                    p.unlock.gate.methods.remove(&Method::Wait);
                }
            },
            cx,
        )]);
        if waits {
            let explain = |id: &'static str, text: &'static str, cx: &Ui| {
                div()
                    .debug_selector(move || id.into())
                    .child(note(text, cx))
                    .into_any_element()
            };
            parts.push(subheading("Wait").into_any_element());
            parts.push(explain(
                "wait-note",
                "How long you wait after asking, before you can confirm.",
                cx,
            ));
            parts.push(minutes(
                "wait-minutes",
                &WAITS,
                unlock.gate.wait_minutes,
                |p, v| p.unlock.gate.wait_minutes = v,
                cx,
            ));
            let chosen = match unlock.gate.confirm {
                Confirm::UntilLockEnds => 1,
                Confirm::Within if form.confirm.is_some() => 2,
                Confirm::Within => 0,
            };
            let labels = ["5 minutes", "Until the lock ends", "Custom"];
            let confirm = BaseSegmented::new("confirm", labels)
                .chosen(chosen)
                .disabled(locked)
                .on_pick(cx.listener(|this, index: &usize, _, cx| {
                    let custom = (*index == 2).then(|| {
                        let now = this.profile.as_ref();
                        let minutes = now.map_or(5, |f| f.profile.unlock.gate.confirm_minutes);
                        Self::duration("confirm", 23, minutes, cx)
                    });
                    if let Some(form) = &mut this.profile {
                        form.confirm = custom;
                        if *index == 0 {
                            form.profile.unlock.gate.confirm_minutes = 5;
                        }
                        form.profile.unlock.gate.confirm = if *index != 1 {
                            Confirm::Within
                        } else {
                            Confirm::UntilLockEnds
                        };
                    }
                    this.error = None;
                    cx.notify();
                }));
            parts.push(subheading("After the wait, you can confirm for").into_any_element());
            parts.push(explain(
                "confirm-note",
                "How long the Confirm button stays. Miss it and you wait again. Confirmed, the \
                 profile is Unlockable: still locked until you pick 5, 15 or 30 minutes, or \
                 unlock for good.",
                cx,
            ));
            parts.push(confirm.into_any_element());
            if let Some(wheels) = &form.confirm {
                parts.push(wheels.element().into_any_element());
            }
        }
        if self.model.phone {
            type Object = (
                Method,
                &'static str,
                &'static str,
                &'static str,
                fn(&mut Profile, bool),
            );
            let objects: [Object; 2] = [
                (
                    Method::Barcode,
                    "unlock-barcode",
                    "Unlock by scanning the barcode",
                    "register-barcode-first",
                    |p, on| set_method(p, Method::Barcode, on),
                ),
                (
                    Method::Nfc,
                    "unlock-nfc",
                    "Unlock by tapping the NFC tag",
                    "register-nfc-first",
                    |p, on| set_method(p, Method::Nfc, on),
                ),
            ];
            for (method, id, name, first, set) in objects {
                let on = unlock.gate.methods.contains(&method);
                if self.model.keys.contains(&method) || on {
                    parts.push(switch(id, name, on, set, cx));
                } else {
                    let how = note(format!("{name}: register it in Settings first."), cx);
                    parts.push(how.debug_selector(|| first.into()).into_any_element());
                }
            }
        }
        parts.push(switch(
            "urgent",
            "Emergency unlock (once a week)",
            unlock.emergency,
            |p, on| p.unlock.emergency = on,
            cx,
        ));
        if unlock.emergency {
            parts.push(subheading("Emergency wait").into_any_element());
            parts.push(minutes(
                "emergency-wait",
                &EMERGENCY_MINUTES,
                unlock.emergency_wait,
                |p, v| p.unlock.emergency_wait = v,
                cx,
            ));
            parts.push(subheading("Then everything opens for").into_any_element());
            parts.push(minutes(
                "emergency-open",
                &EMERGENCY_MINUTES,
                unlock.emergency_open,
                |p, v| p.unlock.emergency_open = v,
                cx,
            ));
        }
        parts
    }

    /// The icon and name, then each part, with what changed.
    fn profile_review(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(form) = &self.profile else {
            return Vec::new();
        };
        let profile = match self.filled(cx) {
            Ok(profile) => profile,
            Err(why) => return vec![why.into_any_element()],
        };
        let changed = changed(&form.before, &profile);
        let name = vec![Self::review_name(&profile.icon, profile.name.clone(), cx)];
        let kind = TYPES[usize::from(profile.is_daily())];
        let kind = vec![format!("{}: {}", kind.0, kind.1).into_any_element()];

        let mut groups = Vec::new();
        let mut rules = vec![when(&profile, self.model.twelve).into_any_element()];
        for group in &self.model.groups {
            let Some(rule) = profile.groups.get(&group.id) else {
                continue;
            };
            let app_name = |app: &App| {
                let item = self.model.apps.iter().find(|a| a.is(app));
                item.map_or_else(|| app.id.clone(), AppItem::label)
            };
            groups.push(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(group.name.clone())
                    .child(Self::app_names(self.faces([&group.id]), cx))
                    .into_any_element(),
            );
            rules.push(
                note(format!("{}: {}", group.name, about(rule, app_name)), cx).into_any_element(),
            );
        }
        if let Some(message) = &profile.message {
            rules.push(note(format!("Message: {message}"), cx).into_any_element());
        }

        let way = way_out(&profile);
        let shut = way.starts_with("no way out");
        let mut unlock = vec![way.into_any_element()];
        let warning = |id: &'static str, text: &'static str, cx: &Ui| {
            div()
                .debug_selector(move || id.into())
                .text_color(hex(tokens(cx).c.warning))
                .child(text)
                .into_any_element()
        };
        if shut {
            unlock.push(warning(
                "no-way-out",
                "While it is locked, nothing will open these apps.",
                cx,
            ));
        }
        if profile
            .unlock
            .gate
            .methods
            .iter()
            .any(|&m| m != Method::Wait)
        {
            unlock.push(warning(
                "lost-object-warning",
                "Losing the object can stop you from unlocking.",
                cx,
            ));
        }

        // The name first, then each part, each with the step that edits it.
        [
            (
                "Name and icon",
                NAMED,
                "edit-name",
                "changed-name",
                changed.name,
                name,
            ),
            ("Type", 0, "edit-type", "changed-type", changed.kind, kind),
            (
                "Groups",
                2,
                "edit-groups",
                "changed-groups",
                changed.groups,
                groups,
            ),
            (
                "Blocking",
                3,
                "edit-blocking",
                "changed-blocking",
                changed.blocking,
                rules,
            ),
            (
                "Unlock",
                4,
                "edit-unlock",
                "changed-unlock",
                changed.unlock,
                unlock,
            ),
        ]
        .into_iter()
        .map(|(title, step, edit, tag, differs, parts)| {
            self.review_part(title, edit, step, differs.then_some(tag), parts, cx)
        })
        .collect()
    }

    pub(super) fn profiles(&mut self, cx: &mut Context<Self>) -> Page {
        let Some(form) = &self.profile else {
            return self.profile_list(cx);
        };
        let title = if form.at.new {
            "New profile".to_owned()
        } else {
            form.before.name.clone()
        };
        let locked = (!form.at.new && self.locked(&form.profile.id))
            .then(|| note("It is locked: it can only be made stricter.", cx));
        let parts = match form.at.step {
            0 => self.type_step(cx),
            NAMED => self.name_step(cx),
            2 => self.groups_step(cx),
            3 => {
                let mut parts = self.blocking_step(cx);
                let heading = if form.daily {
                    "How much each group may be used"
                } else {
                    "How each group locks"
                };
                parts.push(subheading(heading).into_any_element());
                parts.extend(self.rule_rows(cx));
                parts.extend(self.message_part());
                parts
            }
            4 => self.unlock_step(cx),
            _ => self.profile_review(cx),
        };
        let body = div()
            .flex()
            .flex_col()
            .gap_3()
            .children(locked)
            .children(parts);
        self.editor_page(title, "Profiles", body, cx)
    }

    /// A profile on a line; opened, what it holds and what can be done with it.
    fn profile_row(
        &self,
        shown: &Shown,
        index: usize,
        profile: &Profile,
        cx: &mut Context<Self>,
    ) -> ComplexProfileRow {
        let locked = self.model.locks.iter().any(|l| l.profile == profile.id);
        let opened = self.expanded.as_ref() == Some(&profile.id);
        let (desktop, phone) = self.devices(profile.groups.keys());
        let mut row =
            ComplexProfileRow::new(shown.name.clone(), shown.icon.clone(), shown.about.clone())
                .devices(desktop, phone)
                .opened(opened);
        if profile.unlock.emergency {
            let unlock = &profile.unlock;
            row = row.emergency(unlock.emergency_wait, unlock.emergency_open);
        }
        if let Some((word, unlocked)) = shown.state {
            row = row.state(word, unlocked);
        }
        if opened {
            let edited = profile.clone();
            let edit = BaseButton::new(("edit-profile", index), "Edit")
                .icon_only(true)
                .edit()
                .icon(IconName::Pencil)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.edit_profile(edited.clone(), false, REVIEW, window, cx);
                }));
            let id = profile.id.clone();
            let go = (!self.runs(&profile.id)).then(|| {
                BaseButton::new(("card-lock", index), "Lock")
                    .icon_only(true)
                    .go()
                    .icon(IconName::Lock)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.ask_lock(id.clone(), cx);
                    }))
            });
            let (id, name) = (profile.id.clone(), profile.name.clone());
            let delete = BaseButton::new(("delete-profile", index), "Delete")
                .icon_only(true)
                .danger()
                .icon(IconName::Trash)
                .disabled(locked)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.question = Some(Question {
                        title: format!("Delete {name}?").into(),
                        text: "Its groups stay.".into(),
                        action: "Delete".into(),
                        danger: true,
                        then: Then::Run(Box::new(Action::DeleteProfile(id.clone()))),
                    });
                    cx.notify();
                }));
            row = row
                .groups(self.chips(profile.groups.keys()))
                .apps(self.faces(profile.groups.keys()));
            if profile.is_daily() {
                let times = self.model.daily.iter();
                let times = times.filter(|d| profile.groups.contains_key(&d.group));
                for (line, _) in times.filter_map(|daily| self.time_line(daily)) {
                    row = row.time(line);
                }
            }
            row = row.action(edit);
            if let Some(go) = go {
                row = row.action(go);
            }
            row = row.action(delete);
        }
        let id = profile.id.clone();
        row.on_open(
            ("open-profile", index),
            cx.listener(move |this, _, _, cx| {
                let shut = this.expanded.as_ref() == Some(&id);
                this.expanded = (!shut).then(|| id.clone());
                cx.notify();
            }),
        )
    }

    /// The rows of one of the two lists, under its title, with what is leaving it.
    fn profile_section(&mut self, running: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        let rows: Vec<(String, Shown)> = self
            .model
            .profiles
            .iter()
            .filter(|profile| {
                let (desktop, phone) = self.devices(profile.groups.keys());
                let kinds = [(desktop, Platform::Desktop), (phone, Platform::Phone)];
                self.filtered(kinds.into_iter().filter(|k| k.0).map(|k| k.1))
            })
            .filter(|profile| self.runs(&profile.id) == running)
            .map(|profile| {
                let lock = self
                    .model
                    .locks
                    .iter()
                    .find(|l| l.profile == profile.id && !l.paused);
                let state = lock
                    .map(|lock| (lock_word(lock), false))
                    .or_else(|| running.then_some(("Open", true)));
                let shown = Shown {
                    profile: profile.id.clone(),
                    name: profile.name.clone().into(),
                    icon: profile.icon.clone().into(),
                    about: when(profile, self.model.twelve).into(),
                    state,
                    ..Shown::default()
                };
                (format!("profile-{}", profile.id), shown)
            })
            .collect();
        let count = rows.len();
        let keep = Motion::Page.time(cx.reduce_motion());
        let folds = if running {
            &mut self.profile_folds.0
        } else {
            &mut self.profile_folds.1
        };
        let rows: Vec<_> = folds
            .merge(rows, keep)
            .into_iter()
            .map(|item| {
                let found = self
                    .model
                    .profiles
                    .iter()
                    .enumerate()
                    .find(|(_, p)| p.id == item.shown.profile)
                    .map(|(index, p)| (index, p.clone()));
                let body = match found {
                    Some((index, profile)) if !item.leaving => self
                        .profile_row(&item.shown, index, &profile, cx)
                        .into_any_element(),
                    _ => ComplexProfileRow::new(
                        item.shown.name.clone(),
                        item.shown.icon.clone(),
                        item.shown.about.clone(),
                    )
                    .into_any_element(),
                };
                let id = SharedString::from(format!("{running}-{}", item.key));
                BaseFold::new(ElementId::Name(id), div().pb_3().child(body))
                    .coming(item.coming)
                    .leaving(item.leaving)
            })
            .collect();
        (!rows.is_empty()).then(|| {
            let title = if running { "Running" } else { "Not running" };
            let title = (count > 0).then(|| {
                let section = ComplexSection::new(format!("{title} · {count}"));
                if running { section.live() } else { section }
            });
            div()
                .flex()
                .flex_col()
                .child(div().pb_2().children(title))
                .children(rows)
                .into_any_element()
        })
    }

    fn profile_list(&mut self, cx: &mut Context<Self>) -> Page {
        let header = Self::header("Profiles", "What to lock, when, and how to get out.");
        let new = BaseButton::new("new-profile", "New profile")
            .primary()
            .icon_only(self.model.phone)
            .icon(IconName::Plus)
            .on_click(cx.listener(|this, _, window, cx| this.new_profile(window, cx)));
        if self.model.profiles.is_empty() {
            let empty =
                ComplexEmptyState::new("No profile yet", "Work, Study and Sleep are ready.")
                    .action(new);
            return Page::new(header, empty);
        }
        let running = self.profile_section(true, cx);
        let idle = self.profile_section(false, cx);
        let body = div()
            .flex()
            .flex_col()
            .gap_6()
            .children(self.filter_bar(cx))
            .children(self.error_line(cx))
            .children(running)
            .children(idle);
        Page::new(header.action(new), body)
    }
}
