//! Focus sessions (S-UI-005).

use std::collections::BTreeSet;

use afe_lock_core::{Devices, Gate, Method, Mode, OnOpen, Session, Target};
use gpui_kit::assets::IconName;
use gpui_kit::{AnyElement, Context, IntoElement, ParentElement as _, Styled as _, div};

use super::{Action, Backend, Screens, Way};
use crate::base::{BaseButton, BaseIconButton, BaseSegmented, hex, note, tokens};
use crate::complex::{ComplexFocusCard, ComplexFocusTimer, ComplexSection};
use crate::design::Hue;

const TIMERS: [u32; 5] = [15, 25, 45, 60, 90];
const WORKS: [u32; 2] = [25, 50];
const BREAKS: [u32; 2] = [5, 10];
const ROUNDS: [u32; 3] = [2, 4, 6];

/// What is chosen before starting.
pub(super) struct FocusForm {
    mode: usize,
    timer: usize,
    work: usize,
    rest: usize,
    rounds: usize,
    groups: BTreeSet<String>,
    wait_to_stop: bool,
    fold: bool,
}

impl Default for FocusForm {
    fn default() -> Self {
        FocusForm {
            mode: 0,
            timer: 1,
            work: 0,
            rest: 0,
            rounds: 1,
            groups: BTreeSet::new(),
            wait_to_stop: false,
            fold: false,
        }
    }
}

impl FocusForm {
    fn length(&self) -> Mode {
        match self.mode {
            0 => Mode::Timer {
                minutes: TIMERS[self.timer],
            },
            1 => Mode::Pomodoro {
                work: WORKS[self.work],
                short_break: BREAKS[self.rest],
                long_break: 15,
                rounds: ROUNDS[self.rounds],
            },
            _ => Mode::Stopwatch,
        }
    }
}

fn kind(mode: Mode) -> String {
    match mode {
        Mode::Timer { minutes } => format!("Timer {minutes} min"),
        Mode::Pomodoro {
            work,
            short_break,
            rounds,
            ..
        } => format!("Pomodoro {work}/{short_break} × {rounds}"),
        Mode::Stopwatch => "Stopwatch".to_owned(),
    }
}

impl<B: Backend> Screens<B> {
    fn chosen_session(&mut self) -> Session {
        let mode = self.focus.length();
        let stop = (self.focus.wait_to_stop && mode != Mode::Stopwatch).then(|| Gate {
            methods: BTreeSet::from([Method::Wait]),
            wait_minutes: 5,
            ..Gate::default()
        });
        Session {
            id: self.new_id("session"),
            name: kind(mode),
            mode,
            groups: self.focus.groups.clone(),
            stop,
            devices: Devices::This,
            on_open: if self.focus.fold {
                OnOpen::Fold
            } else {
                OnOpen::Close
            },
        }
    }

    pub(super) fn focus_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        // A group deleted since it was picked has no tile left to unpick it.
        self.focus
            .groups
            .retain(|id| self.model.groups.iter().any(|g| &g.id == id));
        let header = Self::header("Focus", "Lock some apps for a while, starting now.");
        let page = div().flex().flex_col().gap_6().child(header);
        if let Some(running) = self.model.running.clone() {
            let mode = match running.session.mode {
                Mode::Timer { .. } => 0,
                Mode::Pomodoro { .. } => 1,
                Mode::Stopwatch => 2,
            };
            let id = running.session.id.clone();
            let timer = ComplexFocusTimer::new("focus-run", mode, running.part, running.time)
                .running(true)
                .status(running.status)
                .without_button();
            let way = self.way_out(100, Target::Session(id), &running.way, cx);
            let locked = self
                .chips(&running.session.groups)
                .iter()
                .map(|g| g.name.to_string())
                .collect::<Vec<_>>()
                .join(", ");
            let done = matches!(running.way, Way::None).then(|| note("It ends by itself.", cx));
            return page
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_3()
                        .child(timer)
                        .child(note(format!("Locked: {locked}"), cx))
                        .child(way)
                        .children(done),
                )
                .into_any_element();
        }

        let mode = self.focus.mode;
        let tabs = BaseSegmented::new("focus-mode", ["Timer", "Pomodoro", "Stopwatch"])
            .chosen(mode)
            .on_pick(cx.listener(|this, index: &usize, _, cx| {
                this.focus.mode = *index;
                cx.notify();
            }));
        let pick = |id: &'static str,
                    values: &'static [u32],
                    unit: &'static str,
                    chosen: usize,
                    set: fn(&mut FocusForm, usize),
                    cx: &mut Context<Self>| {
            BaseSegmented::new(id, values.iter().map(|v| format!("{v}{unit}")))
                .chosen(chosen)
                .on_pick(cx.listener(move |this, index: &usize, _, cx| {
                    set(&mut this.focus, *index);
                    cx.notify();
                }))
        };
        let labelled = |label: &'static str, control: BaseSegmented| {
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(label)
                .child(control)
                .into_any_element()
        };
        let lengths: Vec<AnyElement> = match mode {
            0 => vec![labelled(
                "For",
                pick(
                    "timer",
                    &TIMERS,
                    " min",
                    self.focus.timer,
                    |f, i| f.timer = i,
                    cx,
                ),
            )],
            1 => vec![
                labelled(
                    "Work",
                    pick(
                        "work",
                        &WORKS,
                        " min",
                        self.focus.work,
                        |f, i| f.work = i,
                        cx,
                    ),
                ),
                labelled(
                    "Break",
                    pick(
                        "break",
                        &BREAKS,
                        " min",
                        self.focus.rest,
                        |f, i| f.rest = i,
                        cx,
                    ),
                ),
                labelled(
                    "Rounds",
                    pick(
                        "rounds",
                        &ROUNDS,
                        "",
                        self.focus.rounds,
                        |f, i| f.rounds = i,
                        cx,
                    ),
                ),
            ],
            _ => vec![
                note("Counts up until you stop it. It can always be stopped.", cx)
                    .into_any_element(),
            ],
        };

        let groups = self.group_tiles(
            "focus-groups",
            |id| self.focus.groups.contains(id),
            |this, id| {
                if !this.focus.groups.remove(&id) {
                    this.focus.groups.insert(id);
                }
            },
            cx,
        );
        let open = BaseSegmented::new("focus-open", ["Close them", "Fold them away"])
            .chosen(usize::from(self.focus.fold))
            .on_pick(cx.listener(|this, index: &usize, _, cx| {
                this.focus.fold = *index == 1;
                cx.notify();
            }));
        let open = labelled("Open apps", open);
        let stop = (mode != 2).then(|| {
            let control = BaseSegmented::new("focus-stop", ["Any time", "After a 5 min wait"])
                .chosen(usize::from(self.focus.wait_to_stop))
                .on_pick(cx.listener(|this, index: &usize, _, cx| {
                    this.focus.wait_to_stop = *index == 1;
                    cx.notify();
                }));
            labelled("Stopping", control)
        });
        let ready = !self.focus.groups.is_empty();
        let start = BaseButton::new("focus-start", "Start focus")
            .primary()
            .disabled(!ready)
            .on_click(cx.listener(|this, _, window, cx| {
                let session = this.chosen_session();
                this.run(Action::Start(session), window, cx);
            }));
        let keep = BaseButton::new("focus-keep", "Save for next time")
            .quiet()
            .disabled(!ready)
            .on_click(cx.listener(|this, _, window, cx| {
                let session = this.chosen_session();
                this.run(Action::Save(session), window, cx);
            }));
        let why = (!ready).then(|| note("Choose at least one group.", cx));
        let error = self
            .error
            .clone()
            .map(|text| div().text_color(hex(tokens(cx).c.danger)).child(text));

        let saved: Vec<_> = self
            .model
            .saved
            .iter()
            .enumerate()
            .map(|(index, session)| {
                let run = session.clone();
                let start = BaseButton::new(("saved-start", index), "Start")
                    .primary()
                    .icon(IconName::Play)
                    .wide()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.run(Action::Start(run.clone()), window, cx);
                    }));
                let id = session.id.clone();
                let forget =
                    BaseIconButton::new(("saved-forget", index), IconName::Trash, "Remove")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.run(Action::Forget(id.clone()), window, cx);
                        }));
                let (mark, kind, length, unit, color) = match session.mode {
                    Mode::Timer { minutes } => (
                        IconName::Timer,
                        "Timer",
                        minutes.to_string(),
                        "min".to_owned(),
                        Hue::Indigo,
                    ),
                    Mode::Pomodoro {
                        work,
                        short_break,
                        rounds,
                        ..
                    } => (
                        IconName::Repeat,
                        "Pomodoro",
                        format!("{work}/{short_break}"),
                        format!("× {rounds}"),
                        Hue::Rose,
                    ),
                    Mode::Stopwatch => (
                        IconName::Clock,
                        "Stopwatch",
                        "∞".to_owned(),
                        String::new(),
                        Hue::Teal,
                    ),
                };
                ComplexFocusCard::new(mark, kind, length, unit, color)
                    .groups(self.chips(&session.groups))
                    .start(start)
                    .remove(forget)
            })
            .collect();
        let saved = (!saved.is_empty())
            .then(|| ComplexSection::new("Saved").child(self.grid("saved", 3, saved)));

        page.children(saved)
            .child(
                ComplexSection::new("New session")
                    .child(tabs)
                    .children(lengths)
                    .child("Lock these groups")
                    .child(groups)
                    .children(why)
                    .child(open)
                    .children(stop),
            )
            .children(error)
            .child(div().flex().gap_2().child(start).child(keep))
            .into_any_element()
    }
}
