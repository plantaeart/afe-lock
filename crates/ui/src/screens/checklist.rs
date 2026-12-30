//! What the phone needs before locks hold, and how to allow it on each brand (S-AND-005).

use gpui_kit::{
    App, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
};

use super::{Action, Backend, Brand, Permission, Screens};
use crate::base::{BaseButton, BaseProgressRing, hex, hue, note, tokens};
use crate::complex::{ComplexNeed, HowTo, NeedState};
use crate::design::Hue;

/// The way to allow it on this brand and Android version, and whether it is the general one.
pub fn steps(brand: Brand, permission: Permission, android: u32) -> (Vec<&'static str>, bool) {
    let mut steps = match (brand, permission) {
        (Brand::OnePlus, Permission::Accessibility) => vec![
            "Open Accessibility & convenience, then Accessibility",
            "Tap Downloaded apps, then AFE lock",
            "Turn it on",
        ],
        (Brand::Samsung, Permission::Accessibility) => vec![
            "Open Accessibility, then Installed apps",
            "Tap AFE lock and turn it on",
        ],
        (Brand::Other, Permission::Accessibility) => vec![
            "Open Accessibility",
            "Tap AFE lock, under the installed or downloaded apps",
            "Turn it on",
        ],
        (Brand::OnePlus, Permission::Battery) => vec![
            "Open Apps, then App management",
            "Tap AFE lock, then Battery usage",
            "Turn on Allow background activity",
        ],
        (Brand::Samsung, Permission::Battery) => vec![
            "Open Apps, then AFE lock",
            "Tap Battery",
            "Choose Unrestricted",
        ],
        (Brand::Other, Permission::Battery) => vec!["Tap Open settings", "Choose Allow"],
        (Brand::OnePlus, Permission::Startup) => vec![
            "Open Apps, then App management",
            "Tap AFE lock, then Battery usage",
            "Turn on Allow auto launch",
            "Restart your phone",
        ],
        (Brand::Samsung, Permission::Startup) => vec![
            "Open Battery, then Background usage limits",
            "Tap Never sleeping apps",
            "Add AFE lock",
            "Restart your phone",
        ],
        // No other brand is asked for it.
        (Brand::Other, Permission::Startup) => Vec::new(),
    };
    // Since Android 13, an app installed by hand is first refused this.
    if permission == Permission::Accessibility && android >= 33 {
        steps.push("Greyed out? In AFE lock's App info, tap ⋮, then Allow restricted settings");
    }
    (steps, brand == Brand::Other)
}

/// How to turn the local network on and off on this brand: general words where not tried.
pub fn network_steps(brand: Brand) -> [HowTo; 2] {
    let (asked_nothing, off, off_note): (_, &[_], _) = match brand {
        Brand::OnePlus | Brand::Samsung => (
            "Android asks nothing? Tap Permissions, then Nearby devices, then Allow.",
            &[
                ("Tap", "Turn off"),
                ("Tap", "Permissions"),
                ("Tap", "Nearby devices"),
                ("Choose", "Don't allow"),
            ],
            None,
        ),
        Brand::Other => (
            "Android asks nothing? In Settings, open Apps, AFE lock, Permissions, then allow \
             Nearby devices.",
            &[
                ("Tap", "Turn off"),
                ("Open", "Permissions"),
                ("Refuse", "Nearby devices"),
            ],
            Some("Names may differ on your phone."),
        ),
    };
    [
        HowTo {
            title: "Turn on",
            steps: &[("Tap", "Turn on"), ("Tap", "Allow")],
            note: Some(asked_nothing),
        },
        HowTo {
            title: "Turn off",
            steps: off,
            note: off_note,
        },
    ]
}

/// Its name and why it is asked.
fn words(brand: Brand, permission: Permission) -> (&'static str, &'static str) {
    match permission {
        Permission::Accessibility => (
            "See the app in front",
            "The accessibility permission tells AFE lock which app is open, so it can leave a \
             locked one.",
        ),
        Permission::Battery => ("No battery limit", "So your phone does not stop AFE lock."),
        Permission::Startup => (
            "Starts by itself",
            if brand == Brand::Samsung {
                "So locks come back after a restart. Keep AFE lock among Never sleeping apps."
            } else {
                "So locks come back after a restart. Keep Allow auto launch on."
            },
        ),
    }
}

/// What the restart says of an item no app can read, and its name for the tests.
fn restart_note(state: NeedState) -> Option<(&'static str, &'static str)> {
    match state {
        NeedState::ToCheck => Some((
            "restart-to-check",
            "Restart your phone once: AFE lock then sees whether it comes back by itself.",
        )),
        NeedState::Off => Some((
            "restarted-without",
            "Your phone did not let AFE lock start. Turn the setting on, then restart again.",
        )),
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
                let settings = BaseButton::new("open-settings", "Open settings")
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
                        Brand::Other => "your phone",
                    };
                    let show = BaseButton::new("show-steps", format!("Show the steps for {phone}"))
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
                div().debug_selector(|| "general-steps".into()).child(note(
                    "These are general steps: the menus of your phone may differ.",
                    cx,
                ))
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
            "Locks do not hold yet"
        } else if on < needs.len() {
            "Your phone may still stop locks"
        } else {
            "All set"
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
                .child(crate::base::heading("Get AFE lock ready"))
                .child(note(state, cx)),
        );
        let rows = self.need_rows(cx);
        let leave = if on < needs.len() {
            BaseButton::new("later", "Later").quiet()
        } else {
            BaseButton::new("later", "Done").primary()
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
