//! The pieces that set up a profile (S-UI-001).

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::{
    AnyElement, App, ClickEvent, IntoElement, ParentElement, RenderOnce, SharedString, Styled as _,
    Window, div, px,
};

use crate::base::{
    BaseButton, BaseCheckbox, BaseDropdown, BaseProgressRing, BaseSegmented, BaseSwitch, heading,
    hex, icon, note, tokens,
};
use crate::design::Tone;

type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type Pick = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

fn surface(cx: &App) -> gpui_kit::Div {
    let c = tokens(cx).c;
    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .w(px(420.))
        .rounded(px(16.))
        .border_1()
        .border_color(hex(c.border).opacity(0.45))
        .bg(hex(c.surface))
}

fn problem(tone: Tone, text: SharedString, cx: &App) -> gpui_kit::Div {
    let color = hex(tone.color(tokens(cx).c));
    div()
        .flex()
        .items_center()
        .gap_2()
        .text_sm()
        .text_color(color)
        .child(icon(tone.icon(), 16.))
        .child(text)
}

/// One step at a time, with where one is, then everything on one page.
#[derive(IntoElement)]
pub struct ComplexSetupGuide {
    id: &'static str,
    steps: Vec<&'static str>,
    step: usize,
    children: Vec<AnyElement>,
    error: Option<SharedString>,
    on_back: Option<Click>,
    on_next: Option<Click>,
}

impl ComplexSetupGuide {
    pub fn new(id: &'static str, steps: &[&'static str], step: usize) -> Self {
        ComplexSetupGuide {
            id,
            steps: steps.to_vec(),
            step,
            children: Vec::new(),
            error: None,
            on_back: None,
            on_next: None,
        }
    }

    /// Why the next step cannot be reached yet.
    pub fn error(mut self, message: impl Into<SharedString>) -> Self {
        self.error = Some(message.into());
        self
    }

    pub fn on_back(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_back = Some(Box::new(handler));
        self
    }

    pub fn on_next(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_next = Some(Box::new(handler));
        self
    }
}

impl ParentElement for ComplexSetupGuide {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ComplexSetupGuide {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = tokens(cx).c;
        let last = self.step + 1 >= self.steps.len();
        let bars = (0..self.steps.len()).map(|i| {
            div()
                .h(px(6.))
                .flex_1()
                .rounded_full()
                .bg(hex(if i <= self.step { c.accent } else { c.raised }))
        });
        let where_ = format!(
            "Step {} of {} · {}",
            self.step + 1,
            self.steps.len(),
            self.steps.get(self.step).copied().unwrap_or_default()
        );
        let back = BaseButton::new((self.id, 0_usize), "Back")
            .quiet()
            .disabled(self.step == 0);
        let back = match self.on_back {
            Some(handler) => back.on_click(handler),
            None => back,
        };
        let next = BaseButton::new((self.id, 1_usize), if last { "Create" } else { "Next" })
            .primary()
            // No way on while something stands in it.
            .disabled(self.error.is_some());
        let next = match self.on_next {
            Some(handler) => next.on_click(handler),
            None => next,
        };
        surface(cx)
            .child(div().flex().gap_1().children(bars))
            .child(note(where_, cx))
            .children(self.children)
            .children(self.error.map(|text| problem(Tone::Error, text, cx)))
            .child(div().flex().justify_between().child(back).child(next))
    }
}

/// The apps of this device, to put in a group.
#[derive(IntoElement)]
pub struct ComplexAppPicker {
    id: &'static str,
    apps: Vec<(SharedString, bool)>,
    loading: bool,
    on_pick: Option<Pick>,
}

impl ComplexAppPicker {
    pub fn new<T: Into<SharedString>>(
        id: &'static str,
        apps: impl IntoIterator<Item = (T, bool)>,
    ) -> Self {
        ComplexAppPicker {
            id,
            apps: apps.into_iter().map(|(n, on)| (n.into(), on)).collect(),
            loading: false,
            on_pick: None,
        }
    }

    pub fn loading(mut self) -> Self {
        self.loading = true;
        self
    }

    pub fn on_pick(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_pick = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for ComplexAppPicker {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let chosen = self.apps.iter().filter(|(_, on)| *on).count();
        let body: AnyElement = if self.loading {
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(BaseProgressRing::new(0., "").waiting())
                .child(note("Looking for your apps...", cx))
                .into_any_element()
        } else if self.apps.is_empty() {
            note("No app found on this device.", cx).into_any_element()
        } else {
            let on_pick = self.on_pick;
            let id = self.id;
            let rows = self
                .apps
                .into_iter()
                .enumerate()
                .map(move |(index, (name, on))| {
                    let tick = BaseCheckbox::new((id, index), name, on);
                    match &on_pick {
                        Some(pick) => {
                            let pick = pick.clone();
                            tick.on_change(move |_, window, cx| pick(&index, window, cx))
                        }
                        None => tick,
                    }
                });
            div().flex().flex_col().children(rows).into_any_element()
        };
        surface(cx)
            .child(heading("Apps"))
            .child(note(format!("{chosen} chosen"), cx))
            .child(body)
    }
}

/// Days of the week and a time range.
#[derive(IntoElement)]
pub struct ComplexIntervalEditor {
    id: &'static str,
    days: [bool; 7],
    from: SharedString,
    to: SharedString,
    error: Option<SharedString>,
    locked: bool,
    on_day: Option<Pick>,
}

impl ComplexIntervalEditor {
    pub fn new(
        id: &'static str,
        days: [bool; 7],
        from: impl Into<SharedString>,
        to: impl Into<SharedString>,
    ) -> Self {
        ComplexIntervalEditor {
            id,
            days,
            from: from.into(),
            to: to.into(),
            error: None,
            locked: false,
            on_day: None,
        }
    }

    pub fn error(mut self, message: impl Into<SharedString>) -> Self {
        self.error = Some(message.into());
        self
    }

    /// While the profile is locked nothing can be made looser.
    pub fn locked(mut self) -> Self {
        self.locked = true;
        self
    }

    pub fn on_day(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_day = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for ComplexIntervalEditor {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let days = BaseSegmented::new(self.id, ["M", "T", "W", "T", "F", "S", "S"])
            .chosen_many(&self.days)
            .disabled(self.locked);
        let days = match self.on_day {
            Some(pick) => days.on_pick(move |i, window, cx| pick(i, window, cx)),
            None => days,
        };
        let time = |part: usize, text: SharedString| {
            BaseButton::new((self.id, part + 10), text)
                .icon(IconName::Clock)
                .disabled(self.locked)
        };
        let range = div()
            .flex()
            .items_center()
            .gap_2()
            .child("From")
            .child(time(0, self.from.clone()))
            .child("to")
            .child(time(1, self.to.clone()));
        surface(cx)
            .child(heading("When"))
            .child(days)
            .child(range)
            .children(self.error.map(|text| problem(Tone::Error, text, cx)))
            .children(
                self.locked
                    .then(|| problem(Tone::Locked, "Locked: only stricter changes.".into(), cx)),
            )
    }
}

/// How this profile can be opened.
#[derive(IntoElement)]
pub struct ComplexUnlockEditor {
    id: &'static str,
    methods: [bool; 4],
    emergency: bool,
    error: Option<SharedString>,
    locked: bool,
    on_method: Option<Pick>,
    on_emergency: Option<Pick>,
}

impl ComplexUnlockEditor {
    /// `methods`: wait, printed code, barcode, NFC tag.
    pub fn new(id: &'static str, methods: [bool; 4], emergency: bool) -> Self {
        ComplexUnlockEditor {
            id,
            methods,
            emergency,
            error: None,
            locked: false,
            on_method: None,
            on_emergency: None,
        }
    }

    pub fn error(mut self, message: impl Into<SharedString>) -> Self {
        self.error = Some(message.into());
        self
    }

    pub fn locked(mut self) -> Self {
        self.locked = true;
        self
    }

    pub fn on_method(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_method = Some(Rc::new(handler));
        self
    }

    pub fn on_emergency(
        mut self,
        handler: impl Fn(&usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_emergency = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for ComplexUnlockEditor {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let names = ["Wait, then confirm", "Printed code", "Barcode", "NFC tag"];
        let methods = names.into_iter().enumerate().map(|(index, name)| {
            let tick = BaseCheckbox::new((self.id, index), name, self.methods[index])
                .disabled(self.locked);
            match &self.on_method {
                Some(pick) => {
                    let pick = pick.clone();
                    tick.on_change(move |_, window, cx| pick(&index, window, cx))
                }
                None => tick,
            }
        });
        let emergency = BaseSwitch::new((self.id, 10_usize), "Emergency unlock", self.emergency)
            .disabled(self.locked);
        let emergency = match self.on_emergency {
            Some(pick) => emergency.on_change(move |_, window, cx| pick(&0, window, cx)),
            None => emergency,
        };
        let physical = self.methods[1..].iter().any(|&on| on);
        surface(cx)
            .child(heading("How to unlock"))
            .child(div().flex().flex_col().children(methods))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child("Wait time")
                    .child(
                        BaseDropdown::new("wait-time", "Wait time", ["5 min", "15 min"], Some(0))
                            .disabled(self.locked),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child("Emergency unlock after 1 hour, once a week")
                    .child(emergency),
            )
            .children(physical.then(|| {
                problem(
                    Tone::Warning,
                    "Lose the object and you can only wait.".into(),
                    cx,
                )
            }))
            .children(self.error.map(|text| problem(Tone::Error, text, cx)))
            .children(
                self.locked
                    .then(|| problem(Tone::Locked, "Locked: settings are frozen.".into(), cx)),
            )
    }
}
