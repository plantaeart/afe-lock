//! Groups of apps: one row each, and three steps to make one (S-UI-004).

use afe_lock_core::{App, Group, ICONS, Id, Platform, next_name};
use gpui_kit::assets::IconName;
use gpui_kit::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement as _, Styled as _, Window, div,
};

use super::{Action, Backend, Question, Screens, Section};
use crate::base::{BaseButton, BaseIconButton, BaseInput, focus_all, hex, icon_tile, note, tokens};
use crate::complex::{
    AppFace, AppView, ComplexAppPicker, ComplexEmptyState, ComplexGroupRow, ComplexIconPicker,
    ComplexSection, ComplexSetupGuide, PickApp,
};

const STEPS: [&str; 3] = ["Name and icon", "Apps", "Review"];

/// A group being made or edited.
pub(super) struct GroupForm {
    group: Group,
    before: Group,
    /// Reached from a profile: go back there.
    from_profile: bool,
    /// The step of a new group; `None` when an existing one is edited.
    pub(super) step: Option<usize>,
}

impl<B: Backend> Screens<B> {
    pub(super) fn new_group(
        &mut self,
        from_profile: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let group = Group {
            id: self.new_id("group"),
            name: next_name("Group", self.model.groups.iter().map(|g| g.name.as_str())),
            ..Group::default()
        };
        self.edit_group(group, from_profile, Some(0), window, cx);
        // Typing replaces the name given by default.
        focus_all(&self.fields.name, window, cx);
    }

    pub(super) fn edit_group(
        &mut self,
        group: Group,
        from_profile: bool,
        step: Option<usize>,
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
            step,
        });
        cx.notify();
    }

    /// Back to where the group was opened from, with `made` if one was saved.
    fn leave_group(&mut self, made: Option<Id>, window: &mut Window, cx: &mut Context<Self>) {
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

    fn save_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = &self.group else {
            return;
        };
        let mut group = form.group.clone();
        group.name = Self::typed(&self.fields.name, cx);
        let id = group.id.clone();
        if self.run(Action::SaveGroup(group), window, cx) {
            self.leave_group(Some(id), window, cx);
        }
    }

    pub(super) fn groups(&mut self, cx: &mut Context<Self>) -> AnyElement {
        if self.group.is_some() {
            return self.group_editor(cx);
        }
        let new = BaseButton::new("new-group", "New group")
            .primary()
            .icon(IconName::Plus)
            .on_click(cx.listener(|this, _, window, cx| this.new_group(false, window, cx)));
        let header = Self::header("Groups", "Sort your distracting apps once, then lock them.");
        if self.model.groups.is_empty() {
            return div()
                .flex()
                .flex_col()
                .gap_6()
                .child(header)
                .child(
                    ComplexEmptyState::new("No group yet", "For example Social, Games or Video.")
                        .action(new),
                )
                .into_any_element();
        }
        let rows: Vec<_> = self
            .model
            .groups
            .iter()
            .enumerate()
            .map(|(index, group)| {
                let edited = group.clone();
                let edit = BaseIconButton::new(("edit-group", index), IconName::Pencil, "Edit")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.edit_group(edited.clone(), false, None, window, cx);
                    }));
                let (id, name) = (group.id.clone(), group.name.clone());
                let delete =
                    BaseIconButton::new(("delete-group", index), IconName::Trash, "Delete")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.question = Some(Question {
                                title: format!("Delete {name}?").into(),
                                text: "Its apps stay on your computer.".into(),
                                action: "Delete".into(),
                                danger: true,
                                then: Action::DeleteGroup(id.clone()),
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
                    "In no profile yet".to_owned()
                } else {
                    format!("In {}", users.join(", "))
                };
                ComplexGroupRow::new(group.name.clone(), group.icon.clone(), about)
                    .apps(self.faces([&group.id]))
                    .action(edit)
                    .action(delete)
            })
            .collect();
        let error = self
            .error
            .clone()
            .map(|text| div().text_color(hex(tokens(cx).c.danger)).child(text));
        div()
            .flex()
            .flex_col()
            .gap_6()
            .child(header.action(new))
            .children(error)
            .child(self.grid("groups", 1, rows))
            .into_any_element()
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
            .child(icon_tile(&form.group.icon, 56., cx))
            .child(BaseInput::new(&self.fields.name, "Group name"));
        let icons = ComplexIconPicker::new("group-icon", &ICONS, form.group.icon.clone()).on_pick(
            cx.listener(|this, index: &usize, _, cx| {
                if let (Some(form), Some(&icon)) = (&mut this.group, ICONS.get(*index)) {
                    form.group.icon = icon.into();
                }
                cx.notify();
            }),
        );
        vec![
            named.into_any_element(),
            note("Icon", cx).into_any_element(),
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
        let chosen = |id: &str| group.apps.iter().any(|a| a.id == id);
        // Open apps first, then by name.
        let mut apps: Vec<_> = self
            .model
            .apps
            .iter()
            .filter(|a| a.name.to_lowercase().contains(&search))
            .collect();
        apps.sort_by_cached_key(|a| (!a.open, a.name.to_lowercase()));
        let ids: Vec<String> = apps.iter().map(|a| a.id.clone()).collect();
        let held = self.model.held.contains(&group.id);
        let picks = apps.iter().map(|a| PickApp {
            name: a.name.clone().into(),
            icon: a.icon.clone(),
            open: a.open,
            on: chosen(&a.id),
            // A lock keeps what the group already holds.
            fixed: held && form.before.apps.iter().any(|x| x.id == a.id),
        });
        let picker = ComplexAppPicker::new("group-apps", picks)
            .view(self.model.view)
            .count(group.apps.len())
            .bare()
            .on_view(cx.listener(|this, view: &AppView, window, cx| {
                this.run(Action::SetView(*view), window, cx);
            }))
            .on_pick(cx.listener(move |this, index: &usize, _, cx| {
                let (Some(form), Some(id)) = (&mut this.group, ids.get(*index)) else {
                    return;
                };
                let app = App {
                    platform: Platform::Desktop,
                    id: id.clone(),
                };
                this.error = None;
                if !form.group.apps.remove(&app) {
                    form.group.apps.insert(app);
                }
                cx.notify();
            }));
        vec![
            BaseInput::new(&self.fields.search, "Search apps").into_any_element(),
            picker.into_any_element(),
        ]
    }

    /// What was chosen, before it is made.
    fn review_part(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(form) = &self.group else {
            return Vec::new();
        };
        let title = div()
            .flex()
            .items_center()
            .gap_3()
            .child(icon_tile(&form.group.icon, 56., cx))
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(Self::typed(&self.fields.name, cx)),
            );
        let apps = self
            .model
            .apps
            .iter()
            .filter(|a| form.group.apps.iter().any(|x| x.id == a.id))
            .map(|a| AppFace {
                name: a.name.clone().into(),
                icon: a.icon.clone(),
            })
            .collect();
        vec![
            title.into_any_element(),
            Self::app_names(apps, cx).into_any_element(),
        ]
    }

    fn next_group_step(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = &self.group else {
            return;
        };
        let Some(step) = form.step else {
            return;
        };
        let why = match step {
            0 if Self::typed(&self.fields.name, cx).is_empty() => Some("Give the group a name"),
            1 if form.group.apps.is_empty() => Some("Choose at least one app"),
            _ => None,
        };
        if let Some(why) = why {
            self.error = Some(why.into());
        } else if step + 1 < STEPS.len() {
            self.error = None;
            if let Some(form) = &mut self.group {
                form.step = Some(step + 1);
            }
        } else {
            self.save_group(window, cx);
        }
        cx.notify();
    }

    fn group_editor(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let Some(form) = &self.group else {
            return div().into_any_element();
        };
        let (held, step) = (self.model.held.contains(&form.group.id), form.step);
        let locked = held.then(|| note("A lock holds this group: no app can be taken out.", cx));
        if let Some(step) = step {
            let parts = match step {
                0 => self.group_name_part(cx),
                1 => self.apps_part(cx),
                _ => self.review_part(cx),
            };
            let mut guide = ComplexSetupGuide::new("new-group-guide", &STEPS, step)
                .last("Create group")
                .on_cancel(cx.listener(|this, _, window, cx| this.leave_group(None, window, cx)))
                .on_back(cx.listener(|this, _, _, cx| {
                    if let Some(step) = this.group.as_mut().and_then(|f| f.step.as_mut()) {
                        *step = step.saturating_sub(1);
                    }
                    this.error = None;
                    cx.notify();
                }))
                .on_next(cx.listener(|this, _, window, cx| this.next_group_step(window, cx)));
            guide.extend(parts);
            if let Some(error) = &self.error {
                guide = guide.error(error.clone());
            }
            return div()
                .flex()
                .flex_col()
                .gap_5()
                .child(Self::header("New group", "Its apps are locked together."))
                .child(guide)
                .into_any_element();
        }
        let save = BaseButton::new("save-group", "Save group")
            .primary()
            .on_click(cx.listener(|this, _, window, cx| this.save_group(window, cx)));
        let cancel = BaseButton::new("cancel-group", "Cancel")
            .way_back()
            .on_click(cx.listener(|this, _, window, cx| this.leave_group(None, window, cx)));
        let error = self
            .error
            .clone()
            .map(|text| div().text_color(hex(tokens(cx).c.danger)).child(text));
        let mut name = ComplexSection::new("Name and icon");
        name.extend(self.group_name_part(cx));
        let mut apps = ComplexSection::new("Apps in this group");
        apps.extend(self.apps_part(cx));
        div()
            .flex()
            .flex_col()
            .gap_6()
            .child(Self::header("Group", "What it holds."))
            .children(locked)
            .child(name)
            .child(apps)
            .children(error)
            .child(div().flex().gap_2().child(save).child(cancel))
            .into_any_element()
    }
}
