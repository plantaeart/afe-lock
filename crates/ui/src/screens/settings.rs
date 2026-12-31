//! Colours and backup (S-UI-005).

use std::path::PathBuf;

use afe_lock_core::{LANGUAGES, Language, Method, tr};
use gpui_kit::assets::IconName;
use gpui_kit::{
    Context, FontWeight, InteractiveElement as _, ParentElement as _, PathPromptOptions,
    Styled as _, Window, div, px,
};

use super::{
    Action, Backend, Page, Paired, Question, Screens, Then, Update, dark_window, kind_mark,
    network_steps,
};
use crate::base::{
    BaseButton, BaseIconButton, BaseInput, BaseQr, BaseSegmented, focus_all, hex, icon, note,
    tokens,
};
use crate::complex::{
    ComplexCard, ComplexNeedMarks, ComplexPaletteSwatch, ComplexSection, ComplexStatus,
    ComplexVersion,
};
use crate::design::{Mode, PALETTES, is_dark, palette};

const MODES: [Mode; 3] = [Mode::System, Mode::Light, Mode::Dark];

/// The flag beside a language's name; drawn, as flag emoji do not show everywhere.
fn flag(language: Language) -> Option<&'static str> {
    match language {
        Language::System => None,
        Language::English => Some(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 30 30"><path fill="#012169" d="M0 5h30v20H0z"/><path stroke="#fff" stroke-width="4" d="M0 5l30 20M30 5L0 25"/><path stroke="#c8102e" stroke-width="1.5" d="M0 5l30 20M30 5L0 25"/><path stroke="#fff" stroke-width="7" d="M15 5v20M0 15h30"/><path stroke="#c8102e" stroke-width="4" d="M15 5v20M0 15h30"/></svg>"##,
        ),
        Language::French => Some(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 30 30"><path fill="#0055a4" d="M0 5h10v20H0z"/><path fill="#fff" d="M10 5h10v20H10z"/><path fill="#ef4135" d="M20 5h10v20H20z"/></svg>"##,
        ),
    }
}

impl<B: Backend> Screens<B> {
    /// Asks where to write the backup, then writes it.
    fn export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A phone asks for the file itself.
        if self.model.phone {
            self.run(Action::Export(PathBuf::new()), window, cx);
            return;
        }
        let home = std::env::var_os("HOME").map_or_else(std::env::temp_dir, PathBuf::from);
        let chosen = cx.prompt_for_new_path(&home, Some("afe-lock-backup.json"));
        cx.spawn_in(window, async move |this, cx| {
            let chosen = chosen.await;
            this.update_in(cx, |this, window, cx| match chosen {
                Ok(Ok(Some(path))) => {
                    this.run(Action::Export(path), window, cx);
                }
                // Closed without a choice: nothing to do.
                Ok(Ok(None)) | Err(_) => {}
                Ok(Err(error)) => this.no_dialog(&error.to_string(), cx),
            })
            .ok();
        })
        .detach();
    }

    fn no_dialog(&mut self, why: &str, cx: &mut Context<Self>) {
        self.error = Some(tr!("settings.no_dialog", why = why).into());
        cx.notify();
    }

    /// Asks for a backup, then reads it.
    fn import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.model.phone {
            self.run(Action::Import(PathBuf::new()), window, cx);
            return;
        }
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let chosen = chosen.await;
            this.update_in(cx, |this, window, cx| match chosen {
                Ok(Ok(Some(paths))) => {
                    if let Some(path) = paths.into_iter().next() {
                        this.run(Action::Import(path), window, cx);
                    }
                }
                Ok(Ok(None)) | Err(_) => {}
                Ok(Err(error)) => this.no_dialog(&error.to_string(), cx),
            })
            .ok();
        })
        .detach();
    }

    /// A paired device: what it is, what it is called here, and removing it.
    fn device_card(&self, index: usize, device: &Paired, cx: &mut Context<Self>) -> ComplexCard {
        let (id, name) = (device.id.clone(), device.name.clone());
        let about = [&device.brand, &device.model]
            .into_iter()
            .filter(|part| !part.is_empty())
            .cloned()
            .chain((!device.version.is_empty()).then(|| format!("AFE lock {}", device.version)))
            .collect::<Vec<_>>()
            .join(" · ");
        let mark = div()
            .flex_none()
            .text_color(hex(tokens(cx).c.accent))
            .child(icon(kind_mark(device.platform), 28.));
        let card = ComplexCard::new(("device", index));
        if self.renaming.as_ref() == Some(&id) {
            let save = BaseButton::new("rename-save", tr!("common.save"))
                .primary()
                .on_click(cx.listener(move |this, _, window, cx| {
                    let name = Self::typed(&this.fields.rename, cx);
                    this.renaming = None;
                    let id = id.clone();
                    this.run(Action::Rename { id, name }, window, cx);
                }));
            let cancel = BaseButton::new("rename-cancel", tr!("common.cancel"))
                .way_back()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.renaming = None;
                    cx.notify();
                }));
            return card
                .child(BaseInput::new(
                    &self.fields.rename,
                    tr!("field.device_name"),
                ))
                .child(div().flex().justify_end().gap_2().child(cancel).child(save));
        }
        let (renamed, shown) = (id.clone(), name.clone());
        let rename = BaseButton::new(("rename", index), tr!("settings.rename"))
            .edit()
            .icon(IconName::Pencil)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.renaming = Some(renamed.clone());
                Self::set(&this.fields.rename, &shown, window, cx);
                focus_all(&this.fields.rename, window, cx);
                cx.notify();
            }));
        let gone = self.model.unpairing.join(", ");
        let text = if gone.is_empty() {
            tr!("settings.remove_text").to_owned()
        } else {
            tr!("settings.remove_gone", gone = gone)
        };
        let remove = BaseButton::new(("unpair", index), tr!("common.remove"))
            .danger()
            .icon(IconName::Trash)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.question = Some(Question {
                    title: tr!("settings.remove_title", name = name).into(),
                    text: text.clone().into(),
                    action: tr!("common.remove").into(),
                    danger: true,
                    then: Then::Run(Box::new(Action::Unpair(id.clone()))),
                });
                cx.notify();
            }));
        let named = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(140.))
            .child(
                div()
                    .debug_selector(move || format!("device-{index}-name"))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(device.name.clone()),
            )
            .child(note(about, cx).text_xs());
        card.child(
            div()
                .debug_selector(move || format!("device-{index}"))
                .flex()
                .flex_wrap()
                .items_center()
                .gap_3()
                .child(mark)
                .child(named)
                .child(div().flex().gap_2().child(rename).child(remove)),
        )
    }

    /// The paired devices, and how one is added: one phone, one computer.
    fn devices_section(&self, cx: &mut Context<Self>) -> ComplexSection {
        let cards: Vec<_> = self
            .model
            .devices
            .iter()
            .enumerate()
            .map(|(index, device)| self.device_card(index, device, cx))
            .collect();
        let paired = !cards.is_empty();
        // Android 17 and later keep the local network from an app until allowed.
        let asked = self.model.local_off || self.model.android >= 37;
        let network = (paired && self.model.phone && asked).then(|| {
            let off = self.model.local_off;
            let (selector, said, button) = if off {
                let allow = BaseButton::new("allow-local", tr!("settings.turn_on"))
                    .secondary()
                    .on_click(self.on(Action::AllowLocalNetwork, cx));
                ("slow-sharing", tr!("settings.sharing_slow"), allow)
            } else {
                let stop = BaseButton::new("stop-local", tr!("settings.turn_off"))
                    .danger()
                    .on_click(self.on(Action::StopLocalNetwork, cx));
                ("fast-sharing", tr!("settings.sharing_fast"), stop)
            };
            let open = self.menu == Some(("wifi-help", 0));
            let name = tr!("settings.wifi_help");
            let help = BaseIconButton::new("wifi-help", IconName::CircleQuestionMark, name)
                .on(open)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.menu = (!open).then_some(("wifi-help", 0));
                    cx.notify();
                }));
            let explained = if open {
                network_steps(self.model.brand).into()
            } else {
                Vec::new()
            };
            let status = ComplexStatus::new(tr!("settings.wifi_sharing"), !off, said, button);
            div()
                .debug_selector(move || selector.into())
                .child(status.help(help, explained))
        });
        let section = ComplexSection::new(tr!("settings.devices"))
            .child(tr!("settings.devices_text"))
            .children(cards)
            .children(network);
        if paired {
            section
        } else if self.model.phone {
            let scan = BaseButton::new("pair-computer", tr!("settings.pair_computer"))
                .secondary()
                .on_click(self.on(Action::ScanCode, cx));
            section.child(div().flex().child(scan))
        } else if let Some(code) = &self.model.code {
            let cancel = BaseButton::new("cancel-pair", tr!("common.cancel"))
                .secondary()
                .on_click(self.on(Action::CancelPair, cx));
            let steps = [tr!("settings.pair_steps"), tr!("settings.code_once")];
            let card = div()
                .debug_selector(|| "pairing-card".into())
                .flex()
                .flex_col()
                .items_center()
                .gap_3()
                .w_full()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr!("settings.pair_phone")),
                )
                .child(BaseQr::new(code.clone()))
                .children(steps.map(|step| note(step, cx).text_center()))
                .child(cancel);
            section.child(ComplexCard::new("pairing").child(card))
        } else {
            let pair = BaseButton::new("pair-phone", tr!("settings.pair_phone"))
                .secondary()
                .on_click(self.on(Action::Pair, cx));
            section.child(div().flex().child(pair))
        }
    }

    /// The version, what is known about a newer one and the one thing to do about it.
    fn version_card(&self, cx: &mut Context<Self>) -> ComplexVersion {
        let update = self.model.update.clone();
        let check = |label: &'static str, cx: &mut Context<Self>| {
            BaseButton::new("update-check", label)
                .secondary()
                .icon(IconName::RefreshCw)
                .on_click(self.on(Action::CheckUpdate, cx))
        };
        let action = match &update {
            None | Some(Update::Latest) => Some(check(tr!("settings.check_updates"), cx)),
            Some(Update::Checking) => Some(check(tr!("settings.check_updates"), cx).loading()),
            Some(Update::Failed(_)) => Some(check(tr!("settings.try_again"), cx)),
            Some(Update::Out(version)) => {
                let label = if self.model.phone {
                    tr!("settings.open_obtainium").to_owned()
                } else {
                    tr!("settings.update_to", version = version)
                };
                let button = BaseButton::new("update", label)
                    .primary()
                    .icon(IconName::Download);
                Some(button.on_click(self.on(Action::Update, cx)))
            }
            Some(Update::Busy(_)) => None,
            Some(Update::Done(_)) => {
                let button = BaseButton::new("update-restart", tr!("settings.restart")).primary();
                Some(button.on_click(self.on(Action::Restart, cx)))
            }
        };
        let card = ComplexVersion::new(env!("CARGO_PKG_VERSION")).update(update);
        match action {
            Some(action) => card.action(action),
            None => card,
        }
    }

    pub(super) fn settings(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Page {
        let look = self.model.look;
        let dark = is_dark(look.mode, dark_window(window));
        let chosen = palette(look.palette).key;
        let swatches: Vec<_> = PALETTES
            .iter()
            .map(|p| {
                ComplexPaletteSwatch::new(p.key, p, dark)
                    .chosen(p.key == chosen)
                    .compact(self.model.phone)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let mut look = this.model.look;
                        look.palette = p.key;
                        this.run(Action::SetLook(look), window, cx);
                    }))
            })
            .collect();
        let modes = BaseSegmented::new(
            "mode",
            [
                tr!("settings.mode_system"),
                tr!("settings.mode_light"),
                tr!("settings.mode_dark"),
            ],
        )
        .chosen(MODES.iter().position(|&m| m == look.mode).unwrap_or(0))
        .on_pick(cx.listener(|this, index: &usize, window, cx| {
            let mut look = this.model.look;
            look.mode = MODES.get(*index).copied().unwrap_or_default();
            this.run(Action::SetLook(look), window, cx);
        }));
        let export = BaseButton::new("export", tr!("settings.export"))
            .secondary()
            .icon(IconName::Upload)
            .on_click(cx.listener(|this, _, window, cx| this.export(window, cx)));
        let import = BaseButton::new("import", tr!("settings.import"))
            .secondary()
            .icon(IconName::Download)
            .on_click(cx.listener(|this, _, window, cx| this.import(window, cx)));
        let error = self.error_line(cx);
        let permissions = self.model.phone.then(|| {
            let open = BaseButton::new("what-is-needed", tr!("settings.what_is_needed"))
                .secondary()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.checklist = true;
                    cx.notify();
                }));
            let marks = ComplexNeedMarks(self.need_states());
            let row = div().flex().flex_wrap().items_center().gap_3();
            ComplexSection::new(tr!("settings.this_phone")).child(row.child(open).child(marks))
        });
        let objects = self.model.phone.then(|| {
            let rows = [
                (
                    Method::Barcode,
                    tr!("settings.barcode"),
                    "register-barcode",
                    "remove-barcode",
                ),
                (
                    Method::Nfc,
                    tr!("settings.nfc"),
                    "register-nfc",
                    "remove-nfc",
                ),
            ]
            .map(|(method, name, register, remove)| {
                let known = self.model.keys.contains(&method);
                let label = if known {
                    tr!("settings.replace")
                } else {
                    tr!("settings.register")
                };
                let read = Action::ReadKey {
                    method,
                    target: None,
                };
                let register = BaseButton::new(register, label)
                    .secondary()
                    .on_click(self.on(read, cx));
                let remove = known.then(|| {
                    BaseButton::new(remove, tr!("common.remove"))
                        .quiet()
                        .on_click(self.on(Action::RemoveKey(method), cx))
                });
                let state = if known {
                    tr!("settings.registered")
                } else {
                    tr!("settings.none_yet")
                };
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(tr!("settings.object_line", name = name, state = state))
                    .child(div().flex().gap_2().child(register).children(remove))
            });
            ComplexSection::new(tr!("settings.objects"))
                .child(tr!("settings.objects_text"))
                .children(rows)
        });
        let devices = self.devices_section(cx);
        let hours = BaseSegmented::new(
            "hours",
            [tr!("settings.hours_24"), tr!("settings.hours_12")],
        )
        .chosen(usize::from(self.model.twelve))
        .on_pick(cx.listener(|this, index: &usize, window, cx| {
            let twelve = *index == 1;
            this.run(Action::SetHours { twelve }, window, cx);
        }));
        let version = self.version_card(cx);
        // Each language is named in itself; "System" follows the device.
        let names = LANGUAGES.iter().map(|l| l.2);
        let flags = LANGUAGES.iter().map(|l| flag(l.0));
        let chosen = LANGUAGES.iter().position(|l| l.0 == self.model.language);
        let language = BaseSegmented::new(
            "language",
            std::iter::once(tr!("language.system")).chain(names),
        )
        .pictures(std::iter::once(None).chain(flags))
        .chosen(chosen.map_or(0, |at| at + 1))
        .on_pick(cx.listener(|this, index: &usize, window, cx| {
            let language = index
                .checked_sub(1)
                .and_then(|at| LANGUAGES.get(at))
                .map_or(Language::System, |l| l.0);
            this.run(Action::SetLanguage(language), window, cx);
        }));
        let body = div()
            .flex()
            .flex_col()
            .gap_6()
            .children(permissions)
            .child(devices)
            .children(objects)
            .child(
                ComplexSection::new(tr!("settings.colours"))
                    .child(div().flex().flex_wrap().gap_1().children(swatches))
                    .child(modes),
            )
            .child(ComplexSection::new(tr!("language.title")).child(div().flex().child(language)))
            .child(ComplexSection::new(tr!("settings.hours")).child(div().flex().child(hours)))
            .child(
                ComplexSection::new(tr!("settings.backup"))
                    .child(tr!("settings.backup_text"))
                    .child(div().flex().gap_2().child(export).child(import))
                    .children(error),
            )
            .child(version);
        Page::new(
            Self::header(tr!("common.settings"), tr!("settings.about")),
            body,
        )
    }
}
