//! Profiles: the step by step setup (S-UI-001) and editing one (S-UI-004).

use std::collections::{BTreeMap, BTreeSet};

use afe_lock_core::{
    App, Confirm, ICONS, Id, Method, OnOpen, Platform, Profile, Rule, Weekly, next_name,
    parse_daily_minutes, rule_stricter,
};
use chrono::{NaiveTime, Timelike as _, Weekday};
use gpui_kit::assets::IconName;
use gpui_kit::{
    AnyElement, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Styled as _, Window, div,
};

use super::model::said;
use super::{Action, Backend, INTERVALS, Question, Screens};
use crate::base::{
    BaseButton, BaseIconButton, BaseInput, BaseSegmented, BaseSwitch, TextState, app_icon, appear,
    focus_all, hex, icon_tile, note, text_state, tokens,
};
use crate::complex::{
    ComplexEmptyState, ComplexIconPicker, ComplexIntervalEditor, ComplexProfileCard,
    ComplexRuleRow, ComplexSection, ComplexSetupGuide, ComplexWeek,
};
use crate::design::{Motion, glyph, time_words};

const STEPS: [&str; 5] = ["Name and icon", "Groups", "Blocking", "Unlock", "Summary"];
const DAYS: [Weekday; 7] = [
    Weekday::Mon,
    Weekday::Tue,
    Weekday::Wed,
    Weekday::Thu,
    Weekday::Fri,
    Weekday::Sat,
    Weekday::Sun,
];
const INTERVAL_IDS: [&str; INTERVALS] = ["when-0", "when-1", "when-2", "when-3"];
const WAITS: [u32; 5] = [1, 5, 15, 30, 60];
const UNLOCKS: [u32; 4] = [5, 15, 30, 60];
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
    /// The step of the guide; `None` when an existing profile is edited.
    pub(super) step: Option<usize>,
    days: Vec<[bool; 7]>,
    /// Groups whose "Advanced" switch is on.
    advanced: BTreeSet<Id>,
    /// Daily times of one's own, as typed: of a group, or of one of its apps.
    typed: BTreeMap<Timing, Entity<TextState>>,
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

fn time(text: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(text, "%H:%M").ok()
}

fn days_of(weekly: &Weekly) -> [bool; 7] {
    DAYS.map(|day| weekly.days.contains(&day))
}

fn when(profile: &Profile) -> String {
    if profile.weekly.is_empty() {
        return "Only with \"Lock now\"".to_owned();
    }
    let names = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    profile
        .weekly
        .iter()
        .map(|weekly| {
            let on = days_of(weekly);
            let days = match on {
                [true, true, true, true, true, false, false] => "Mon to Fri".to_owned(),
                [true, true, true, true, true, true, true] => "Every day".to_owned(),
                _ => names
                    .iter()
                    .zip(on)
                    .filter_map(|(name, on)| on.then_some(*name))
                    .collect::<Vec<_>>()
                    .join(" "),
            };
            format!(
                "{days} {} to {}",
                weekly.from.format("%H:%M"),
                weekly.to.format("%H:%M")
            )
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

fn about(rule: &Rule, name: impl Fn(&App) -> String) -> String {
    let open = match rule.on_open {
        OnOpen::Close => "close",
        OnOpen::Fold => "fold",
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
        ways.push(format!(
            "wait {} min then confirm, for {} min",
            unlock.gate.wait_minutes, unlock.minutes
        ));
    }
    if unlock.emergency {
        ways.push("emergency unlock".to_owned());
    }
    if ways.is_empty() {
        "no way out before the end".to_owned()
    } else {
        ways.join(", ")
    }
}

impl<B: Backend> Screens<B> {
    pub(super) fn new_profile(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut profile = Profile {
            id: self.new_id("profile"),
            name: next_name(
                "Profile",
                self.model.profiles.iter().map(|p| p.name.as_str()),
            ),
            ..Profile::default()
        };
        profile.icon = "briefcase".into();
        profile.unlock.gate.methods.insert(Method::Wait);
        profile.unlock.gate.wait_minutes = 5;
        profile.unlock.minutes = 15;
        self.edit_profile(profile, Some(0), window, cx);
        // Typing replaces the name given by default.
        focus_all(&self.fields.name, window, cx);
    }

    /// A field for a daily time, holding `minutes`.
    fn time_field(
        minutes: Option<u32>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<TextState> {
        let field = text_state(window, cx, "2h45", "");
        if let Some(minutes) = minutes {
            Self::set(&field, &time_words(minutes), window, cx);
        }
        Self::watch(&field, cx);
        field
    }

    pub(super) fn edit_profile(
        &mut self,
        profile: Profile,
        step: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        Self::set(&self.fields.name, &profile.name, window, cx);
        let message = profile.message.clone().unwrap_or_default();
        Self::set(&self.fields.message, &message, window, cx);
        for (weekly, (from, to)) in profile.weekly.iter().zip(&self.fields.times) {
            Self::set(from, &weekly.from.format("%H:%M").to_string(), window, cx);
            Self::set(to, &weekly.to.format("%H:%M").to_string(), window, cx);
        }
        self.error = None;
        let mut advanced = BTreeSet::new();
        let mut typed = BTreeMap::new();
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
                    let field = Self::time_field(Some(minutes), window, cx);
                    typed.insert((id.clone(), app), field);
                }
            }
        }
        self.profile = Some(ProfileForm {
            days: profile.weekly.iter().map(days_of).collect(),
            before: profile.clone(),
            profile,
            step,
            advanced,
            typed,
        });
        cx.notify();
    }

    /// The form with what is typed in the fields, or why it cannot be.
    fn filled(&self, cx: &Context<Self>) -> Result<Profile, String> {
        let Some(form) = &self.profile else {
            return Err("Nothing is being edited".into());
        };
        let mut profile = form.profile.clone();
        profile.name = Self::typed(&self.fields.name, cx);
        let message = Self::typed(&self.fields.message, cx);
        profile.message = (!message.is_empty()).then_some(message);
        profile.weekly = Vec::new();
        for (on, (from, to)) in form.days.iter().zip(&self.fields.times) {
            let days: Vec<Weekday> = DAYS
                .iter()
                .zip(on)
                .filter_map(|(&day, &on)| on.then_some(day))
                .collect();
            let (Some(from), Some(to)) = (time(&Self::typed(from, cx)), time(&Self::typed(to, cx)))
            else {
                return Err("Write times like 09:00".into());
            };
            if days.is_empty() {
                return Err("Choose at least one day".into());
            }
            profile.weekly.push(Weekly { days, from, to });
        }
        for ((group, app), field) in &form.typed {
            if let Some(rule) = profile.groups.get_mut(group) {
                let minutes = parse_daily_minutes(&Self::typed(field, cx)).map_err(said)?;
                set_time(rule, app, Some(minutes));
            }
        }
        Ok(profile)
    }

    /// Why the guide cannot leave this step.
    fn incomplete(&self, step: usize, cx: &Context<Self>) -> Option<String> {
        let form = self.profile.as_ref()?;
        match step {
            0 => Self::typed(&self.fields.name, cx)
                .is_empty()
                .then(|| "Give the profile a name".into()),
            1 => form
                .profile
                .groups
                .is_empty()
                .then(|| "Choose at least one group".into()),
            2 => self.filled(cx).err(),
            _ => None,
        }
    }

    fn next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(step) = self.profile.as_ref().and_then(|f| f.step) else {
            return;
        };
        if let Some(why) = self.incomplete(step, cx) {
            self.error = Some(why.into());
        } else if step + 1 < STEPS.len() {
            if let Ok(profile) = self.filled(cx)
                && step >= 2
                && let Some(form) = &mut self.profile
            {
                form.profile = profile;
            }
            self.error = None;
            if let Some(form) = &mut self.profile {
                form.step = Some(step + 1);
            }
        } else {
            self.save_profile(window, cx);
        }
        cx.notify();
    }

    fn save_profile(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.filled(cx) {
            Ok(profile) if profile.name.is_empty() => {
                self.error = Some("Give the profile a name".into());
            }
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
                cx.notify();
            }));
        vec![
            named.into_any_element(),
            note("Icon", cx).into_any_element(),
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
                            Self::set(f, from, window, cx);
                            Self::set(t, to, window, cx);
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

    fn new_group_button(&self, cx: &mut Context<Self>) -> BaseButton {
        BaseButton::new("guide-group", "New group")
            .quiet()
            .icon(IconName::Plus)
            .on_click(cx.listener(|this, _, window, cx| this.group_from_profile(window, cx)))
    }

    fn groups_step(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(form) = &self.profile else {
            return Vec::new();
        };
        let tiles = self.group_tiles(
            "profile-groups",
            |id| form.profile.groups.contains_key(id),
            |this, id| {
                if let Some(form) = &mut this.profile
                    && form.profile.groups.remove(&id).is_none()
                {
                    form.profile.groups.insert(id, Rule::default());
                }
                this.error = None;
            },
            cx,
        );
        let new = self.new_group_button(cx);
        vec![
            tiles.into_any_element(),
            div().flex().child(new).into_any_element(),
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
        let field = form.typed.get(&timing);
        let chosen = match field {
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
        let typed = field.map(|field| BaseInput::new(field, "Daily time").narrow());
        let choices = BaseSegmented::new(id, labels)
            .chosen(chosen)
            .barred(barred)
            .on_pick(cx.listener(move |this, picked: &usize, window, cx| {
                let Some(form) = &mut this.profile else {
                    return;
                };
                if let Some(&(_, minutes)) = DAILY.get(*picked) {
                    form.typed.remove(&timing);
                    if let Some(rule) = form.profile.groups.get_mut(&timing.0) {
                        set_time(rule, &timing.1, minutes);
                    }
                } else if !form.typed.contains_key(&timing) {
                    let field = Self::time_field(now, window, cx);
                    focus_all(&field, window, cx);
                    form.typed.insert(timing.clone(), field);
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
            .children(typed)
    }

    /// Each chosen group with its choices.
    fn rule_rows(&self, removable: bool, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(form) = &self.profile else {
            return Vec::new();
        };
        let locked = self
            .model
            .locks
            .iter()
            .any(|l| l.profile == form.profile.id);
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
                vec!["Close", "Fold"],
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
            let advanced = form.advanced.contains(&group.id);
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
                .apps(self.faces([&group.id]))
                .switch("Advanced", switch)
                .control("An open app", open)
                .control("Warn first", warning)
                .control("Daily time, all its apps", daily);
            if advanced {
                let apps = self.model.apps.iter().filter_map(|item| {
                    let held = |a: &&App| a.platform == Platform::Desktop && a.id == item.id;
                    Some((item, group.apps.iter().find(held)?))
                });
                let lines: Vec<_> = apps
                    .enumerate()
                    .map(|(nth, (item, app))| {
                        let name = div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(app_icon(item.icon.as_deref(), 24.))
                            .child(item.name.clone());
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
            if removable {
                let id = group.id.clone();
                row = row.remove(
                    BaseIconButton::new(("remove-group", index), IconName::X, "Take out")
                        // One added just now can still be taken out.
                        .disabled(locked && form.before.groups.contains_key(&group.id))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(form) = &mut this.profile {
                                form.profile.groups.remove(&id);
                                form.typed.retain(|timing, _| timing.0 != id);
                                form.advanced.remove(&id);
                            }
                            this.error = None;
                            cx.notify();
                        })),
                );
            }
            rows.push(div().id(("rule", index)).child(row).into_any_element());
        }
        rows
    }

    fn blocking_step(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(form) = &self.profile else {
            return Vec::new();
        };
        let locked = self
            .model
            .locks
            .iter()
            .any(|l| l.profile == form.profile.id);
        let mut parts: Vec<AnyElement> = Vec::new();
        for (index, ((days, (from, to)), id)) in form
            .days
            .iter()
            .zip(&self.fields.times)
            .zip(INTERVAL_IDS)
            .enumerate()
        {
            let saved = form.before.weekly.get(index).filter(|_| locked);
            let editor = ComplexIntervalEditor::new(id, *days, "", "")
                .kept(saved.map_or([false; 7], days_of))
                .frozen_times(saved.is_some())
                .fields(from, to)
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
                    Self::set(from, "09:00", window, cx);
                    Self::set(to, "17:00", window, cx);
                }
                cx.notify();
            }));
        parts.push(div().flex().child(add).into_any_element());
        parts
    }

    fn message_part(&self) -> Vec<AnyElement> {
        vec![
            "Message on the block screen".into_any_element(),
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
        let locked = self
            .model
            .locks
            .iter()
            .any(|l| l.profile == form.profile.id);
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
                    cx.notify();
                }));
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(switch)
                .child(name)
                .into_any_element()
        };
        let mut parts = Vec::new();
        if locked {
            parts.push(note("Frozen while it is locked.", cx).into_any_element());
        }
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
            let minutes = |id: &'static str,
                           values: &'static [u32],
                           now: u32,
                           set: fn(&mut Profile, u32),
                           cx: &mut Context<Self>| {
                let labels = values.iter().map(|v| format!("{v} min"));
                BaseSegmented::new(id, labels)
                    .chosen(values.iter().position(|&v| v == now).unwrap_or(0))
                    .disabled(locked)
                    .on_pick(cx.listener(move |this, index: &usize, _, cx| {
                        if let (Some(form), Some(&value)) = (&mut this.profile, values.get(*index))
                        {
                            set(&mut form.profile, value);
                        }
                        cx.notify();
                    }))
                    .into_any_element()
            };
            parts.push("Wait".into_any_element());
            parts.push(minutes(
                "wait-minutes",
                &WAITS,
                unlock.gate.wait_minutes,
                |p, v| p.unlock.gate.wait_minutes = v,
                cx,
            ));
            parts.push("Then stay unlocked for".into_any_element());
            parts.push(minutes(
                "unlock-minutes",
                &UNLOCKS,
                unlock.minutes,
                |p, v| p.unlock.minutes = v,
                cx,
            ));
            let confirm =
                BaseSegmented::new("confirm", ["Within 5 minutes", "Until the lock ends"])
                    .chosen(usize::from(unlock.gate.confirm == Confirm::UntilLockEnds))
                    .disabled(locked)
                    .on_pick(cx.listener(|this, index: &usize, _, cx| {
                        if let Some(form) = &mut this.profile {
                            form.profile.unlock.gate.confirm = if *index == 0 {
                                Confirm::WithinFiveMinutes
                            } else {
                                Confirm::UntilLockEnds
                            };
                        }
                        cx.notify();
                    }));
            parts.push("Confirm".into_any_element());
            parts.push(confirm.into_any_element());
        }
        parts.push(switch(
            "urgent",
            "Emergency unlock (1 hour wait, once a week)",
            unlock.emergency,
            |p, on| p.unlock.emergency = on,
            cx,
        ));
        parts.push(switch(
            "final",
            "A used-up daily time stays locked",
            unlock.used_time_final,
            |p, on| p.unlock.used_time_final = on,
            cx,
        ));
        parts
    }

    fn summary_step(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Ok(profile) = self.filled(cx) else {
            return Vec::new();
        };
        let title = div()
            .flex()
            .items_center()
            .gap_3()
            .child(icon_tile(&profile.icon, 44., cx))
            .child(profile.name.clone());
        let line = |label: String, value: String, cx: &mut Context<Self>| {
            div()
                .flex()
                .flex_col()
                .child(note(label, cx))
                .child(value)
                .into_any_element()
        };
        let mut parts = vec![title.into_any_element()];
        for group in &self.model.groups {
            let Some(rule) = profile.groups.get(&group.id) else {
                continue;
            };
            let name = |app: &App| {
                let item = self.model.apps.iter().find(|a| a.id == app.id);
                item.map_or_else(|| app.id.clone(), |a| a.name.clone())
            };
            parts.push(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(note(format!("{} · {}", group.name, about(rule, name)), cx))
                    .child(Self::app_names(self.faces([&group.id]), cx))
                    .into_any_element(),
            );
        }
        parts.push(line("Locks".into(), when(&profile), cx));
        parts.push(line("Way out".into(), way_out(&profile), cx));
        if let Some(message) = &profile.message {
            parts.push(line("Message".into(), message.clone(), cx));
        }
        if way_out(&profile).starts_with("no way out") {
            parts.push(
                div()
                    .text_color(hex(tokens(cx).c.warning))
                    .child("While it is locked, nothing will open these apps.")
                    .into_any_element(),
            );
        }
        parts
    }

    pub(super) fn profiles(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let Some(form) = &self.profile else {
            return self.profile_list(cx);
        };
        let leave = cx.listener(|this, _: &gpui_kit::ClickEvent, _, cx| {
            this.profile = None;
            this.error = None;
            cx.notify();
        });
        if let Some(step) = form.step {
            let parts = match step {
                0 => self.name_step(cx),
                1 => self.groups_step(cx),
                2 => {
                    let mut parts = self.blocking_step(cx);
                    parts.push(note("How each group locks", cx).into_any_element());
                    parts.extend(self.rule_rows(false, cx));
                    parts.extend(self.message_part());
                    parts
                }
                3 => self.unlock_step(cx),
                _ => self.summary_step(cx),
            };
            let mut guide = ComplexSetupGuide::new("guide", &STEPS, step)
                .last("Create profile")
                .on_cancel(leave)
                .on_back(cx.listener(|this, _, _, cx| {
                    if let Some(step) = this.profile.as_mut().and_then(|f| f.step.as_mut()) {
                        *step = step.saturating_sub(1);
                    }
                    this.error = None;
                    cx.notify();
                }))
                .on_next(cx.listener(|this, _, window, cx| this.next(window, cx)));
            guide.extend(parts);
            if let Some(error) = &self.error {
                guide = guide.error(error.clone());
            }
            return div()
                .flex()
                .flex_col()
                .gap_5()
                .child(Self::header("New profile", "One thing at a time."))
                .child(guide)
                .into_any_element();
        }
        let save = BaseButton::new("save-profile", "Save profile")
            .primary()
            .on_click(cx.listener(|this, _, window, cx| this.save_profile(window, cx)));
        let back = BaseButton::new("leave-profile", "Cancel")
            .way_back()
            .on_click(leave);
        let section = |title: &'static str, parts: Vec<AnyElement>| {
            let mut section = ComplexSection::new(title);
            section.extend(parts);
            section
        };
        let locked = self
            .model
            .locks
            .iter()
            .any(|l| l.profile == form.profile.id);
        let out: Vec<Id> = self
            .model
            .groups
            .iter()
            .filter(|g| !form.profile.groups.contains_key(&g.id))
            .map(|g| g.id.clone())
            .collect();
        let name = self.profile_name_part(cx);
        let mut when = self.blocking_step(cx);
        when.extend(self.message_part());
        let mut what = self.rule_rows(true, cx);
        let adds: Vec<_> = out
            .into_iter()
            .enumerate()
            .filter_map(|(index, id)| {
                let group = self.model.groups.iter().find(|g| g.id == id)?;
                Some(
                    BaseButton::new(("add-group", index), format!("Add {}", group.name))
                        .icon(glyph(&group.icon).0)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(form) = &mut this.profile {
                                form.profile.groups.insert(id.clone(), Rule::default());
                            }
                            this.error = None;
                            cx.notify();
                        })),
                )
            })
            .collect();
        let new = self.new_group_button(cx);
        what.push(
            div()
                .flex()
                .flex_wrap()
                .gap_2()
                .children(adds)
                .child(new)
                .into_any_element(),
        );
        let unlock = self.unlock_step(cx);
        let error = self
            .error
            .clone()
            .map(|text| div().text_color(hex(tokens(cx).c.danger)).child(text));
        let locked = locked.then(|| note("It is locked: it can only be made stricter.", cx));
        div()
            .flex()
            .flex_col()
            .gap_6()
            .child(Self::header("Profile", "Change any part, then save."))
            .children(locked)
            .child(section("Name and icon", name))
            .child(section("When", when))
            .child(section("What gets locked, and how", what))
            .child(section("Way out", unlock))
            .children(error)
            .child(div().flex().gap_2().child(save).child(back))
            .into_any_element()
    }

    fn profile_card(
        &self,
        index: usize,
        profile: &Profile,
        cx: &mut Context<Self>,
    ) -> ComplexProfileCard {
        let lock = self.model.locks.iter().find(|l| l.profile == profile.id);
        let locked = lock.is_some();
        let status = match lock {
            Some(lock) => format!("until {}", lock.until),
            None => self
                .model
                .next
                .iter()
                .find(|n| n.profile == profile.id)
                .map_or_else(|| "Lock now only".to_owned(), |n| n.at.clone()),
        };
        let id = profile.id.clone();
        let go = BaseIconButton::new(("card-lock", index), IconName::Lock, "Lock for 1 hour")
            .on_click(cx.listener(move |this, _, window, cx| {
                this.ask_to_lock(id.clone(), 60, true, window, cx);
            }));
        let edited = profile.clone();
        let edit = BaseIconButton::new(("edit-profile", index), IconName::Pencil, "Edit").on_click(
            cx.listener(move |this, _, window, cx| {
                this.edit_profile(edited.clone(), None, window, cx);
            }),
        );
        let (id, name) = (profile.id.clone(), profile.name.clone());
        let delete = BaseIconButton::new(("delete-profile", index), IconName::Trash, "Delete")
            .disabled(locked)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.question = Some(Question {
                    title: format!("Delete {name}?").into(),
                    text: "Its groups stay.".into(),
                    action: "Delete".into(),
                    danger: true,
                    then: Action::DeleteProfile(id.clone()),
                });
                cx.notify();
            }));
        let days =
            std::array::from_fn(|day| profile.weekly.iter().any(|w| w.days.contains(&DAYS[day])));
        let minutes = |t: NaiveTime| (t.hour() * 60 + t.minute()) as u16;
        let hours = profile
            .weekly
            .iter()
            .map(|w| (minutes(w.from), minutes(w.to)))
            .collect();
        let (desktop, phone) = self.devices(profile.groups.keys());
        ComplexProfileCard::new(profile.name.clone(), profile.icon.clone(), status, locked)
            .devices(desktop, phone)
            .week(ComplexWeek::new(
                days,
                hours,
                glyph(&profile.icon).1,
                when(profile),
            ))
            .groups(self.chips(profile.groups.keys()))
            .apps(self.faces(profile.groups.keys()))
            .action(go)
            .action(edit)
            .action(delete)
    }

    fn profile_list(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let header = Self::header("Profiles", "What to lock, when, and how to get out.");
        let new = BaseButton::new("new-profile", "New profile")
            .primary()
            .icon(IconName::Plus)
            .on_click(cx.listener(|this, _, window, cx| this.new_profile(window, cx)));
        let page = div().flex().flex_col().gap_6();
        if self.model.profiles.is_empty() {
            return page
                .child(header)
                .child(
                    ComplexEmptyState::new("No profile yet", "Work, Study and Sleep are ready.")
                        .action(new),
                )
                .into_any_element();
        }
        let cards: Vec<_> = self
            .model
            .profiles
            .iter()
            .enumerate()
            .map(|(index, profile)| self.profile_card(index, profile, cx))
            .collect();
        let error = self
            .error
            .clone()
            .map(|text| div().text_color(hex(tokens(cx).c.danger)).child(text));
        page.child(header.action(new))
            .children(error)
            .child(self.grid("profiles", 2, cards))
            .into_any_element()
    }
}
