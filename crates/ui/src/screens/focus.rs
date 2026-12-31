//! Focus: the saved ones, their steps, and the one running (S-UI-005).

use std::collections::BTreeSet;

use afe_lock_core::{
    App as Listed, Devices, Gate, Method, Mode, OnOpen, READY, Ready, Session, Target, next_name,
    tr,
};
use gpui_kit::assets::IconName;
use gpui_kit::{
    AnyElement, App, Context, IntoElement, ParentElement as _, Styled as _, Window, div,
};

use super::editor::Stepper;
use super::{Action, Backend, Page, Question, Running, Screens, Then, Way};
use crate::base::{BaseButton, BaseInput, BaseSegmented, icon_tile, note, subheading};
use crate::complex::{
    AppFace, ComplexFocusCard, ComplexFocusTimer, ComplexIconPicker, ComplexSection,
};

/// Keys of the words table, translated where the steps are drawn.
pub(super) const STEPS: [&str; 5] = [
    "focus.step.name",
    "common.groups",
    "focus.step.time",
    "focus.step.rules",
    "focus.step.review",
];
const REVIEW: usize = STEPS.len() - 1;
const TIMERS: [u32; 5] = [15, 25, 45, 60, 90];
const WORKS: [u32; 2] = [25, 50];
const BREAKS: [u32; 2] = [5, 10];
const ROUNDS: [u32; 3] = [2, 4, 6];
const STOP_WAIT: u32 = 5;

/// A Focus being made or edited.
pub(super) struct FocusForm {
    session: Session,
    before: Session,
    pub(super) at: Stepper,
}

/// 0 timer, 1 Pomodoro, 2 stopwatch.
fn tab(mode: Mode) -> usize {
    match mode {
        Mode::Timer { .. } => 0,
        Mode::Pomodoro { .. } => 1,
        Mode::Stopwatch => 2,
    }
}

/// How long it lasts, big, and its unit.
fn length(mode: Mode) -> (String, String) {
    match mode {
        Mode::Timer { minutes } => (minutes.to_string(), "min".to_owned()),
        Mode::Pomodoro {
            work,
            short_break,
            rounds,
            ..
        } => (format!("{work}/{short_break}"), format!("× {rounds}")),
        Mode::Stopwatch => ("∞".to_owned(), String::new()),
    }
}

fn kind(mode: Mode) -> String {
    match mode {
        Mode::Timer { minutes } => tr!("focus.kind_timer", n = minutes),
        Mode::Pomodoro {
            work,
            short_break,
            rounds,
            ..
        } => tr!(
            "focus.kind_pomodoro",
            work = work,
            pause = short_break,
            rounds = rounds
        ),
        Mode::Stopwatch => tr!("focus.stopwatch").to_owned(),
    }
}

const WHERE: [(Devices, &str); 3] = [
    (Devices::This, "focus.this_device"),
    (Devices::Other, "focus.other_devices"),
    (Devices::Both, "focus.both"),
];

fn rules(session: &Session) -> String {
    let open = match session.on_open {
        OnOpen::Close => tr!("focus.apps_closed"),
        OnOpen::Fold => tr!("focus.apps_minimized"),
    };
    let stop = match &session.stop {
        Some(gate) => tr!("focus.stops_after", n = gate.wait_minutes),
        None => tr!("focus.stops_any_time").to_owned(),
    };
    format!("{open} · {stop}")
}

fn labelled(label: &'static str, control: BaseSegmented) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(subheading(label))
        .child(control)
        .into_any_element()
}

impl<B: Backend> Screens<B> {
    pub(super) fn new_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let session = Session {
            id: self.backend.new_id("session"),
            name: next_name(
                tr!("common.focus"),
                self.model.saved.iter().map(|s| s.name.as_str()),
            ),
            icon: "headphones".into(),
            mode: Mode::Timer { minutes: 25 },
            groups: BTreeSet::new(),
            stop: None,
            // Every paired device, unless said otherwise.
            devices: if self.model.devices.is_empty() {
                Devices::This
            } else {
                Devices::Both
            },
            on_open: OnOpen::Close,
        };
        self.edit_focus(session, true, 0, window, cx);
    }

    pub(super) fn edit_focus(
        &mut self,
        mut session: Session,
        new: bool,
        step: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A group deleted since it was picked has no tile left to unpick it.
        session
            .groups
            .retain(|id| self.model.groups.iter().any(|g| &g.id == id));
        Self::set(&self.fields.name, &session.name, window, cx);
        self.error = None;
        self.focus = Some(FocusForm {
            before: session.clone(),
            session,
            at: Stepper::new(new, step, STEPS.len()),
        });
        cx.notify();
    }

    /// The Focus with what is typed.
    fn focus_typed(&self, form: &FocusForm, cx: &App) -> Session {
        let mut session = form.session.clone();
        session.name = Self::typed(&self.fields.name, cx);
        // A stopwatch can always be stopped.
        if session.mode == Mode::Stopwatch {
            session.stop = None;
        }
        session
    }

    pub(super) fn focus_unsaved(&self, cx: &App) -> bool {
        self.focus
            .as_ref()
            .is_some_and(|form| self.focus_typed(form, cx) != form.before)
    }

    pub(super) fn focus_why_not(&self, step: usize, cx: &App) -> Option<String> {
        let form = self.focus.as_ref()?;
        match step {
            0 if Self::typed(&self.fields.name, cx).is_empty() => {
                Some(tr!("focus.need_name").into())
            }
            1 if form.session.groups.is_empty() => Some(tr!("focus.need_group").into()),
            _ => None,
        }
    }

    /// Does `action` with the Focus edited, and leaves the editor if it is done.
    fn finish_focus(
        &mut self,
        action: fn(Session) -> Action,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.complete(cx) {
            return;
        }
        let Some(form) = &self.focus else {
            return;
        };
        let session = self.focus_typed(form, cx);
        if self.run(action(session), window, cx) {
            self.focus = None;
        }
    }

    pub(super) fn save_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.finish_focus(Action::Save, window, cx);
    }

    /// Runs it once, without saving it.
    pub(super) fn start_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.finish_focus(Action::Start, window, cx);
    }

    /// Changes the Focus edited.
    fn change_focus(&mut self, change: impl FnOnce(&mut Session), cx: &mut Context<Self>) {
        if let Some(form) = &mut self.focus {
            change(&mut form.session);
        }
        self.error = None;
        cx.notify();
    }

    fn focus_name_part(&self, form: &FocusForm, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let named = div()
            .flex()
            .items_center()
            .gap_3()
            .child(icon_tile(&form.session.icon, 56., cx))
            .child(BaseInput::new(&self.fields.name, tr!("focus.name")));
        let icons = ComplexIconPicker::new(
            "focus-icon",
            &afe_lock_core::ICONS,
            form.session.icon.clone(),
        )
        .phone(self.model.phone)
        .on_pick(cx.listener(|this, index: &usize, _, cx| {
            if let Some(&icon) = afe_lock_core::ICONS.get(*index) {
                this.change_focus(|s| s.icon = icon.into(), cx);
            }
        }));
        vec![
            named.into_any_element(),
            subheading(tr!("focus.icon")).into_any_element(),
            icons.into_any_element(),
        ]
    }

    fn focus_time_part(&self, form: &FocusForm, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mode = form.session.mode;
        let words = [
            tr!("focus.timer"),
            tr!("focus.pomodoro"),
            tr!("focus.stopwatch"),
        ];
        let tabs = BaseSegmented::new("focus-mode", words)
            .chosen(tab(mode))
            .on_pick(cx.listener(|this, index: &usize, _, cx| {
                let picked = *index;
                this.change_focus(
                    |s| {
                        // Picking the kind already chosen keeps its lengths.
                        if tab(s.mode) != picked {
                            s.mode = match picked {
                                0 => Mode::Timer { minutes: 25 },
                                1 => Mode::POMODORO,
                                _ => Mode::Stopwatch,
                            };
                        }
                    },
                    cx,
                );
            }));
        let pick = |id: &'static str,
                    values: &'static [u32],
                    unit: &'static str,
                    now: u32,
                    set: fn(&mut Mode, u32),
                    cx: &mut Context<Self>| {
            // A length set elsewhere highlights nothing.
            let chosen = values
                .iter()
                .position(|&v| v == now)
                .unwrap_or(values.len());
            BaseSegmented::new(id, values.iter().map(|v| format!("{v}{unit}")))
                .chosen(chosen)
                .on_pick(cx.listener(move |this, index: &usize, _, cx| {
                    if let Some(&value) = values.get(*index) {
                        this.change_focus(|s| set(&mut s.mode, value), cx);
                    }
                }))
        };
        let mut parts = vec![tabs.into_any_element()];
        match mode {
            Mode::Timer { minutes } => parts.push(labelled(
                tr!("focus.for"),
                pick(
                    "timer",
                    &TIMERS,
                    " min",
                    minutes,
                    |m, v| {
                        if let Mode::Timer { minutes } = m {
                            *minutes = v;
                        }
                    },
                    cx,
                ),
            )),
            Mode::Pomodoro {
                work,
                short_break,
                rounds,
                ..
            } => parts.extend([
                labelled(
                    tr!("focus.work"),
                    pick(
                        "work",
                        &WORKS,
                        " min",
                        work,
                        |m, v| {
                            if let Mode::Pomodoro { work, .. } = m {
                                *work = v;
                            }
                        },
                        cx,
                    ),
                ),
                labelled(
                    tr!("focus.break"),
                    pick(
                        "break",
                        &BREAKS,
                        " min",
                        short_break,
                        |m, v| {
                            if let Mode::Pomodoro { short_break, .. } = m {
                                *short_break = v;
                            }
                        },
                        cx,
                    ),
                ),
                labelled(
                    tr!("focus.rounds"),
                    pick(
                        "rounds",
                        &ROUNDS,
                        "",
                        rounds,
                        |m, v| {
                            if let Mode::Pomodoro { rounds, .. } = m {
                                *rounds = v;
                            }
                        },
                        cx,
                    ),
                ),
            ]),
            Mode::Stopwatch => {
                parts.push(note(tr!("focus.stopwatch_about"), cx).into_any_element())
            }
        }
        parts
    }

    fn focus_rules_part(&self, form: &FocusForm, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let words = [tr!("focus.close_them"), tr!("focus.minimize_them")];
        let open = BaseSegmented::new("focus-open", words)
            .chosen(usize::from(form.session.on_open == OnOpen::Fold))
            .on_pick(cx.listener(|this, index: &usize, _, cx| {
                let fold = *index == 1;
                this.change_focus(
                    |s| s.on_open = if fold { OnOpen::Fold } else { OnOpen::Close },
                    cx,
                );
            }));
        let mut parts = vec![labelled(tr!("focus.open_apps"), open)];
        if form.session.mode != Mode::Stopwatch {
            let words = [
                tr!("focus.any_time").to_owned(),
                tr!("focus.after_wait", n = STOP_WAIT),
            ];
            let stop = BaseSegmented::new("focus-stop", words)
                .chosen(usize::from(form.session.stop.is_some()))
                .on_pick(cx.listener(|this, index: &usize, _, cx| {
                    let gate = (*index == 1).then(|| Gate {
                        methods: BTreeSet::from([Method::Wait]),
                        wait_minutes: STOP_WAIT,
                        ..Gate::default()
                    });
                    this.change_focus(|s| s.stop = gate, cx);
                }));
            parts.push(labelled(tr!("focus.stopping"), stop));
        }
        if !self.model.devices.is_empty() {
            let chosen = WHERE.iter().position(|w| w.0 == form.session.devices);
            let devices = BaseSegmented::new("focus-where", WHERE.map(|w| tr!(w.1)))
                .chosen(chosen.unwrap_or(0))
                .on_pick(cx.listener(|this, index: &usize, _, cx| {
                    if let Some(&(devices, _)) = WHERE.get(*index) {
                        this.change_focus(|s| s.devices = devices, cx);
                    }
                }));
            parts.push(labelled(tr!("focus.block_on"), devices));
        }
        parts
    }

    /// The names of these groups, in one line.
    fn group_names(&self, groups: &BTreeSet<String>) -> String {
        self.chips(groups)
            .iter()
            .map(|g| g.name.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// The icon and name, then each part, with what changed.
    fn focus_review(&self, form: &FocusForm, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let session = self.focus_typed(form, cx);
        let before = &form.before;
        let name = vec![Self::review_name(&session.icon, session.name.clone(), cx)];
        let groups = vec![
            self.group_names(&session.groups).into_any_element(),
            Self::app_names(self.faces(&session.groups), cx).into_any_element(),
        ];
        let time = vec![kind(session.mode).into_any_element()];
        let mut said = rules(&session);
        if !self.model.devices.is_empty()
            && let Some((_, name)) = WHERE.iter().find(|w| w.0 == session.devices)
        {
            said = tr!("focus.blocks_on", rules = said, name = tr!(*name));
        }
        let rule = vec![said.into_any_element()];
        let renamed = session.name != before.name || session.icon != before.icon;
        [
            (
                tr!("focus.step.name"),
                "edit-name",
                "changed-name",
                renamed,
                name,
            ),
            (
                tr!("common.groups"),
                "edit-groups",
                "changed-groups",
                session.groups != before.groups,
                groups,
            ),
            (
                tr!("focus.step.time"),
                "edit-time",
                "changed-time",
                session.mode != before.mode,
                time,
            ),
            (
                tr!("focus.step.rules"),
                "edit-rules",
                "changed-rules",
                session.stop != before.stop || session.on_open != before.on_open,
                rule,
            ),
        ]
        .into_iter()
        .enumerate()
        .map(|(step, (title, edit, tag, differs, parts))| {
            self.review_part(title, edit, step, differs.then_some(tag), parts, cx)
        })
        .collect()
    }

    fn focus_editor(&self, form: &FocusForm, cx: &mut Context<Self>) -> Page {
        let title = if form.at.new {
            tr!("focus.new").to_owned()
        } else {
            form.before.name.clone()
        };
        let parts = match form.at.step {
            0 => self.focus_name_part(form, cx),
            1 => vec![
                self.group_tiles(
                    "focus-groups",
                    |id| form.session.groups.contains(id),
                    |_| false,
                    |this, id| {
                        if let Some(form) = &mut this.focus
                            && !form.session.groups.remove(&id)
                        {
                            form.session.groups.insert(id);
                        }
                        this.error = None;
                    },
                    cx,
                )
                .into_any_element(),
            ],
            2 => self.focus_time_part(form, cx),
            3 => self.focus_rules_part(form, cx),
            _ => self.focus_review(form, cx),
        };
        let body = div().flex().flex_col().gap_3().children(parts);
        self.editor_page(title, tr!("common.focus"), body, cx)
    }

    fn running_focus(&self, running: &Running, cx: &mut Context<Self>) -> AnyElement {
        let id = running.session.id.clone();
        let timer = ComplexFocusTimer::new(
            "focus-run",
            tab(running.session.mode),
            running.part,
            running.time.clone(),
        )
        .running(true)
        .status(running.status.clone())
        .without_button();
        let way = self.way_out(100, Target::Session(id), &running.way, cx);
        let locked = self.group_names(&running.session.groups);
        let done = matches!(running.way, Way::None).then(|| note(tr!("focus.ends_by_itself"), cx));
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_3()
            .child(timer)
            .child(note(tr!("focus.locked", names = locked), cx))
            .child(way)
            .children(done)
            .into_any_element()
    }

    fn focus_card(
        &self,
        index: usize,
        session: &Session,
        cx: &mut Context<Self>,
    ) -> ComplexFocusCard {
        let run = session.clone();
        let start = BaseButton::new(("start-focus", index), tr!("focus.start"))
            .go()
            .icon(IconName::Play)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.run(Action::Start(run.clone()), window, cx);
            }));
        let edited = session.clone();
        let edit = BaseButton::new(("edit-focus", index), tr!("common.edit"))
            .edit()
            .icon(IconName::Pencil)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.edit_focus(edited.clone(), false, 0, window, cx);
            }));
        let (id, name) = (session.id.clone(), session.name.clone());
        let delete = BaseButton::new(("delete-focus", index), tr!("common.delete"))
            .danger()
            .icon(IconName::Trash)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.menu = None;
                this.question = Some(Question {
                    title: tr!("focus.delete_ask", name = name).into(),
                    text: tr!("focus.groups_stay").into(),
                    action: tr!("common.delete").into(),
                    danger: true,
                    then: Then::Run(Box::new(Action::Forget(id.clone()))),
                });
                cx.notify();
            }));
        let (long, unit) = length(session.mode);
        let opened = session.clone();
        let card = ComplexFocusCard::new(session.name.clone(), session.icon.clone(), long, unit)
            .apps(self.faces(&session.groups))
            .action(start);
        // On a phone, a tap on the card edits it.
        let card = if self.model.phone {
            card.action(self.more("more-focus", index, delete, cx))
        } else {
            card.action(edit).action(delete)
        };
        card.on_open(
            ("open-focus", index),
            cx.listener(move |this, _, window, cx| {
                this.edit_focus(opened.clone(), false, REVIEW, window, cx);
            }),
        )
    }

    /// Makes the groups it still lacks from the apps of its kinds, saves it and starts it.
    fn start_ready(&mut self, ready: &Ready, window: &mut Window, cx: &mut Context<Self>) {
        let apps = self.model.apps.iter().filter(|a| !a.away);
        let apps: Vec<_> = apps
            .filter_map(|a| {
                let app = Listed {
                    platform: a.platform,
                    id: a.id.clone(),
                };
                a.kind.map(|kind| (app, kind))
            })
            .collect();
        let made = ready.groups(&apps);
        let has = |screens: &Self, id: &str| screens.model.groups.iter().any(|g| g.id == id);
        for group in made {
            // A group made before keeps the apps it has now.
            if !has(self, &group.id) && !self.run(Action::SaveGroup(group), window, cx) {
                return;
            }
        }
        let ids = ready.kinds.iter().map(|kind| kind.group_id());
        let groups: BTreeSet<_> = ids.filter(|id| has(self, id)).collect();
        if groups.is_empty() {
            self.error = Some(tr!("focus.no_app_found").into());
            cx.notify();
            return;
        }
        let devices = if self.model.devices.is_empty() {
            Devices::This
        } else {
            Devices::Both
        };
        let session = ready.session(groups, devices);
        if self.run(Action::Save(session.clone()), window, cx) {
            self.run(Action::Start(session), window, cx);
        }
    }

    /// Offered until it is saved; after that it is a Focus like the others.
    fn ready_card(
        &self,
        index: usize,
        ready: &'static Ready,
        cx: &mut Context<Self>,
    ) -> ComplexFocusCard {
        let apps = self.model.apps.iter().filter(|a| !a.away);
        let faces = apps
            .filter(|a| a.kind.is_some_and(|kind| ready.kinds.contains(&kind)))
            .map(|a| AppFace {
                name: a.label().into(),
                icon: a.icon.clone(),
                away: a.away,
                coming: a.coming,
            })
            .collect();
        let start = BaseButton::new(("ready", index), tr!("focus.start"))
            .go()
            .icon(IconName::Play)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.start_ready(ready, window, cx);
            }));
        let (long, unit) = length(ready.mode);
        ComplexFocusCard::new(tr!(ready.name), ready.icon, long, unit)
            .apps(faces)
            .action(start)
    }

    pub(super) fn focus_page(&mut self, cx: &mut Context<Self>) -> Page {
        if let Some(form) = &self.focus {
            return self.focus_editor(form, cx);
        }
        let header = Self::header(tr!("common.focus"), tr!("focus.about"));
        if let Some(running) = &self.model.running {
            return Page::new(header, self.running_focus(running, cx));
        }
        let new = BaseButton::new("new-focus", tr!("focus.new"))
            .primary()
            .icon_only(self.model.phone)
            .icon(IconName::Plus)
            .on_click(cx.listener(|this, _, window, cx| this.new_focus(window, cx)));
        let cards: Vec<_> = self
            .model
            .saved
            .iter()
            .enumerate()
            .map(|(index, session)| self.focus_card(index, session, cx))
            .collect();
        let offered: Vec<_> = READY
            .iter()
            .enumerate()
            .filter(|(_, ready)| self.model.saved.iter().all(|s| s.id != ready.id))
            .map(|(index, ready)| self.ready_card(index, ready, cx))
            .collect();
        let offered = (!offered.is_empty()).then(|| {
            ComplexSection::new(tr!("focus.ready_made")).child(self.grid("ready", 2, offered))
        });
        let body = div()
            .flex()
            .flex_col()
            .gap_6()
            .children(self.error_line(cx))
            .child(self.grid("saved", 2, cards))
            .children(offered);
        Page::new(header.action(new), body)
    }
}
