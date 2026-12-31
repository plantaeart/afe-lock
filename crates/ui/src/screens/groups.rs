//! Groups of apps: one row each, and three steps to make one (S-UI-004).

use afe_lock_core::{App, Group, ICONS, Id, next_name, tr};
use gpui_kit::assets::IconName;
use gpui_kit::{
    AnyElement, App as Ui, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    Styled as _, Window, div,
};

use super::editor::Stepper;
use super::{Action, Backend, Page, Question, Screens, Section, Then, kind_mark};
use crate::base::{BaseButton, BaseInput, note, subheading};
use crate::complex::{
    AppFace, AppView, ComplexAppPicker, ComplexEmptyState, ComplexGroupRow, ComplexIconPicker,
    PickApp, picked_icon,
};

/// Keys of the words table, translated where the steps are drawn.
pub(super) const STEPS: [&str; 3] = ["group.step.name", "group.step.apps", "group.step.review"];
pub(super) const REVIEW: usize = STEPS.len() - 1;

/// A group being made or edited.
pub(super) struct GroupForm {
    group: Group,
    before: Group,
    /// Reached from a profile: go back there.
    from_profile: bool,
    pub(super) at: Stepper,
}

impl<B: Backend> Screens<B> {
    pub(super) fn new_group(
        &mut self,
        from_profile: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let group = Group {
            id: self.backend.new_id("group"),
            name: next_name(
                tr!("group.default_name"),
                self.model.groups.iter().map(|g| g.name.as_str()),
            ),
            ..Group::default()
        };
        self.edit_group(group, from_profile, true, 0, window, cx);
    }

    pub(super) fn edit_group(
        &mut self,
        group: Group,
        from_profile: bool,
        new: bool,
        step: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        Self::set(&self.fields.name, &group.name, window, cx);
        Self::set(&self.fields.search, "", window, cx);
        self.error = None;
        self.group = Some(GroupForm {
            before: group.clone(),
            group,
            from_profile,
            at: Stepper::new(new, step, STEPS.len()),
        });
        cx.notify();
    }

    /// Back to where the group was opened from, with `made` if one was saved.
    pub(super) fn leave_group(
        &mut self,
        made: Option<Id>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let from_profile = self.group.take().is_some_and(|form| form.from_profile);
        self.error = None;
        if from_profile {
            self.section = Section::Profiles;
            if let Some(form) = &mut self.profile {
                if let Some(id) = made {
                    form.profile.groups.entry(id).or_default();
                }
                let name = form.profile.name.clone();
                Self::set(&self.fields.name, &name, window, cx);
            }
        }
        cx.notify();
    }

    /// The group with what is typed.
    fn group_typed(&self, form: &GroupForm, cx: &Ui) -> Group {
        let mut group = form.group.clone();
        group.name = Self::typed(&self.fields.name, cx);
        group
    }

    pub(super) fn group_unsaved(&self, cx: &Ui) -> bool {
        self.group
            .as_ref()
            .is_some_and(|form| self.group_typed(form, cx) != form.before)
    }

    pub(super) fn group_why_not(&self, step: usize, cx: &Ui) -> Option<String> {
        let group = self.group_typed(self.group.as_ref()?, cx);
        match step {
            0 if group.name.is_empty() => Some(tr!("group.need_name").into()),
            1 if group.apps.is_empty() => Some(tr!("group.need_app").into()),
            _ => None,
        }
    }

    pub(super) fn save_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.complete(cx) {
            return;
        }
        let Some(form) = &self.group else {
            return;
        };
        let group = self.group_typed(form, cx);
        let id = group.id.clone();
        if self.run(Action::SaveGroup(group), window, cx) {
            self.leave_group(Some(id), window, cx);
        }
    }

    pub(super) fn cancel_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.group_unsaved(cx) {
            self.ask_to_discard(Then::LeaveGroup, cx);
        } else {
            self.leave_group(None, window, cx);
        }
    }

    pub(super) fn groups(&mut self, cx: &mut Context<Self>) -> Page {
        if self.group.is_some() {
            return self.group_editor(cx);
        }
        let new = BaseButton::new("new-group", tr!("group.new"))
            .primary()
            .icon_only(self.model.phone)
            .icon(IconName::Plus)
            .on_click(cx.listener(|this, _, window, cx| this.new_group(false, window, cx)));
        let header = Self::header(tr!("common.groups"), tr!("group.about"));
        if self.model.groups.is_empty() {
            let empty = ComplexEmptyState::new(tr!("group.empty_title"), tr!("group.empty_text"))
                .action(new);
            return Page::new(header, empty);
        }
        let paired = !self.model.devices.is_empty();
        let rows: Vec<_> = self
            .model
            .groups
            .iter()
            .enumerate()
            .filter(|(_, group)| self.filtered(group.apps.iter().map(|a| a.platform)))
            .map(|(index, group)| {
                let edited = group.clone();
                let edit = BaseButton::new(("edit-group", index), tr!("common.edit"))
                    .edit()
                    .icon(IconName::Pencil)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.edit_group(edited.clone(), false, false, 0, window, cx);
                    }));
                let (id, name) = (group.id.clone(), group.name.clone());
                let delete = BaseButton::new(("delete-group", index), tr!("common.delete"))
                    .danger()
                    .icon(IconName::Trash)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.menu = None;
                        this.question = Some(Question {
                            title: tr!("group.delete_ask", name = name).into(),
                            text: tr!("group.apps_stay").into(),
                            action: tr!("common.delete").into(),
                            danger: true,
                            then: Then::Run(Box::new(Action::DeleteGroup(id.clone()))),
                        });
                        cx.notify();
                    }));
                let users: Vec<&str> = self
                    .model
                    .profiles
                    .iter()
                    .filter(|p| p.groups.contains_key(&group.id))
                    .map(|p| p.name.as_str())
                    .collect();
                let about = if users.is_empty() {
                    tr!("group.in_none").to_owned()
                } else {
                    tr!("group.used_in", names = users.join(", "))
                };
                let opened = group.clone();
                let (desktop, phone) = self.devices([&group.id]);
                let row = ComplexGroupRow::new(group.name.clone(), group.icon.clone(), about)
                    .devices(paired && desktop, paired && phone)
                    .apps(self.faces([&group.id]));
                // On a phone, a tap on the card edits it.
                let row = if self.model.phone {
                    row.menu(self.more("more-group", index, delete, cx))
                } else {
                    row.action(edit).action(delete)
                };
                row.on_open(
                    ("open-group", index),
                    cx.listener(move |this, _, window, cx| {
                        this.edit_group(opened.clone(), false, false, REVIEW, window, cx);
                    }),
                )
            })
            .collect();
        let body = div()
            .flex()
            .flex_col()
            .gap_6()
            .children(self.filter_bar(cx))
            .children(self.error_line(cx))
            .child(self.grid("groups", 1, rows));
        Page::new(header.action(new), body)
    }

    /// The name and the icon.
    fn group_name_part(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(form) = &self.group else {
            return Vec::new();
        };
        let named = div()
            .flex()
            .items_center()
            .gap_3()
            .child(picked_icon(&form.group.icon, self.model.phone, cx))
            .child(BaseInput::new(&self.fields.name, tr!("group.name")));
        let icons = ComplexIconPicker::new("group-icon", &ICONS, form.group.icon.clone());
        let icons =
            icons
                .phone(self.model.phone)
                .on_pick(cx.listener(|this, index: &usize, _, cx| {
                    if let (Some(form), Some(&icon)) = (&mut this.group, ICONS.get(*index)) {
                        form.group.icon = icon.into();
                    }
                    this.error = None;
                    cx.notify();
                }));
        vec![
            named.into_any_element(),
            subheading(tr!("group.icon")).into_any_element(),
            icons.into_any_element(),
        ]
    }

    /// The search and the apps.
    fn apps_part(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(form) = &self.group else {
            return Vec::new();
        };
        let group = &form.group;
        let search = Self::typed(&self.fields.search, cx).to_lowercase();
        // This device's apps first, open ones at the top, then by name.
        let mut apps: Vec<_> = self
            .model
            .apps
            .iter()
            .filter(|a| a.label().to_lowercase().contains(&search))
            .filter(|a| self.filtered([a.platform].into_iter()))
            .collect();
        apps.sort_by_cached_key(|a| (a.device.clone(), !a.open, a.name.to_lowercase()));
        let keys: Vec<App> = apps
            .iter()
            .map(|a| App {
                platform: a.platform,
                id: a.id.clone(),
            })
            .collect();
        let held = self.model.held.contains(&group.id);
        let paired = !self.model.devices.is_empty();
        let picks = apps.iter().map(|a| PickApp {
            mark: paired.then(|| kind_mark(a.platform)),
            name: a.label().into(),
            icon: a.icon.clone(),
            away: a.away,
            coming: a.coming,
            open: a.open,
            on: group.apps.iter().any(|x| a.is(x)),
            // A lock keeps what the group already holds.
            fixed: held && form.before.apps.iter().any(|x| a.is(x)),
        });
        let picker = ComplexAppPicker::new("group-apps", picks)
            .view(self.model.view)
            .phone(self.model.phone)
            .count(group.apps.len())
            .bare()
            .on_view(cx.listener(|this, view: &AppView, window, cx| {
                this.run(Action::SetView(*view), window, cx);
            }))
            .on_pick(cx.listener(move |this, index: &usize, _, cx| {
                let (Some(form), Some(app)) = (&mut this.group, keys.get(*index)) else {
                    return;
                };
                this.error = None;
                if !form.group.apps.remove(app) {
                    form.group.apps.insert(app.clone());
                }
                cx.notify();
            }));
        let search_box =
            BaseInput::new(&self.fields.search, tr!("field.search_apps")).clearable("clear-search");
        let mut parts = vec![search_box.into_any_element()];
        parts.extend(self.filter_bar(cx));
        parts.push(picker.into_any_element());
        parts
    }

    /// The icon and name, then each part, with what changed.
    fn group_review(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(form) = &self.group else {
            return Vec::new();
        };
        let group = self.group_typed(form, cx);
        let renamed = group.name != form.before.name || group.icon != form.before.icon;
        let repicked = group.apps != form.before.apps;
        let apps = self
            .model
            .apps
            .iter()
            .filter(|a| group.apps.iter().any(|x| a.is(x)))
            .map(|a| AppFace {
                name: a.label().into(),
                icon: a.icon.clone(),
                away: a.away,
                coming: a.coming,
            })
            .collect();
        let name = vec![Self::review_name(&group.icon, group.name.clone(), cx)];
        let apps = vec![Self::app_names(apps, cx).into_any_element()];
        vec![
            self.review_part(
                tr!("group.step.name"),
                "edit-name",
                0,
                renamed.then_some("changed-name"),
                name,
                cx,
            ),
            self.review_part(
                tr!("group.step.apps"),
                "edit-apps",
                1,
                repicked.then_some("changed-apps"),
                apps,
                cx,
            ),
        ]
    }

    fn group_editor(&mut self, cx: &mut Context<Self>) -> Page {
        let Some(form) = &self.group else {
            return Page::new(Self::header(tr!("common.groups"), ""), div());
        };
        let held = self.model.held.contains(&form.group.id);
        let locked =
            held.then(|| note(tr!("group.held"), cx).debug_selector(|| "held-note".into()));
        let title = if form.at.new {
            tr!("group.new").to_owned()
        } else {
            form.before.name.clone()
        };
        let back = if form.from_profile {
            tr!("group.profile")
        } else {
            tr!("common.groups")
        };
        let parts = match form.at.step {
            0 => self.group_name_part(cx),
            1 => self.apps_part(cx),
            _ => self.group_review(cx),
        };
        let body = div()
            .flex()
            .flex_col()
            .gap_3()
            .children(locked)
            .children(parts);
        self.editor_page(title, back, body, cx)
    }
}
