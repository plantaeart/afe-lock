//! What the phone needs before locks hold, and how to allow it on each brand (S-AND-005).

use gpui_kit::{
    App, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
};

use super::{Action, Backend, Brand, Permission, Screens};
use crate::base::{BaseButton, BaseProgressRing, hex, hue, note, tokens};
use crate::complex::{ComplexNeed, NeedState};
use crate::design::Hue;

/// The way to allow it on this brand and Android version, and whether it is the general one.
pub fn steps(brand: Brand, permission: Permission, android: u32) -> (Vec<&'static str>, bool) {
    let mut steps = match (brand, permission) {
        (Brand::OnePlus, Permission::Accessibility) => vec![
            "Open Accessibility & convenience, then Accessibility",
            "Tap Downloaded apps, then afe-lock",
            "Turn it on",
        ],
        (Brand::Samsung, Permission::Accessibility) => vec![
            "Open Accessibility, then Installed apps",
            "Tap afe-lock and turn it on",
        ],
        (Brand::Other, Permission::Accessibility) => vec![
            "Open Accessibility",
            "Tap afe-lock, under the installed or downloaded apps",
            "Turn it on",
        ],
        (Brand::OnePlus, Permission::Battery) => vec![
            "Open Apps, then App management",
            "Tap afe-lock, then Battery usage",
            "Turn on Allow background activity",
        ],
        (Brand::Samsung, Permission::Battery) => vec![
            "Open Apps, then afe-lock",
            "Tap Battery",
            "Choose Unrestricted",
        ],
        (Brand::Other, Permission::Battery) => vec!["Tap Open settings", "Choose Allow"],
        (Brand::OnePlus, Permission::Startup) => vec![
            "Open Apps, then App management",
            "Tap afe-lock, then Battery usage",
            "Turn on Allow auto launch",
        ],
        (Brand::Samsung, Permission::Startup) => vec![
            "Open Battery, then Background usage limits",
            "Tap Never sleeping apps",
            "Add afe-lock",
        ],
        // No other brand is asked for it.
        (Brand::Other, Permission::Startup) => Vec::new(),
    };
    // Since Android 13, an app installed by hand is first refused this.
    if permission == Permission::Accessibility && android >= 33 {
        steps.push("Greyed out? In afe-lock's App info, tap ⋮, then Allow restricted settings");
    }
    (steps, brand == Brand::Other)
}

/// Its name and why it is asked.
fn words(brand: Brand, permission: Permission) -> (&'static str, &'static str) {
    match permission {
        Permission::Accessibility => (
            "See the app in front",
            "The accessibility permission tells afe-lock which app is open, so it can leave a \
             locked one.",
        ),
        Permission::Battery => ("No battery limit", "So your phone does not stop afe-lock."),
        Permission::Startup => (
            if brand == Brand::Samsung {
                "Never sleeping"
            } else {
                "Auto launch"
            },
            "So it comes back when your phone has closed it.",
        ),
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

    /// Whether the list covers the sections: asked for, or at first use with something left.
    pub(super) fn checklist_shown(&self) -> bool {
        let left = !self.model.missing.is_empty() || !self.model.unsure.is_empty();
        self.model.phone && (self.checklist || (!self.later && left))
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
                let done = (state == NeedState::ToCheck).then(|| {
                    BaseButton::new("i-did-it", "I have done it")
                        .secondary()
                        .wide()
                        .on_click(self.on(Action::Checked(permission), cx))
                });
                let mut row = row.child(note(why, cx)).child(settings);
                if let Some(done) = done {
                    row = row.child(done);
                }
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
                .child(crate::base::heading("Get afe-lock ready"))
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
