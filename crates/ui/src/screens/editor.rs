//! What the editors of groups, profiles and Focus share: their steps, their box, their
//! review and what leaving them costs (S-UI-001, S-UI-004, S-UI-005).

use afe_lock_core::tr;
use gpui_kit::assets::IconName;
use gpui_kit::{
    AnyElement, App, Context, FontWeight, IntoElement, ParentElement as _, SharedString,
    Styled as _, Window, div,
};

use super::{Action, Backend, Page, Question, Screens, Section, Then, focus, groups, profiles};
use crate::base::{BaseButton, icon_tile};
use crate::complex::{
    ComplexActions, ComplexCard, ComplexPageHeader, ComplexSection, ComplexSteps,
};

/// Where one is in an editor. A new item is guided; an existing one opens anywhere.
#[derive(Clone, Copy)]
pub(super) struct Stepper {
    /// Not saved yet.
    pub(super) new: bool,
    pub(super) step: usize,
    /// The furthest step that can be picked.
    reached: usize,
}

impl Stepper {
    pub(super) fn new(new: bool, step: usize, steps: usize) -> Stepper {
        Stepper {
            new,
            step,
            reached: if new { step } else { steps - 1 },
        }
    }

    fn go(&mut self, step: usize) {
        self.step = step;
        self.reached = self.reached.max(step);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Editor {
    Group,
    Profile,
    Focus,
}

impl Editor {
    fn steps(self) -> &'static [&'static str] {
        match self {
            Editor::Group => &groups::STEPS,
            Editor::Profile => &profiles::STEPS,
            Editor::Focus => &focus::STEPS,
        }
    }
}

impl<B: Backend> Screens<B> {
    /// The editor on screen.
    pub(super) fn editor(&self) -> Option<Editor> {
        match self.section {
            Section::Groups => self.group.as_ref().map(|_| Editor::Group),
            Section::Profiles => self.profile.as_ref().map(|_| Editor::Profile),
            Section::Focus => self.focus.as_ref().map(|_| Editor::Focus),
            Section::Home | Section::Settings => None,
        }
    }

    pub(super) fn stepper(&self) -> Option<Stepper> {
        match self.editor()? {
            Editor::Group => self.group.as_ref().map(|f| f.at),
            Editor::Profile => self.profile.as_ref().map(|f| f.at),
            Editor::Focus => self.focus.as_ref().map(|f| f.at),
        }
    }

    fn stepper_mut(&mut self) -> Option<&mut Stepper> {
        match self.editor()? {
            Editor::Group => self.group.as_mut().map(|f| &mut f.at),
            Editor::Profile => self.profile.as_mut().map(|f| &mut f.at),
            Editor::Focus => self.focus.as_mut().map(|f| &mut f.at),
        }
    }

    /// Why a step cannot be left.
    fn why_not(&self, step: usize, cx: &App) -> Option<String> {
        match self.editor()? {
            Editor::Group => self.group_why_not(step, cx),
            Editor::Profile => self.profile_why_not(step, cx),
            Editor::Focus => self.focus_why_not(step, cx),
        }
    }

    fn pick_step(&mut self, step: usize, cx: &mut Context<Self>) {
        if let Some(at) = self.stepper_mut()
            && step <= at.reached
        {
            at.go(step);
            self.error = None;
        }
        cx.notify();
    }

    fn next(&mut self, cx: &mut Context<Self>) {
        let Some(at) = self.stepper() else {
            return;
        };
        match self.why_not(at.step, cx) {
            Some(why) => self.error = Some(why.into()),
            None => {
                if let Some(stepper) = self.stepper_mut() {
                    stepper.go(at.step + 1);
                }
                self.error = None;
            }
        }
        cx.notify();
    }

    /// Whether what is edited can be saved; if not, shows the first step that stands in
    /// the way.
    pub(super) fn complete(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(editor) = self.editor() else {
            return false;
        };
        for step in 0..editor.steps().len() {
            if let Some(why) = self.why_not(step, cx) {
                if let Some(stepper) = self.stepper_mut() {
                    stepper.go(step);
                }
                self.error = Some(why.into());
                cx.notify();
                return false;
            }
        }
        true
    }

    fn unsaved(&self, cx: &App) -> bool {
        self.group_unsaved(cx) || self.profile_unsaved(cx) || self.focus_unsaved(cx)
    }

    /// As a click in the side bar: asks before unsaved changes are lost.
    pub fn go(&mut self, section: Section, cx: &mut Context<Self>) {
        if self.unsaved(cx) {
            self.ask_to_discard(Then::Go(section), cx);
        } else {
            self.show(section, cx);
        }
    }

    /// The back gesture of a phone: one thing back, as the way back on screen does;
    /// `false` when there is nothing left but to leave the app.
    pub fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // A block screen hides everything: back leaves it, as its button does, not a page
        // under it.
        if self.model.blocked.is_some() {
            self.run(Action::CloseBlock { leave: true }, window, cx);
        } else if self.checklist_shown() {
            self.close_checklist(cx);
        } else if self.menu.take().is_some()
            || self.question.take().is_some()
            || self.paired.take().is_some()
            || self.wheel.take().is_some()
            || self.renaming.take().is_some()
            || self.lock.take().is_some()
        {
            cx.notify();
        } else if self.editor().is_some() {
            self.cancel(window, cx);
        } else if self.section != Section::Home {
            self.go(Section::Home, cx);
        } else {
            return false;
        }
        true
    }

    pub(super) fn ask_to_discard(&mut self, then: Then, cx: &mut Context<Self>) {
        self.question = Some(Question {
            title: tr!("editor.discard_title").into(),
            text: tr!("editor.discard_text").into(),
            action: tr!("editor.discard").into(),
            danger: true,
            then,
        });
        cx.notify();
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.editor() {
            Some(Editor::Group) => self.save_group(window, cx),
            Some(Editor::Profile) => self.save_profile(window, cx),
            Some(Editor::Focus) => self.save_focus(window, cx),
            None => {}
        }
    }

    fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.editor() {
            Some(Editor::Group) => self.cancel_group(window, cx),
            _ => self.go(self.section, cx),
        }
    }

    /// The frame of an editor: the way back and the steps stay at the top, its buttons
    /// float.
    pub(super) fn editor_page(
        &self,
        title: impl Into<SharedString>,
        back: &'static str,
        body: impl IntoElement,
        cx: &mut Context<Self>,
    ) -> Page {
        let header = ComplexPageHeader::new(title, "").back(
            back,
            cx.listener(|this, _, window, cx| this.cancel(window, cx)),
        );
        let mut page = Page::new(header, body);
        let (Some(editor), Some(at)) = (self.editor(), self.stepper()) else {
            return page;
        };
        let names = editor.steps();
        page.steps = Some(
            ComplexSteps::new("step", names, at.step, at.reached)
                .compact(self.model.phone)
                .on_pick(cx.listener(|this, step: &usize, _, cx| this.pick_step(*step, cx))),
        );
        let save = cx.listener(|this, _: &gpui_kit::ClickEvent, window, cx| this.save(window, cx));
        let mut actions = ComplexActions::new("editor")
            .docked(self.model.phone)
            .cancel(cx.listener(|this, _, window, cx| this.cancel(window, cx)));
        if !at.new {
            actions = actions.primary("Save", save);
        } else {
            if at.step > 0 {
                actions = actions.back(cx.listener(move |this, _, _, cx| {
                    this.pick_step(at.step - 1, cx);
                }));
            }
            actions = if at.step + 1 < names.len() {
                actions.primary("Next", cx.listener(|this, _, _, cx| this.next(cx)))
            } else if editor == Editor::Focus {
                actions.other("Create", save).primary(
                    "Start now",
                    cx.listener(|this, _, window, cx| this.start_focus(window, cx)),
                )
            } else {
                actions.primary("Create", save)
            };
        }
        if let Some(error) = &self.error {
            actions = actions.error(error.clone());
        }
        page.actions = Some(actions);
        page
    }

    /// The first thing a review shows.
    pub(super) fn review_name(icon: &str, name: String, cx: &App) -> AnyElement {
        div()
            .flex()
            .items_center()
            .gap_3()
            .child(icon_tile(icon, 56., cx))
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(name),
            )
            .into_any_element()
    }

    /// One part of a review: what it holds, whether it changed and the way to its step.
    /// `edit` and `changed` name the button and the tag.
    pub(super) fn review_part(
        &self,
        title: &'static str,
        edit: &'static str,
        step: usize,
        changed: Option<&'static str>,
        children: Vec<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let button = BaseButton::new(edit, tr!("common.edit"))
            .edit()
            .icon(IconName::Pencil)
            .on_click(cx.listener(move |this, _, _, cx| this.pick_step(step, cx)));
        let mut section = ComplexSection::new(title).action(button);
        // Everything in a new item is new: nothing to point out.
        if let Some(changed) = changed
            && self.stepper().is_some_and(|at| !at.new)
        {
            section = section.changed(changed);
        }
        section.extend(children);
        ComplexCard::new(("review", step))
            .child(section)
            .into_any_element()
    }
}
