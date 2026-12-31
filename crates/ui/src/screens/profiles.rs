//! Profiles: the step by step setup (S-UI-001) and editing one (S-UI-004).

use std::collections::{BTreeMap, BTreeSet};

use afe_lock_core::words;
use afe_lock_core::{
    App, Confirm, EMERGENCY_MINUTES, EVERY_DAY, ICONS, Id, Method, OnOpen, Platform, Profile, Rule,
    Weekly, next_name, rule_stricter, tr,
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
    Action, AppItem, Backend, INTERVALS, Page, Question, Screens, Then, hour_digits, hour_words,
    parse_hour,
};
use crate::base::{
    BaseButton, BaseDialog, BaseDuration, BaseFold, BaseInput, BaseSegmented, BaseSwitch, BaseTile,
    BaseWheel, TextState, Turned, app_icon, appear, hex, icon, note, subheading, tokens,
};
use crate::complex::{
    ComplexEmptyState, ComplexIconPicker, ComplexIntervalEditor, ComplexProfileRow, ComplexRuleRow,
    ComplexSection, picked_icon,
};
use crate::design::{Motion, glyph, time_words};

pub(super) const STEPS: [&str; 6] = [
    "profile.step_type",
    "profile.step_named",
    "common.groups",
    "profile.step_blocking",
    "profile.step_unlock",
    "profile.step_review",
];
pub(super) const REVIEW: usize = STEPS.len() - 1;
/// The step that asks for the name.
pub(super) const NAMED: usize = 1;
/// What each group of a new Daily time profile may be used, until set otherwise.
const DAILY_DEFAULT: u32 = 60;
/// Each type: its name, what it does, its icon.
const TYPES: [(&str, &str, IconName); 2] = [
    (
        "profile.schedule",
        "profile.schedule_about",
        IconName::CalendarClock,
    ),
    ("profile.daily", "profile.daily_about", IconName::Timer),
];
const INTERVAL_IDS: [&str; INTERVALS] = ["when-0", "when-1", "when-2", "when-3"];
const WAITS: [u32; 5] = [1, 5, 15, 30, 60];
const WARNINGS: [(&str, u32); 5] = [
    ("profile.warning_none", 0),
    ("1m", 1),
    ("2m", 2),
    ("5m", 5),
    ("10m", 10),
];
const DAILY: [(&str, Option<u32>); 5] = [
    ("∞", None),
    ("15m", Some(15)),
    ("30m", Some(30)),
    ("1h", Some(60)),
    ("2h", Some(120)),
];
/// Name, icon, days, from, to.
const STARTS: [(&str, &str, usize, &str, &str); 3] = [
    ("profile.start_work", "briefcase", 5, "09:00", "17:00"),
    ("profile.start_study", "book-open", 5, "18:00", "20:00"),
    ("profile.start_sleep", "moon", 7, "23:00", "07:00"),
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

/// The wheels of one hour.
pub(super) struct HourWheels {
    hours: Entity<BaseWheel>,
    minutes: Entity<BaseWheel>,
    /// AM or PM, on a 12 hour clock.
    half: Option<Entity<BaseWheel>>,
}

impl HourWheels {
    /// The wheels are `<prefix>-hours`, `<prefix>-minutes` and `<prefix>-half`.
    fn new(prefix: &str, at: NaiveTime, twelve: bool, cx: &mut Ui) -> Self {
        let words = |range: std::ops::Range<u32>| range.map(|n| format!("{n:02}").into()).collect();
        let hours: Vec<SharedString> = if twelve {
            [12, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]
                .map(|n| n.to_string().into())
                .to_vec()
        } else {
            words(0..24)
        };
        let mut wheel = |part: &str, words: Vec<SharedString>, chosen: usize| {
            let id = format!("{prefix}-{part}");
            cx.new(|_| BaseWheel::new(id, words, chosen))
        };
        let (hour, minute, half) = Self::places(at, twelve);
        HourWheels {
            hours: wheel("hours", hours, hour),
            minutes: wheel("minutes", words(0..60), minute),
            half: twelve.then(|| wheel("half", vec!["AM".into(), "PM".into()], half)),
        }
    }

    /// Where each wheel stands for an hour.
    fn places(at: NaiveTime, twelve: bool) -> (usize, usize, usize) {
        let hour = if twelve { at.hour() % 12 } else { at.hour() };
        (
            hour as usize,
            at.minute() as usize,
            usize::from(at.hour() >= 12),
        )
    }

    fn all(&self) -> impl Iterator<Item = &Entity<BaseWheel>> {
        [&self.hours, &self.minutes]
            .into_iter()
            .chain(self.half.as_ref())
    }

    fn time(&self, cx: &Ui) -> NaiveTime {
        let on = |wheel: &Entity<BaseWheel>| wheel.read(cx).chosen() as u32;
        let hours = on(&self.hours) + self.half.as_ref().map_or(0, |half| 12 * on(half));
        NaiveTime::from_hms_opt(hours, on(&self.minutes), 0).unwrap_or_default()
    }

    pub(super) fn set(&self, at: NaiveTime, cx: &mut Ui) {
        let (hour, minute, half) = Self::places(at, self.half.is_some());
        for (wheel, place) in self.all().zip([hour, minute, half]) {
            wheel.update(cx, |wheel, cx| wheel.set(place, cx));
        }
    }

    fn element(&self) -> gpui_kit::Div {
        div()
            .flex()
            .justify_center()
            .items_center()
            .gap_2()
            .child(self.hours.clone())
            .child(":")
            .child(self.minutes.clone())
            .children(self.half.clone())
    }
}

/// The hour being rolled on a phone.
pub(super) struct HourPick {
    /// Which hours, and whether their start (0) or their end (1).
    interval: usize,
    part: usize,
    wheels: HourWheels,
}

/// What is unfolded in the page; one thing at a time.
pub(super) enum Unfolded {
    /// The wheels of both ends of some hours, on a computer.
    Hours {
        interval: usize,
        ends: [HourWheels; 2],
    },
    /// The wheels of a length of one's own, named after what they unfolded from.
    Length(SharedString),
}

/// The wheels of a length of one's own, unfolded in the middle of the form.
fn length_fold(wheels: &BaseDuration, cx: &mut Ui) -> AnyElement {
    let panel = div()
        .debug_selector(|| "length-fold".into())
        .child(wheels.element());
    let centred = div().flex().justify_center().child(panel);
    appear("length-fold", Motion::Control, centred, cx).into_any_element()
}

/// "Other" or "Custom", with the length on its wheels.
fn own_label(name: &'static str, wheels: Option<&BaseDuration>, cx: &Ui) -> SharedString {
    match wheels {
        Some(wheels) => {
            let time = time_words(wheels.minutes(cx));
            match name {
                "common.other" => tr!("profile.other_length", time = time),
                _ => tr!("profile.custom_length", time = time),
            }
            .into()
        }
        None => words::tr(name).into(),
    }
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
    match on {
        [true, true, true, true, true, false, false] => tr!("profile.week_days").to_owned(),
        [true, true, true, true, true, true, true] => tr!("profile.every_day").to_owned(),
        _ => EVERY_DAY
            .into_iter()
            .zip(on)
            .filter(|&(_, on)| on)
            .map(|(day, _)| words::day(day))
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
        return tr!("profile.by_time", days = day_words(counted(profile)));
    }
    if profile.weekly.is_empty() {
        return tr!("profile.only_lock_now").to_owned();
    }
    profile
        .weekly
        .iter()
        .map(|weekly| {
            tr!(
                "profile.hours",
                days = day_words(days_of(weekly)),
                from = hour_words(weekly.from, twelve),
                to = hour_words(weekly.to, twelve)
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
        OnOpen::Close => tr!("profile.close"),
        OnOpen::Fold => tr!("profile.minimize"),
    };
    let warning = match rule.warning_minutes {
        0 => tr!("profile.no_warning").to_owned(),
        minutes => tr!("profile.min_warning", n = minutes),
    };
    let daily = rule
        .daily_minutes
        .map(|minutes| {
            let time = time_words(minutes);
            format!(" · {}", tr!("profile.a_day", time = time))
        })
        .unwrap_or_default();
    let apps: String = rule
        .app_minutes
        .iter()
        .map(|(app, &minutes)| format!(" · {} {}", name(app), time_words(minutes)))
        .collect();
    format!("{open} · {warning}{daily}{apps}")
}

/// `None` when nothing opens it before the end.
fn way_out(profile: &Profile) -> Option<String> {
    let unlock = &profile.unlock;
    let mut ways = Vec::new();
    if unlock.gate.methods.contains(&Method::Wait) {
        let confirm = match unlock.gate.confirm {
            Confirm::Within => {
                let time = time_words(unlock.gate.confirm_minutes);
                tr!("profile.confirm_within", time = time)
            }
            Confirm::UntilLockEnds => tr!("profile.confirm_any").to_owned(),
        };
        ways.push(tr!(
            "profile.wait_then",
            n = unlock.gate.wait_minutes,
            confirm = confirm
        ));
    }
    // Set up with a paired phone: they can be here without being offered on a computer.
    for (method, words) in [
        (Method::Barcode, "profile.scan_barcode"),
        (Method::Nfc, "profile.tap_nfc"),
        (Method::Code, "profile.enter_code"),
    ] {
        if unlock.gate.methods.contains(&method) {
            ways.push(words::tr(words).to_owned());
        }
    }
    if unlock.emergency {
        ways.push(tr!(
            "profile.emergency_way",
            wait = length(unlock.emergency_wait),
            open = length(unlock.emergency_open)
        ));
    }
    (!ways.is_empty()).then(|| ways.join(", "))
}

/// 20 min, 30 min, 1 hour.
fn length(minutes: u32) -> String {
    if minutes == 60 {
        tr!("profile.one_hour").to_owned()
    } else {
        tr!("profile.minutes", n = minutes)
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
                tr!("profile.new_name"),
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
        for (interval, weekly) in profile.weekly.iter().enumerate() {
            self.write_hour(interval, 0, weekly.from, window, cx);
            self.write_hour(interval, 1, weekly.to, window, cx);
        }
        let own = profile.unlock.gate.confirm_minutes;
        let confirm = (own != 5).then(|| self.page_wheels("confirm", own, cx));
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
                    let wheels = self.page_wheels("own-time", minutes, cx);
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
            return Err(tr!("profile.nothing_edited").into());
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
                return Err(tr!("profile.choose_confirm").into());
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
                return Err(tr!("profile.choose_day").into());
            }
            for ((group, app), wheels) in &form.own {
                if let Some(rule) = profile.groups.get_mut(group) {
                    set_time(rule, app, Some(wheels.minutes(cx)));
                }
            }
            if !profile.groups.values().all(Rule::is_timed) {
                return Err(tr!("profile.daily_each").into());
            }
            return Ok(profile);
        }
        for rule in profile.groups.values_mut() {
            rule.daily_minutes = None;
            rule.app_minutes.clear();
        }
        for (interval, on) in form.days.iter().enumerate().take(INTERVALS) {
            let days: Vec<Weekday> = EVERY_DAY
                .iter()
                .zip(on)
                .filter_map(|(&day, &on)| on.then_some(day))
                .collect();
            let hour = |part| self.hour_at(interval, part, cx);
            let (Some(from), Some(to)) = (hour(0), hour(1)) else {
                let like = if self.model.twelve {
                    tr!("profile.like_12")
                } else {
                    tr!("profile.like_24")
                };
                return Err(like.into());
            };
            if days.is_empty() {
                return Err(tr!("profile.choose_day").into());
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
                .then(|| tr!("profile.need_name").into()),
            2 => form
                .profile
                .groups
                .is_empty()
                .then(|| tr!("profile.need_group").into()),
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
                    .child(div().child(words::tr(name)))
                    .child(note(words::tr(about), cx));
                BaseTile::new(("type", index), words::tr(name), form.daily == daily)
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
            Err(why) => self.refuse(why.into(), cx),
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
            .child(picked_icon(&form.profile.icon, self.model.phone, cx))
            .child(BaseInput::new(&self.fields.name, tr!("profile.name_label")));
        let icons = ComplexIconPicker::new("profile-icon", &ICONS, form.profile.icon.clone())
            .phone(self.model.phone)
            .on_pick(cx.listener(|this, index: &usize, _, cx| {
                if let (Some(form), Some(&icon)) = (&mut this.profile, ICONS.get(*index)) {
                    form.profile.icon = icon.into();
                }
                this.error = None;
                cx.notify();
            }));
        vec![
            named.into_any_element(),
            subheading(tr!("profile.icon")).into_any_element(),
            icons.into_any_element(),
        ]
    }

    fn name_step(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let starts: Vec<_> = STARTS
            .iter()
            .enumerate()
            .map(|(index, start)| {
                BaseButton::new(("start", index), words::tr(start.0))
                    .secondary()
                    .icon(glyph(start.1).0)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let (name, icon, days, from, to) = STARTS[index];
                        Self::set(&this.fields.name, words::tr(name), window, cx);
                        for (part, text) in [from, to].into_iter().enumerate() {
                            if let Some(at) = parse_hour(text) {
                                this.write_hour(0, part, at, window, cx);
                            }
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
        parts.push(note(tr!("profile.start_from"), cx).into_any_element());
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
        let now = self.hour_at(interval, part, cx).unwrap_or_default();
        let wheels = HourWheels::new("wheel", now, self.model.twelve, cx);
        self.wheel = Some(HourPick {
            interval,
            part,
            wheels,
        });
        cx.notify();
    }

    /// Wheels on a page of a computer turn by scrolling only once clicked.
    fn page_wheels(&self, id: &str, minutes: u32, cx: &mut Context<Self>) -> BaseDuration {
        let wheels = Self::duration(id, 23, minutes, cx);
        if !self.model.phone {
            wheels.guard(cx);
        }
        wheels
    }

    /// "Other" or "Custom" was pressed: unfolds its wheels, or folds them if it already had
    /// them.
    fn pick_length(&mut self, id: &str, had: bool) {
        self.unfolded_on = self.page_number();
        let open = matches!(&self.unfolded, Some(Unfolded::Length(open)) if open.as_ref() == id);
        self.unfolded = (!(had && open)).then(|| Unfolded::Length(id.to_owned().into()));
    }

    /// "Pick time" was pressed.
    pub(super) fn toggle_hours(
        &mut self,
        interval: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let open = matches!(&self.unfolded, Some(Unfolded::Hours { interval: open, .. })
            if *open == interval);
        if open {
            self.unfolded = None;
            cx.notify();
            return;
        }
        let ends = [(0, "from"), (1, "to")].map(|(part, name)| {
            let at = self.hour_at(interval, part, cx).unwrap_or_default();
            let wheels = HourWheels::new(name, at, self.model.twelve, cx);
            for wheel in wheels.all() {
                wheel.update(cx, |wheel, _| wheel.guard());
                cx.subscribe_in(wheel, window, move |this, _, _: &Turned, window, cx| {
                    this.write_turned(part, window, cx);
                })
                .detach();
            }
            wheels
        });
        self.unfolded = Some(Unfolded::Hours { interval, ends });
        self.unfolded_on = self.page_number();
        cx.notify();
    }

    /// Writes an hour in its field, and picks its AM or PM.
    fn write_hour(
        &mut self,
        interval: usize,
        part: usize,
        at: NaiveTime,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(field) = self.hour_field(interval, part) else {
            return;
        };
        self.pm[interval][part] = at.hour() >= 12;
        Self::set(&field, &hour_digits(at, self.model.twelve), window, cx);
    }

    /// The hour `typed` in a field says, with its AM or PM on a 12 hour clock.
    pub(super) fn hour_of(&self, typed: &str, interval: usize, part: usize) -> Option<NaiveTime> {
        if !self.model.twelve {
            return parse_hour(typed);
        }
        let half = if self.pm[interval][part] { "PM" } else { "AM" };
        parse_hour(&format!("{typed} {half}"))
    }

    fn hour_at(&self, interval: usize, part: usize, cx: &Ui) -> Option<NaiveTime> {
        let field = self.hour_field(interval, part)?;
        self.hour_of(&Self::typed(&field, cx), interval, part)
    }

    /// AM or PM was pressed beside an hour.
    fn pick_half(&mut self, interval: usize, part: usize, pm: bool, cx: &mut Context<Self>) {
        self.pm[interval][part] = pm;
        if let Some(Unfolded::Hours {
            interval: open,
            ends,
        }) = &self.unfolded
            && *open == interval
            && let Some(at) = self.hour_at(interval, part, cx)
        {
            ends[part].set(at, cx);
        }
        self.error = None;
        cx.notify();
    }

    /// Writes the hour an unfolded end was turned to.
    fn write_turned(&mut self, part: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Unfolded::Hours { interval, ends }) = &self.unfolded else {
            return;
        };
        let (interval, at) = (*interval, ends[part].time(cx));
        self.write_hour(interval, part, at, window, cx);
        self.error = None;
        cx.notify();
    }

    fn hour_fold(&self, interval: usize, cx: &mut Ui) -> Option<AnyElement> {
        let Some(Unfolded::Hours {
            interval: open,
            ends,
        }) = &self.unfolded
        else {
            return None;
        };
        if *open != interval {
            return None;
        }
        let end = |name: &'static str, wheels: &HourWheels| {
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_1()
                .child(note(name, cx))
                .child(wheels.element())
        };
        let panel = div()
            .debug_selector(|| "hour-fold".into())
            .flex()
            .flex_wrap()
            .justify_center()
            .gap_6()
            .child(end(tr!("common.from"), &ends[0]))
            .child(end(tr!("setup.to"), &ends[1]));
        let centred = div().flex().justify_center().child(panel);
        Some(appear("hour-fold", Motion::Control, centred, cx).into_any_element())
    }

    /// What is typed in the two fields of some hours.
    pub fn hours_typed(&self, interval: usize, cx: &Ui) -> [String; 2] {
        [0, 1].map(|part| {
            self.hour_field(interval, part)
                .map_or_else(String::new, |field| Self::typed(&field, cx))
        })
    }

    /// Whether PM is picked beside each of the two hours.
    pub fn hours_pm(&self, interval: usize) -> [bool; 2] {
        self.pm.get(interval).copied().unwrap_or_default()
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
        let at = pick.wheels.time(cx);
        self.write_hour(pick.interval, pick.part, at, window, cx);
        self.error = None;
        cx.notify();
    }

    pub(super) fn wheel_dialog(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let pick = self.wheel.as_ref()?;
        let title = if pick.part == 0 {
            tr!("common.from")
        } else {
            tr!("setup.to")
        };
        let dialog = BaseDialog::new(
            "hour-pick",
            title,
            tr!("profile.roll_hour"),
            tr!("common.set"),
        )
        .child(pick.wheels.element())
        .on_cancel(cx.listener(|this, _, _, cx| {
            this.wheel = None;
            cx.notify();
        }))
        .on_confirm(cx.listener(|this, _, window, cx| this.set_hour(window, cx)));
        Some(Self::overlay("hour-dialog", dialog, cx))
    }

    fn new_group_button(&self, cx: &mut Context<Self>) -> BaseButton {
        BaseButton::new("guide-group", tr!("profile.new_group"))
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
    ) -> (gpui_kit::Div, Option<AnyElement>) {
        let Some((form, rule)) = self
            .profile
            .as_ref()
            .and_then(|f| Some((f, f.profile.groups.get(&timing.0)?)))
        else {
            return (div(), None);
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
        let labels = DAILY
            .iter()
            .map(|d| SharedString::from(d.0))
            .chain([own_label("common.other", own, cx)]);
        let unfolded =
            matches!(&self.unfolded, Some(Unfolded::Length(open)) if open.as_ref() == id);
        let panel = own
            .filter(|_| unfolded)
            .map(|wheels| length_fold(wheels, cx));
        let choices = BaseSegmented::new(id.clone(), labels)
            .chosen(chosen)
            .barred(barred)
            .on_pick(cx.listener(move |this, picked: &usize, _, cx| {
                let had = this
                    .profile
                    .as_ref()
                    .is_some_and(|form| form.own.contains_key(&timing));
                if let Some(&(_, minutes)) = DAILY.get(*picked) {
                    if let Some(form) = &mut this.profile {
                        form.own.remove(&timing);
                        if let Some(rule) = form.profile.groups.get_mut(&timing.0) {
                            set_time(rule, &timing.1, minutes);
                        }
                    }
                } else {
                    if !had {
                        let wheels = this.page_wheels(&id, now.unwrap_or(DAILY_DEFAULT), cx);
                        if let Some(form) = &mut this.profile {
                            form.own.insert(timing.clone(), wheels);
                        }
                    }
                    this.pick_length(&id, had);
                }
                this.error = None;
                cx.notify();
            }));
        (div().child(choices), panel)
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
                vec![tr!("profile.rule_close"), tr!("profile.rule_minimize")],
                usize::from(rule.on_open == OnOpen::Fold),
                |rule, i| {
                    rule.on_open = if i == 0 { OnOpen::Close } else { OnOpen::Fold };
                },
                cx,
            );
            let warning = pick(
                "rule-warning",
                WARNINGS
                    .iter()
                    // "1m" and the like are no keys: they come back as they are.
                    .map(|w| words::tr(w.0))
                    .collect(),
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
            let (daily, panel) = self.daily_choice(
                format!("rule-daily-{index}"),
                (group.id.clone(), None),
                was,
                cx,
            );
            let advanced = form.daily && form.advanced.contains(&group.id);
            let id = group.id.clone();
            let switch = BaseSwitch::new(
                ("advanced", index),
                tr!("profile.advanced_of", name = group.name),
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
                row = row.control(tr!("profile.an_open_app"), open);
            }
            row = row.control(tr!("profile.warn_first"), warning);
            if form.daily {
                row = row
                    .switch(tr!("profile.advanced"), switch)
                    .control(tr!("profile.daily_all"), daily)
                    .panel(panel);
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
                        let (choice, panel) = self.daily_choice(
                            format!("app-time-{index}-{nth}"),
                            (group.id.clone(), Some(app.clone())),
                            was,
                            cx,
                        );
                        let line = div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(name)
                            .child(choice);
                        div().flex().flex_col().gap_2().child(line).children(panel)
                    })
                    .collect();
                let more = div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(note(tr!("profile.each_app"), cx))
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
            parts.push(subheading(tr!("profile.days_counted")).into_any_element());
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
            // A phone rolls the hour; a computer types it, or unfolds the wheels.
            let fold = self.hour_fold(index, cx);
            let editor = if self.model.phone {
                editor.on_time(cx.listener(move |this, part: &usize, _, cx| {
                    this.pick_hour(index, *part, cx);
                }))
            } else {
                let label = if fold.is_some() {
                    tr!("profile.hide_wheels")
                } else {
                    tr!("profile.pick_time")
                };
                let pick = BaseButton::new(("pick-time", index), label)
                    .secondary()
                    .icon(IconName::Clock)
                    .disabled(saved.is_some())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.toggle_hours(index, window, cx);
                    }));
                editor.fields(from, to).after(pick)
            };
            let editor = if self.model.twelve {
                editor.halves(self.pm[index]).on_half(cx.listener(
                    move |this, &(part, pm): &(usize, bool), _, cx| {
                        this.pick_half(index, part, pm, cx);
                    },
                ))
            } else {
                editor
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
            let remove = BaseButton::new(("remove-time", index), tr!("profile.remove_hours"))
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
                    .children(fold)
                    .child(div().flex().child(remove))
                    .into_any_element(),
            );
        }
        if form.days.is_empty() {
            parts.push(note(tr!("profile.no_hours"), cx).into_any_element());
        }
        let add = BaseButton::new("add-time", tr!("profile.add_hours"))
            .secondary()
            .icon(IconName::Plus)
            .disabled(form.days.len() >= INTERVALS)
            .on_click(cx.listener(|this, _, window, cx| {
                let Some(form) = &mut this.profile else {
                    return;
                };
                let index = form.days.len();
                form.days.push(std::array::from_fn(|day| day < 5));
                for (part, hour) in [(0, 9), (1, 17)] {
                    let at = NaiveTime::from_hms_opt(hour, 0, 0).unwrap_or_default();
                    this.write_hour(index, part, at, window, cx);
                }
                cx.notify();
            }));
        parts.push(div().flex().child(add).into_any_element());
        parts
    }

    fn message_part(&self) -> Vec<AnyElement> {
        vec![
            subheading(tr!("profile.message_heading")).into_any_element(),
            BaseInput::new(&self.fields.message, tr!("profile.message_label")).into_any_element(),
        ]
    }

    fn remove_interval(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.unfolded = None;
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
                self.pm[index + slot] = self.pm[index + slot + 1];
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
            parts.push(note(tr!("profile.frozen"), cx).into_any_element());
        }
        if form.daily {
            let only = tr!("profile.used_up");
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
            tr!("profile.by_waiting"),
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
            parts.push(subheading(tr!("profile.wait")).into_any_element());
            parts.push(explain("wait-note", tr!("profile.wait_note"), cx));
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
            let labels = [
                tr!("profile.five_minutes").into(),
                tr!("profile.until_end").into(),
                own_label("common.custom", form.confirm.as_ref(), cx),
            ];
            let confirm = BaseSegmented::new("confirm", labels)
                .chosen(chosen)
                .disabled(locked)
                .on_pick(cx.listener(|this, index: &usize, _, cx| {
                    let now = this.profile.as_ref();
                    let had = now.is_some_and(|f| f.confirm.is_some());
                    let minutes = now.map_or(5, |f| f.profile.unlock.gate.confirm_minutes);
                    let custom =
                        (*index == 2 && !had).then(|| this.page_wheels("confirm", minutes, cx));
                    if *index == 2 {
                        this.pick_length("confirm", had);
                    }
                    if let Some(form) = &mut this.profile {
                        if *index != 2 {
                            form.confirm = None;
                        } else if custom.is_some() {
                            form.confirm = custom;
                        }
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
            parts.push(subheading(tr!("profile.confirm_for")).into_any_element());
            parts.push(explain("confirm-note", tr!("profile.confirm_note"), cx));
            parts.push(confirm.into_any_element());
            let unfolded = matches!(&self.unfolded, Some(Unfolded::Length(open))
                if open.as_ref() == "confirm");
            if let Some(wheels) = form.confirm.as_ref().filter(|_| unfolded) {
                parts.push(length_fold(wheels, cx));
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
                    tr!("profile.by_barcode"),
                    "register-barcode-first",
                    |p, on| set_method(p, Method::Barcode, on),
                ),
                (
                    Method::Nfc,
                    "unlock-nfc",
                    tr!("profile.by_nfc"),
                    "register-nfc-first",
                    |p, on| set_method(p, Method::Nfc, on),
                ),
            ];
            for (method, id, name, first, set) in objects {
                let on = unlock.gate.methods.contains(&method);
                if self.model.keys.contains(&method) || on {
                    parts.push(switch(id, name, on, set, cx));
                } else {
                    let how = note(tr!("profile.register_first", name = name), cx);
                    parts.push(how.debug_selector(|| first.into()).into_any_element());
                }
            }
        }
        parts.push(switch(
            "urgent",
            tr!("profile.emergency_weekly"),
            unlock.emergency,
            |p, on| p.unlock.emergency = on,
            cx,
        ));
        if unlock.emergency {
            parts.push(subheading(tr!("profile.emergency_wait")).into_any_element());
            parts.push(minutes(
                "emergency-wait",
                &EMERGENCY_MINUTES,
                unlock.emergency_wait,
                |p, v| p.unlock.emergency_wait = v,
                cx,
            ));
            parts.push(subheading(tr!("profile.then_opens")).into_any_element());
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
        let kind = vec![
            tr!(
                "common.labelled",
                label = words::tr(kind.0),
                value = words::tr(kind.1)
            )
            .into_any_element(),
        ];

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
                note(
                    tr!(
                        "common.labelled",
                        label = group.name,
                        value = about(rule, app_name)
                    ),
                    cx,
                )
                .into_any_element(),
            );
        }
        if let Some(message) = &profile.message {
            rules.push(note(tr!("profile.message_is", message = message), cx).into_any_element());
        }

        let way = way_out(&profile);
        let shut = way.is_none();
        let way = way.unwrap_or_else(|| tr!("profile.no_way_out").to_owned());
        let mut unlock = vec![way.into_any_element()];
        let warning = |id: &'static str, text: &'static str, cx: &Ui| {
            div()
                .debug_selector(move || id.into())
                .text_color(hex(tokens(cx).c.warning))
                .child(text)
                .into_any_element()
        };
        if shut {
            unlock.push(warning("no-way-out", tr!("profile.nothing_opens"), cx));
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
                tr!("profile.lost_object"),
                cx,
            ));
        }

        // The name first, then each part, each with the step that edits it.
        [
            (
                tr!("profile.step_named"),
                NAMED,
                "edit-name",
                "changed-name",
                changed.name,
                name,
            ),
            (
                tr!("profile.step_type"),
                0,
                "edit-type",
                "changed-type",
                changed.kind,
                kind,
            ),
            (
                tr!("common.groups"),
                2,
                "edit-groups",
                "changed-groups",
                changed.groups,
                groups,
            ),
            (
                tr!("profile.step_blocking"),
                3,
                "edit-blocking",
                "changed-blocking",
                changed.blocking,
                rules,
            ),
            (
                tr!("profile.step_unlock"),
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
            tr!("profile.new_title").to_owned()
        } else {
            form.before.name.clone()
        };
        let locked = (!form.at.new && self.locked(&form.profile.id))
            .then(|| note(tr!("profile.stricter_only"), cx));
        let parts = match form.at.step {
            0 => self.type_step(cx),
            NAMED => self.name_step(cx),
            2 => self.groups_step(cx),
            3 => {
                let mut parts = self.blocking_step(cx);
                let heading = if form.daily {
                    tr!("profile.how_much")
                } else {
                    tr!("profile.how_locks")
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
        self.editor_page(title, tr!("common.profiles"), body, cx)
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
            let edit = BaseButton::new(("edit-profile", index), tr!("common.edit"))
                .icon_only(true)
                .edit()
                .icon(IconName::Pencil)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.edit_profile(edited.clone(), false, REVIEW, window, cx);
                }));
            let id = profile.id.clone();
            let go = (!self.runs(&profile.id)).then(|| {
                BaseButton::new(("card-lock", index), tr!("common.lock"))
                    .icon_only(true)
                    .go()
                    .icon(IconName::Lock)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.ask_lock(id.clone(), cx);
                    }))
            });
            let (id, name) = (profile.id.clone(), profile.name.clone());
            let delete = BaseButton::new(("delete-profile", index), tr!("common.delete"))
                .icon_only(true)
                .danger()
                .icon(IconName::Trash)
                .disabled(locked)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.question = Some(Question {
                        title: tr!("profile.delete_title", name = name).into(),
                        text: tr!("profile.groups_stay").into(),
                        action: tr!("common.delete").into(),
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
                    .or_else(|| running.then_some((tr!("profile.open"), true)));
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
            let title = if running {
                tr!("profile.running")
            } else {
                tr!("profile.not_running")
            };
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
        let header = Self::header(tr!("common.profiles"), tr!("profile.about"));
        let new = BaseButton::new("new-profile", tr!("profile.new_title"))
            .primary()
            .icon_only(self.model.phone)
            .icon(IconName::Plus)
            .on_click(cx.listener(|this, _, window, cx| this.new_profile(window, cx)));
        if self.model.profiles.is_empty() {
            let empty =
                ComplexEmptyState::new(tr!("profile.none_yet"), tr!("profile.ready")).action(new);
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
