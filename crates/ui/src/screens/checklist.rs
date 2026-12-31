//! What the phone needs before locks hold, and how to allow it on each brand (S-AND-005).

use gpui_kit::{
    App, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
};

use afe_lock_core::tr;

use super::{Action, Backend, Brand, Permission, Screens};
use crate::base::{BaseButton, BaseProgressRing, hex, hue, note, tokens};
use crate::complex::{ComplexNeed, HowTo, NeedState};
use crate::design::Hue;

/// The way to allow it on this brand and Android version, and whether it is the general one.
pub fn steps(brand: Brand, permission: Permission, android: u32) -> (Vec<&'static str>, bool) {
    let mut steps = match (brand, permission) {
        (Brand::OnePlus, Permission::Accessibility) => vec![
            tr!("checklist.accessibility_and_convenience"),
            tr!("checklist.downloaded_apps"),
            tr!("checklist.turn_it_on"),
        ],
        (Brand::Samsung, Permission::Accessibility) => vec![
            tr!("checklist.installed_apps"),
            tr!("checklist.tap_and_turn_on"),
        ],
        (Brand::Other, Permission::Accessibility) => vec![
            tr!("checklist.open_accessibility"),
            tr!("checklist.tap_under_apps"),
            tr!("checklist.turn_it_on"),
        ],
        (Brand::OnePlus, Permission::Battery) => vec![
            tr!("checklist.app_management"),
            tr!("checklist.battery_usage"),
            tr!("checklist.allow_background"),
        ],
        (Brand::Samsung, Permission::Battery) => vec![
            tr!("checklist.apps_then_lock"),
            tr!("checklist.tap_battery"),
            tr!("checklist.unrestricted"),
        ],
        (Brand::Other, Permission::Battery) => vec![
            tr!("checklist.tap_open_settings"),
            tr!("checklist.choose_allow"),
        ],
        (Brand::OnePlus, Permission::Startup) => vec![
            tr!("checklist.app_management"),
            tr!("checklist.battery_usage"),
            tr!("checklist.allow_auto_launch"),
            tr!("checklist.restart"),
        ],
        (Brand::Samsung, Permission::Startup) => vec![
            tr!("checklist.background_limits"),
            tr!("checklist.never_sleeping"),
            tr!("checklist.add_lock"),
            tr!("checklist.restart"),
        ],
        // No other brand is asked for it.
        (Brand::Other, Permission::Startup) => Vec::new(),
    };
    // Since Android 13, an app installed by hand is first refused this.
    if permission == Permission::Accessibility && android >= 33 {
        steps.push(tr!("checklist.greyed_out"));
    }
    (steps, brand == Brand::Other)
}

/// How to turn the local network on and off on this brand: general words where not tried.
pub fn network_steps(brand: Brand) -> [HowTo; 2] {
    let (asked_nothing, off, off_note) = match brand {
        Brand::OnePlus | Brand::Samsung => (
            tr!("checklist.asked_nothing"),
            vec![
                (tr!("checklist.tap"), tr!("checklist.turn_off")),
                (tr!("checklist.tap"), tr!("checklist.permissions")),
                (tr!("checklist.tap"), tr!("checklist.nearby")),
                (tr!("checklist.choose"), tr!("checklist.dont_allow")),
            ],
            None,
        ),
        Brand::Other => (
            tr!("checklist.asked_nothing_general"),
            vec![
                (tr!("checklist.tap"), tr!("checklist.turn_off")),
                (tr!("checklist.open"), tr!("checklist.permissions")),
                (tr!("checklist.refuse"), tr!("checklist.nearby")),
            ],
            Some(tr!("checklist.names_differ")),
        ),
    };
    [
        HowTo {
            title: tr!("checklist.turn_on"),
            steps: vec![
                (tr!("checklist.tap"), tr!("checklist.turn_on")),
                (tr!("checklist.tap"), tr!("checklist.allow")),
            ],
            note: Some(asked_nothing),
        },
        HowTo {
            title: tr!("checklist.turn_off"),
            steps: off,
            note: off_note,
        },
    ]
}

/// Its name and why it is asked.
fn words(brand: Brand, permission: Permission) -> (&'static str, &'static str) {
    match permission {
        Permission::Accessibility => (tr!("checklist.see_app"), tr!("checklist.see_app_why")),
        Permission::Battery => (tr!("checklist.battery"), tr!("checklist.battery_why")),
        Permission::Startup => (
            tr!("checklist.startup"),
            if brand == Brand::Samsung {
                tr!("checklist.startup_why_samsung")
            } else {
                tr!("checklist.startup_why")
            },
        ),
    }
}

/// What the restart says of an item no app can read, and its name for the tests.
fn restart_note(state: NeedState) -> Option<(&'static str, &'static str)> {
    match state {
        NeedState::ToCheck => Some(("restart-to-check", tr!("checklist.restart_once"))),
        NeedState::Off => Some(("restarted-without", tr!("checklist.restarted_without"))),
        NeedState::On => None,
    }
}

impl<B: Backend> Screens<B> {
    /// Everything this phone is asked for.
    fn needs(&self) -> Vec<Permission> {
        let mut needs = vec![Permission::Accessibility, Permission::Battery];
        if self.model.brand != Brand::Other {
            needs.push(Permission::Startup);
        }
        needs
    }

    fn need_state(&self, permission: Permission) -> NeedState {
        if self.model.missing.contains(&permission) {
            NeedState::Off
        } else if self.model.unsure.contains(&permission) {
            NeedState::ToCheck
        } else {
            NeedState::On
        }
    }

    /// The state of each, in the order of the list.
    pub(super) fn need_states(&self) -> Vec<NeedState> {
        let needs = self.needs().into_iter();
        needs.map(|p| self.need_state(p)).collect()
    }

    /// Whether the list covers the sections: asked for, or at first use with something off.
    pub(super) fn checklist_shown(&self) -> bool {
        self.model.phone && (self.checklist || (!self.later && !self.model.missing.is_empty()))
    }

    pub(super) fn close_checklist(&mut self, cx: &mut Context<Self>) {
        (self.checklist, self.later, self.need) = (false, true, None);
        cx.notify();
    }

    /// The rows of the list: the first that is not on is open, or the one tapped.
    fn need_rows(&self, cx: &mut Context<Self>) -> Vec<ComplexNeed> {
        let brand = self.model.brand;
        let needs = self.needs();
        let first = needs
            .iter()
            .copied()
            .find(|&p| self.need_state(p) != NeedState::On);
        let open = self.need.map_or(first, |(permission, _)| Some(permission));
        let told = self.need.is_some_and(|(_, told)| told);
        needs
            .into_iter()
            .enumerate()
            .map(|(index, permission)| {
                let (name, why) = words(brand, permission);
                let state = self.need_state(permission);
                let tap = cx.listener(move |this, _: &gpui_kit::ClickEvent, _, cx| {
                    this.need = Some((permission, true));
                    cx.notify();
                });
                let row = ComplexNeed::new(index, name, state, tap);
                if open != Some(permission) {
                    return row;
                }
                let settings = BaseButton::new("open-settings", tr!("checklist.open_settings"))
                    .primary()
                    .wide()
                    .on_click(self.on(Action::Allow(permission), cx));
                let mut row = row.child(note(why, cx));
                if permission == Permission::Startup
                    && let Some((name, words)) = restart_note(state)
                {
                    let words = div().debug_selector(|| name.into()).child(note(words, cx));
                    row = row.child(words);
                }
                let row = row.child(settings);
                if told {
                    row.child(self.need_steps(permission, cx))
                } else {
                    let phone = match brand {
                        Brand::OnePlus => "OnePlus",
                        Brand::Samsung => "Samsung",
                        Brand::Other => tr!("checklist.your_phone"),
                    };
                    let show =
                        BaseButton::new("show-steps", tr!("checklist.show_steps", phone = phone))
                            .quiet()
                            .wide()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.need = Some((permission, true));
                                cx.notify();
                            }));
                    row.child(show)
                }
            })
            .collect()
    }

    fn need_steps(&self, permission: Permission, cx: &App) -> impl IntoElement {
        let (steps, general) = steps(self.model.brand, permission, self.model.android);
        let lines = steps.into_iter().enumerate().map(|(index, step)| {
            div()
                .flex()
                .gap_2()
                .child(format!("{}.", index + 1))
                .child(div().flex_1().min_w_0().child(step))
        });
        div()
            .debug_selector(|| "steps".into())
            .flex()
            .flex_col()
            .gap_2()
            .children(lines)
            .children(general.then(|| {
                div()
                    .debug_selector(|| "general-steps".into())
                    .child(note(tr!("checklist.general_steps"), cx))
            }))
    }

    /// The whole screen.
    pub(super) fn checklist(&mut self, cx: &mut Context<Self>) -> gpui_kit::Div {
        let needs = self.needs();
        let on = needs
            .iter()
            .filter(|&&p| self.need_state(p) == NeedState::On)
            .count();
        let count = format!("{on}/{}", needs.len());
        let state = if self.model.missing.contains(&Permission::Accessibility) {
            tr!("checklist.not_holding")
        } else if on < needs.len() {
            tr!("checklist.may_stop")
        } else {
            tr!("checklist.all_set")
        };
        // A few needs: their ratio is exact as f32.
        let part = on as f32 / needs.len() as f32;
        let ring = BaseProgressRing::new("needs", part, count)
            .color(hue(Hue::Green, cx))
            .sized(72.);
        let head = div().flex().items_center().gap_3().child(ring).child(
            div()
                .flex()
                .flex_col()
                .child(crate::base::heading(tr!("checklist.get_ready")))
                .child(note(state, cx)),
        );
        let rows = self.need_rows(cx);
        let leave = if on < needs.len() {
            BaseButton::new("later", tr!("checklist.later")).quiet()
        } else {
            BaseButton::new("later", tr!("shell.done")).primary()
        };
        let leave = leave
            .wide()
            .on_click(cx.listener(|this, _, _, cx| this.close_checklist(cx)));
        let c = tokens(cx).c;
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(hex(c.background))
            .text_color(hex(c.text))
            .text_size(px(15.))
            .child(
                div()
                    .id("needs-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .p_4()
                    .child(head)
                    .children(rows),
            )
            .child(div().p_4().child(leave))
    }
}
