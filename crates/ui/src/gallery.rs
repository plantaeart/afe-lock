//! Every component in every state, with a palette and mode switcher (S-UI-002 R2, R3).

use std::collections::HashMap;

use gpui_kit::assets::IconName;
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, FocusHandle, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Window, WindowAppearance, div, px,
};

use crate::base::{
    self, BaseButton, BaseCheckbox, BaseDialog, BaseDropdown, BaseIconButton, BaseInput,
    BaseProgressRing, BaseSegmented, BaseSwitch, BaseTile, BaseTitleBar, BaseToast, BaseTooltip,
    TextState, heading, hex, icon_tile, note, tokens,
};
use crate::catalogue::{Kind, State};
use crate::complex::{
    AppFace, AppView, ComplexAppPicker, ComplexBlockScreen, ComplexBottomBar, ComplexCard,
    ComplexEmptyState, ComplexFocusCard, ComplexFocusTimer, ComplexGroupRow, ComplexIconPicker,
    ComplexIntervalEditor, ComplexLockHero, ComplexLockWarning, ComplexPageHeader,
    ComplexPaletteSwatch, ComplexProfileCard, ComplexQuickCard, ComplexRow, ComplexRuleRow,
    ComplexSection, ComplexSetupGuide, ComplexSideBar, ComplexStatCard, ComplexUnlockEditor,
    ComplexWeek, GroupChip, NavItem, PickApp,
};
use crate::design::{Hue, Look, Mode, PALETTES, Tone, is_dark, palette};
use crate::face::{Face, face};
use afe_lock_core::ICONS;

const NAV: [NavItem; 5] = [
    NavItem {
        icon: IconName::Lock,
        name: "Profiles",
    },
    NavItem {
        icon: IconName::LayoutGrid,
        name: "Groups",
    },
    NavItem {
        icon: IconName::Timer,
        name: "Focus",
    },
    NavItem {
        icon: IconName::Smartphone,
        name: "Devices",
    },
    NavItem {
        icon: IconName::Settings,
        name: "Settings",
    },
];
const STEPS: [&str; 5] = ["Name", "Groups", "Blocking", "Unlock", "Summary"];
const APPS: [&str; 4] = ["Discord", "Firefox", "Steam", "Spotify"];
const MODES: [Mode; 3] = [Mode::System, Mode::Light, Mode::Dark];

fn pick_app(name: &'static str, on: bool) -> PickApp {
    PickApp {
        name: name.into(),
        icon: None,
        open: false,
        on,
        fixed: false,
    }
}

fn faces() -> Vec<AppFace> {
    APPS.iter()
        .map(|&name| AppFace {
            name: name.into(),
            icon: None,
        })
        .collect()
}

fn chips() -> Vec<GroupChip> {
    [("Social", "message-circle"), ("Games", "gamepad-2")]
        .map(|(name, icon)| GroupChip {
            name: name.into(),
            icon: icon.into(),
        })
        .to_vec()
}

fn week() -> ComplexWeek {
    ComplexWeek::new(
        [true, true, true, true, true, false, false],
        vec![(9 * 60, 17 * 60)],
        Hue::Amber,
        "09:00 to 17:00",
    )
}

/// What the live examples hold, so that they answer to clicks.
pub struct Gallery {
    look: Look,
    /// Held from the start, or Tab has nowhere to go from.
    focus: FocusHandle,
    touch: bool,
    /// Which components to show; all of them in the app.
    kinds: Vec<Kind>,
    inputs: HashMap<State, Entity<TextState>>,
    clicks: usize,
    on: bool,
    ticked: bool,
    segment: usize,
    open: bool,
    choice: usize,
    nav: usize,
    step: usize,
    groups: [bool; 2],
    apps: [bool; 4],
    view: AppView,
    days: [bool; 7],
    methods: [bool; 4],
    emergency: bool,
    mode: usize,
    running: bool,
    asking: bool,
}

fn dark_window(window: &Window) -> bool {
    matches!(
        window.appearance(),
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
}

impl Gallery {
    pub fn new(look: Look, kinds: Vec<Kind>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        base::apply(look, false, dark_window(window), cx);
        cx.observe_window_appearance(window, |this: &mut Self, window, cx| {
            base::apply(this.look, this.touch, dark_window(window), cx);
        })
        .detach();
        let inputs = Kind::Input
            .states()
            .iter()
            .map(|&state| {
                let value = match state {
                    State::Hover | State::Focus | State::Disabled => "Work",
                    State::Error => "",
                    _ => "",
                };
                (state, base::text_state(window, cx, "Profile name", value))
            })
            .collect();
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        Gallery {
            look,
            focus,
            touch: false,
            kinds,
            inputs,
            clicks: 0,
            on: false,
            ticked: false,
            segment: 0,
            open: false,
            choice: 1,
            nav: 0,
            step: 1,
            groups: [true, false],
            apps: [true, false, true, false],
            view: AppView::List,
            days: [true, true, true, true, true, false, false],
            methods: [true, false, true, false],
            emergency: true,
            mode: 0,
            running: false,
            asking: false,
        }
    }

    fn reapply(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        base::apply(self.look, self.touch, dark_window(window), cx);
        cx.notify();
    }

    fn header(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = is_dark(self.look.mode, dark_window(window));
        let chosen = palette(self.look.palette).key;
        let swatches = PALETTES.iter().map(|p| {
            ComplexPaletteSwatch::new(p.key, p, dark)
                .chosen(p.key == chosen)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.look.palette = p.key;
                    this.reapply(window, cx);
                }))
        });
        let mode = MODES.iter().position(|&m| m == self.look.mode).unwrap_or(0);
        let modes = BaseSegmented::new("look-mode", ["System", "Light", "Dark"])
            .chosen(mode)
            .on_pick(cx.listener(|this, index: &usize, window, cx| {
                this.look.mode = MODES.get(*index).copied().unwrap_or_default();
                this.reapply(window, cx);
            }));
        let touch = BaseSwitch::new("look-touch", "Touch sizes", self.touch).on_change(
            cx.listener(|this, on: &bool, window, cx| {
                this.touch = *on;
                this.reapply(window, cx);
            }),
        );
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                ComplexPageHeader::new(
                    "Components",
                    "Every component in every state. Hover, click and Tab through the live ones.",
                )
                .action(face(Face::Roar, 48.)),
            )
            .child(div().flex().flex_wrap().gap_2().children(swatches))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_4()
                    .child(modes)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(touch)
                            .child("Touch sizes"),
                    ),
            )
    }

    /// One component in one state. `Rest` is the live one.
    fn example(&mut self, kind: Kind, state: State, cx: &mut Context<Self>) -> AnyElement {
        let id = format!("{}-{}", kind.name(), state.label());
        let id = gpui_kit::SharedString::from(id);
        let live = state == State::Rest;
        match kind {
            Kind::Button => {
                let make = |suffix: &str, label: &'static str| {
                    BaseButton::new(
                        gpui_kit::SharedString::from(format!("{id}-{suffix}")),
                        label,
                    )
                };
                let all = [
                    make("p", "Primary").primary(),
                    make("d", "Default"),
                    make("s", "Secondary").secondary(),
                    make("q", "Quiet").quiet(),
                    make("x", "Delete").danger().icon(IconName::Trash),
                ];
                let buttons = all.map(|button| {
                    if live {
                        button.on_click(cx.listener(|this, _, _, cx| {
                            this.clicks += 1;
                            cx.notify();
                        }))
                    } else {
                        button.preview(state)
                    }
                });
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .children(buttons)
                    .children(live.then(|| note(format!("{} clicks", self.clicks), cx)))
                    .into_any_element()
            }
            Kind::IconButton => {
                let button = BaseIconButton::new(id, IconName::Ellipsis, "More actions");
                match state {
                    State::Rest => button,
                    State::On => button.on(true),
                    other => button.preview(other),
                }
                .into_any_element()
            }
            Kind::Switch => {
                let switch = BaseSwitch::new(
                    id,
                    "Lock at night",
                    if live { self.on } else { state == State::On },
                );
                match state {
                    State::Rest => switch.on_change(cx.listener(|this, on: &bool, _, cx| {
                        this.on = *on;
                        cx.notify();
                    })),
                    State::On => switch,
                    other => switch.preview(other),
                }
                .into_any_element()
            }
            Kind::Checkbox => {
                let tick = BaseCheckbox::new(
                    id,
                    "Discord",
                    if live {
                        self.ticked
                    } else {
                        state == State::On
                    },
                );
                match state {
                    State::Rest => tick.on_change(cx.listener(|this, on: &bool, _, cx| {
                        this.ticked = *on;
                        cx.notify();
                    })),
                    State::On => tick,
                    State::Error => tick.error("Choose at least one app"),
                    other => tick.preview(other),
                }
                .into_any_element()
            }
            Kind::Segmented => {
                let name: &'static str = match state {
                    State::Rest => "seg-rest",
                    State::Hover => "seg-hover",
                    State::Focus => "seg-focus",
                    State::Pressed => "seg-pressed",
                    State::On => "seg-on",
                    _ => "seg-off",
                };
                let segmented = BaseSegmented::new(name, ["Timer", "Pomodoro", "Stopwatch"]);
                match state {
                    State::Rest => segmented.chosen(self.segment).on_pick(cx.listener(
                        |this, index: &usize, _, cx| {
                            this.segment = *index;
                            cx.notify();
                        },
                    )),
                    State::On => segmented.chosen(1),
                    other => segmented.chosen(0).preview(other),
                }
                .into_any_element()
            }
            Kind::Input => match self.inputs.get(&state) {
                Some(text) => {
                    let input = BaseInput::new(text, "Profile name");
                    match state {
                        State::Rest | State::Empty => input,
                        State::Error => input.preview(state).error("A profile needs a name"),
                        State::Disabled => input.preview(state).disabled(true),
                        other => input.preview(other),
                    }
                    .into_any_element()
                }
                None => div().into_any_element(),
            },
            Kind::Dropdown => {
                let name: &'static str = match state {
                    State::Rest => "drop-rest",
                    State::Hover => "drop-hover",
                    State::Focus => "drop-focus",
                    State::On => "drop-on",
                    State::Disabled => "drop-disabled",
                    State::Error => "drop-error",
                    _ => "drop-empty",
                };
                let chosen = match state {
                    State::Rest => Some(self.choice),
                    State::Empty | State::Error => None,
                    _ => Some(1),
                };
                let drop = BaseDropdown::new(
                    name,
                    "Unlock for",
                    ["5 minutes", "15 minutes", "30 minutes"],
                    chosen,
                );
                match state {
                    State::Rest => drop
                        .open(self.open)
                        .on_toggle(cx.listener(|this, open: &bool, _, cx| {
                            this.open = *open;
                            cx.notify();
                        }))
                        .on_pick(cx.listener(|this, index: &usize, _, cx| {
                            this.choice = *index;
                            cx.notify();
                        })),
                    State::On => drop.open(true).preview(state),
                    State::Error => drop.preview(state).error("Choose a duration"),
                    State::Empty => drop,
                    other => drop.preview(other),
                }
                .into_any_element()
            }
            Kind::Dialog => {
                let dialog = BaseDialog::new(
                    match state {
                        State::Rest => "dialog-rest",
                        State::Loading => "dialog-loading",
                        _ => "dialog-error",
                    },
                    "Delete this profile?",
                    "Its groups stay. This cannot be undone.",
                    "Delete",
                )
                .danger();
                match state {
                    State::Rest => div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(dialog)
                        .child(BaseButton::new("ask", "Open over the window").on_click(
                            cx.listener(|this, _, _, cx| {
                                this.asking = true;
                                cx.notify();
                            }),
                        ))
                        .into_any_element(),
                    State::Error => dialog
                        .error("This profile is locked until 17:00")
                        .into_any_element(),
                    other => dialog.preview(other).into_any_element(),
                }
            }
            Kind::Tooltip => BaseTooltip::bubble("Lock now", cx).into_any_element(),
            Kind::Toast => match state {
                State::Error => BaseToast::new(Tone::Error, "The phone could not be reached"),
                _ => BaseToast::new(Tone::Open, "Profile saved"),
            }
            .into_any_element(),
            Kind::ProgressRing => match state {
                State::On => BaseProgressRing::new(id, 0.65, "12:30").running(true),
                State::Loading => BaseProgressRing::new(id, 0., "...").waiting(),
                State::Empty => BaseProgressRing::new(id, 0., "0:00"),
                _ => BaseProgressRing::new(id, 0.35, "8:45"),
            }
            .into_any_element(),
            Kind::TitleBar => div()
                .w(px(520.))
                .child(BaseTitleBar::new("afe-lock"))
                .into_any_element(),
            Kind::SideBar => {
                if live {
                    let pick = cx.listener(|this, index: &usize, _, cx| {
                        this.nav = *index;
                        cx.notify();
                    });
                    div()
                        .flex()
                        .gap_4()
                        .child(ComplexSideBar::new("side-full", &NAV, self.nav).on_pick(pick))
                        .child(ComplexSideBar::new("side-icons", &NAV, self.nav).icons_only(true))
                        .into_any_element()
                } else {
                    let name = if state == State::Hover {
                        "side-hover"
                    } else {
                        "side-focus"
                    };
                    ComplexSideBar::new(name, &NAV, 0)
                        .preview(state)
                        .into_any_element()
                }
            }
            Kind::BottomBar => div()
                .w(px(390.))
                .child(match state {
                    State::Rest => ComplexBottomBar::new("bottom-rest", &NAV, self.nav).on_pick(
                        cx.listener(|this, index: &usize, _, cx| {
                            this.nav = *index;
                            cx.notify();
                        }),
                    ),
                    State::Hover => ComplexBottomBar::new("bottom-hover", &NAV, 0).preview(state),
                    _ => ComplexBottomBar::new("bottom-focus", &NAV, 0).preview(state),
                })
                .into_any_element(),
            Kind::PageHeader => {
                let button = BaseButton::new(id, "New profile")
                    .primary()
                    .icon(IconName::Plus);
                let button = if live { button } else { button.preview(state) };
                div()
                    .w(px(520.))
                    .child(
                        ComplexPageHeader::new(
                            "Profiles",
                            "What gets blocked, when, and how to get out.",
                        )
                        .action(button),
                    )
                    .into_any_element()
            }
            Kind::Section => {
                let section = ComplexSection::new("Running now").empty("Nothing is locked.");
                let section = if live {
                    section.child(ComplexCard::new(id).child(ComplexRow::new(
                        "section-row",
                        "Work",
                        "Locked until 17:00",
                    )))
                } else {
                    section
                };
                div().w(px(380.)).child(section).into_any_element()
            }
            Kind::Card => {
                let card = ComplexCard::new(id)
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("Sleep"))
                    .child(note("Every day 23:00 to 07:00", cx));
                let card = match state {
                    State::Rest => card.on_click(|_, _, _| {}),
                    State::On => card.chosen(true),
                    State::Error => card.error("Could not be saved"),
                    other => card.preview(other),
                };
                div().w(px(260.)).child(card).into_any_element()
            }
            Kind::Row => {
                let row = ComplexRow::new(id, "Study", "Weekdays 18:00 to 20:00")
                    .leading(face(Face::Sleeping, 36.))
                    .action(
                        BaseButton::new(
                            gpui_kit::SharedString::from(format!("row-{}", state.label())),
                            "Lock now",
                        )
                        .quiet(),
                    );
                let row = match state {
                    State::Rest => row,
                    State::On => row.chosen(true),
                    State::Disabled => row.disabled(true),
                    other => row.preview(other),
                };
                div().w(px(380.)).child(row).into_any_element()
            }
            Kind::EmptyState => {
                let empty = if state == State::Error {
                    ComplexEmptyState::new(
                        "Your profiles could not be read",
                        "Restore a backup to get them back.",
                    )
                    .error()
                    .action(BaseButton::new(id, "Restore"))
                } else {
                    ComplexEmptyState::new("No profile yet", "Choose the apps that distract you.")
                        .action(BaseButton::new(id, "New profile").primary())
                };
                div().w(px(340.)).child(empty).into_any_element()
            }
            Kind::PaletteSwatch => {
                let dark = tokens(cx).c == palette(self.look.palette).dark;
                let swatch = ComplexPaletteSwatch::new(id, palette(self.look.palette), dark);
                match state {
                    State::Rest => swatch.on_click(|_, _, _| {}),
                    State::On => swatch.chosen(true),
                    other => swatch.preview(other),
                }
                .into_any_element()
            }
            Kind::SetupGuide => {
                let (name, step): (&'static str, usize) = match state {
                    State::Rest => ("guide-rest", self.step),
                    State::Error => ("guide-error", 1),
                    _ => ("guide-summary", 4),
                };
                let guide = ComplexSetupGuide::new(name, &STEPS, step);
                match state {
                    State::Rest => {
                        let none = step == 1 && !self.groups.contains(&true);
                        let guide = guide
                            .child(note("Pick a group, or make one.", cx))
                            .child(
                                BaseSegmented::new("guide-groups", ["Social", "Games"])
                                    .chosen_many(&self.groups)
                                    .on_pick(cx.listener(|this, index: &usize, _, cx| {
                                        if let Some(group) = this.groups.get_mut(*index) {
                                            *group = !*group;
                                        }
                                        cx.notify();
                                    })),
                            )
                            .on_back(cx.listener(|this, _, _, cx| {
                                this.step = this.step.saturating_sub(1);
                                cx.notify();
                            }))
                            .on_next(cx.listener(|this, _, _, cx| {
                                this.step = (this.step + 1).min(STEPS.len() - 1);
                                cx.notify();
                            }));
                        if none {
                            guide.error("Choose at least one group")
                        } else {
                            guide
                        }
                    }
                    State::Error => guide
                        .child(note("Pick a group, or make one.", cx))
                        .error("Choose at least one group"),
                    _ => guide
                        .child(heading("Work"))
                        .child(note("Groups: Social (4 apps), Games (2 apps)", cx))
                        .child(note("Blocking: weekdays 09:00 to 17:00", cx))
                        .child(note("Unlock: wait 5 min, or barcode", cx))
                        .child(note("Lose the barcode and you can only wait.", cx)),
                }
                .into_any_element()
            }
            Kind::AppPicker => match state {
                State::Rest => ComplexAppPicker::new(
                    "apps-rest",
                    APPS.iter().zip(self.apps).map(|(&n, on)| pick_app(n, on)),
                )
                .view(self.view)
                .on_view(cx.listener(|this, view: &AppView, _, cx| {
                    this.view = *view;
                    cx.notify();
                }))
                .on_pick(cx.listener(|this, index: &usize, _, cx| {
                    if let Some(app) = this.apps.get_mut(*index) {
                        *app = !*app;
                    }
                    cx.notify();
                })),
                State::On => {
                    ComplexAppPicker::new("apps-on", APPS.iter().map(|&n| pick_app(n, true)))
                        .view(AppView::Grid)
                }
                State::Empty => ComplexAppPicker::new("apps-empty", std::iter::empty::<PickApp>()),
                _ => ComplexAppPicker::new("apps-loading", std::iter::empty::<PickApp>()).loading(),
            }
            .into_any_element(),
            Kind::IntervalEditor => match state {
                State::Rest => ComplexIntervalEditor::new("when-rest", self.days, "09:00", "17:00")
                    .on_day(cx.listener(|this, index: &usize, _, cx| {
                        if let Some(day) = this.days.get_mut(*index) {
                            *day = !*day;
                        }
                        cx.notify();
                    })),
                State::Error => {
                    ComplexIntervalEditor::new("when-error", [true; 7], "00:00", "00:00")
                        .error("An app would have no free hour in the week")
                }
                _ => {
                    ComplexIntervalEditor::new("when-locked", self.days, "09:00", "17:00").locked()
                }
            }
            .into_any_element(),
            Kind::UnlockEditor => match state {
                State::Rest => ComplexUnlockEditor::new("how-rest", self.methods, self.emergency)
                    .on_method(cx.listener(|this, index: &usize, _, cx| {
                        if let Some(method) = this.methods.get_mut(*index) {
                            *method = !*method;
                        }
                        cx.notify();
                    }))
                    .on_emergency(cx.listener(|this, _: &usize, _, cx| {
                        this.emergency = !this.emergency;
                        cx.notify();
                    })),
                State::Error => ComplexUnlockEditor::new("how-error", [false; 4], false)
                    .error("Without a method only the end unlocks"),
                _ => ComplexUnlockEditor::new("how-locked", self.methods, true).locked(),
            }
            .into_any_element(),
            Kind::FocusTimer => match state {
                State::Rest => ComplexFocusTimer::new(
                    "focus-rest",
                    self.mode,
                    if self.running { 0.6 } else { 0. },
                    "25:00",
                )
                .running(self.running)
                .on_toggle(cx.listener(|this, _, _, cx| {
                    this.running = !this.running;
                    cx.notify();
                })),
                State::On => ComplexFocusTimer::new("focus-on", 1, 0.6, "10:12").running(true),
                _ => ComplexFocusTimer::new("focus-wait", 0, 0.3, "31:05").stopping(),
            }
            .into_any_element(),
            Kind::BlockScreen => match state {
                State::Rest => {
                    ComplexBlockScreen::new("block-rest", "Discord", "Work · free at 17:00")
                        .message("\"Finish the report first.\"")
                }
                State::Loading => {
                    ComplexBlockScreen::new("block-wait", "Discord", "Work · free at 17:00")
                        .waiting("4:12")
                }
                _ => ComplexBlockScreen::new("block-error", "Discord", "Work · free at 17:00")
                    .error("This is not the registered barcode"),
            }
            .into_any_element(),
            Kind::LockWarning => {
                ComplexLockWarning::new([("Discord".into(), 42), ("Steam".into(), 102)])
                    .part(0.7)
                    .into_any_element()
            }
            Kind::Tile => {
                let tile = BaseTile::new(id, "Games", state == State::On || (live && self.ticked))
                    .child(icon_tile("gamepad-2", 40., cx))
                    .child("Games");
                match state {
                    State::Rest => tile.on_click(cx.listener(|this, _, _, cx| {
                        this.ticked = !this.ticked;
                        cx.notify();
                    })),
                    State::On => tile,
                    other => tile.preview(other),
                }
                .into_any_element()
            }
            Kind::IconPicker => div()
                .w(px(500.))
                .child(
                    ComplexIconPicker::new("gallery-icons", &ICONS, ICONS[self.choice]).on_pick(
                        cx.listener(|this, index: &usize, _, cx| {
                            this.choice = *index;
                            cx.notify();
                        }),
                    ),
                )
                .into_any_element(),
            Kind::Week => div().w(px(300.)).child(week()).into_any_element(),
            Kind::LockHero => div()
                .w(px(640.))
                .child(
                    ComplexLockHero::new("Work", "Free at 17:00 · 2 h 41 min left")
                        .part(0.66)
                        .devices(true, false)
                        .apps(faces())
                        .way(
                            div()
                                .flex()
                                .child(BaseButton::new(id, "Unlock...").secondary()),
                        ),
                )
                .into_any_element(),
            Kind::StatCard => div()
                .w(px(240.))
                .child(
                    ComplexStatCard::new("Games", "42 of 60 min left", Hue::Purple, 0.7)
                        .label("42m"),
                )
                .into_any_element(),
            Kind::QuickCard => div()
                .w(px(240.))
                .child(
                    ComplexQuickCard::new("Work", "briefcase")
                        .apps(faces())
                        .control(BaseButton::new(id, "Lock now").primary().wide()),
                )
                .into_any_element(),
            Kind::GroupRow => div()
                .w(px(520.))
                .child(
                    ComplexGroupRow::new("Games", "gamepad-2", "In Work and Sleep")
                        .apps(faces())
                        .action(BaseIconButton::new(id, IconName::Pencil, "Edit")),
                )
                .into_any_element(),
            Kind::ProfileCard => div()
                .w(px(360.))
                .child(
                    ComplexProfileCard::new("Work", "briefcase", "until 17:00", true)
                        .devices(true, true)
                        .week(week())
                        .groups(chips())
                        .apps(faces())
                        .action(BaseIconButton::new(id, IconName::Pencil, "Edit")),
                )
                .into_any_element(),
            Kind::RuleRow => div()
                .w(px(520.))
                .child(
                    ComplexRuleRow::new("Games", "gamepad-2")
                        .apps(faces())
                        .control(
                            "An open app",
                            BaseSegmented::new("gallery-rule", ["Close", "Fold"]).chosen(0),
                        ),
                )
                .into_any_element(),
            Kind::FocusCard => div()
                .w(px(240.))
                .child(
                    ComplexFocusCard::new(IconName::Repeat, "Pomodoro", "25/5", "× 4", Hue::Red)
                        .groups(chips())
                        .start(BaseButton::new(id, "Start").primary().wide()),
                )
                .into_any_element(),
        }
    }

    fn component(&mut self, kind: Kind, cx: &mut Context<Self>) -> impl IntoElement {
        let cells: Vec<_> = kind
            .states()
            .iter()
            .map(|&state| {
                let caption = match (kind, state) {
                    (Kind::SetupGuide, State::On) => "summary",
                    (Kind::ProgressRing, State::On) | (Kind::FocusTimer, State::On) => "running",
                    (Kind::TitleBar, _) => "its buttons act on this window",
                    (_, State::Rest) => "rest (live)",
                    _ => state.label(),
                };
                let example = self.example(kind, state, cx);
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .items_start()
                    .gap_2()
                    .child(note(caption, cx).text_xs())
                    .child(example)
            })
            .collect();
        let layer = if kind.is_base() { "Base" } else { "Complex" };
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(heading(format!("{layer}{}", kind.name())))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap_6()
                    .children(cells),
            )
    }
}

/// Every expression of the guard.
fn mascot(cx: &App) -> impl IntoElement {
    let faces = Face::ALL.iter().map(|&shown| {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_2()
            .child(face(shown, 96.))
            .child(note(shown.name().to_lowercase(), cx))
    });
    div()
        .flex()
        .flex_col()
        .gap_3()
        .child(heading("Mascot"))
        .child(div().flex().flex_wrap().gap_5().children(faces))
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = tokens(cx).c;
        let header = self.header(window, cx).into_any_element();
        let components: Vec<_> = self
            .kinds
            .clone()
            .into_iter()
            .map(|kind| self.component(kind, cx).into_any_element())
            .collect();
        let question = self.asking.then(|| {
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .occlude()
                .bg(gpui_kit::black().opacity(0.45))
                .child(
                    BaseDialog::new(
                        "dialog-live",
                        "Delete this profile?",
                        "Its groups stay.",
                        "Delete",
                    )
                    .danger()
                    .on_cancel(cx.listener(|this, _, _, cx| {
                        this.asking = false;
                        cx.notify();
                    }))
                    .on_confirm(cx.listener(|this, _, _, cx| {
                        this.asking = false;
                        cx.notify();
                    })),
                )
        });
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(hex(c.background))
            .text_color(hex(c.text))
            .text_size(px(15.))
            .child(BaseTitleBar::new("afe-lock gallery"))
            .child(
                div()
                    .id("gallery")
                    .track_focus(&self.focus)
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_8()
                    .p_6()
                    .child(header)
                    .children(components)
                    .children(
                        (self.kinds.is_empty() || self.kinds.len() == Kind::ALL.len())
                            .then(|| mascot(cx)),
                    ),
            )
            .children(question)
    }
}

/// The gallery in a window's root.
pub fn open(look: Look, kinds: Vec<Kind>, window: &mut Window, cx: &mut App) -> Entity<base::Root> {
    let view = cx.new(|cx| Gallery::new(look, kinds, window, cx));
    base::root(view, window, cx)
}
