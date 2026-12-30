//! Colours and backup (S-UI-005).

use std::path::PathBuf;

use afe_lock_core::Method;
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
        self.error = Some(format!("The file dialog could not be opened: {why}").into());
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
            let save = BaseButton::new("rename-save", "Save")
                .primary()
                .on_click(cx.listener(move |this, _, window, cx| {
                    let name = Self::typed(&this.fields.rename, cx);
                    this.renaming = None;
                    let id = id.clone();
                    this.run(Action::Rename { id, name }, window, cx);
                }));
            let cancel = BaseButton::new("rename-cancel", "Cancel")
                .way_back()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.renaming = None;
                    cx.notify();
                }));
            return card
                .child(BaseInput::new(&self.fields.rename, "Device name"))
                .child(div().flex().justify_end().gap_2().child(cancel).child(save));
        }
        let (renamed, shown) = (id.clone(), name.clone());
        let rename = BaseButton::new(("rename", index), "Rename")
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
            "Its apps leave your groups here. No lock is lifted.".to_owned()
        } else {
            format!(
                "Removed from here: {gone}. The other device keeps them, and pairing again \
                 brings them back. No lock is lifted."
            )
        };
        let remove = BaseButton::new(("unpair", index), "Remove")
            .danger()
            .icon(IconName::Trash)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.question = Some(Question {
                    title: format!("Remove {name}?").into(),
                    text: text.clone().into(),
                    action: "Remove".into(),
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
                let allow = BaseButton::new("allow-local", "Turn on")
                    .secondary()
                    .on_click(self.on(Action::AllowLocalNetwork, cx));
                (
                    "slow-sharing",
                    "Sharing is slow: paired devices cannot reach each other over your Wi-Fi.",
                    allow,
                )
            } else {
                let stop = BaseButton::new("stop-local", "Turn off")
                    .danger()
                    .on_click(self.on(Action::StopLocalNetwork, cx));
                (
                    "fast-sharing",
                    "Paired devices share directly over your Wi-Fi.",
                    stop,
                )
            };
            let open = self.menu == Some(("wifi-help", 0));
            let name = "How to turn it on and off";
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
            let status = ComplexStatus::new("Wi-Fi sharing", !off, said, button);
            div()
                .debug_selector(move || selector.into())
                .child(status.help(help, explained))
        });
        let section = ComplexSection::new("Devices")
            .child("Paired devices share profiles, groups and locks.")
            .children(cards)
            .children(network);
        if paired {
            section
        } else if self.model.phone {
            let scan = BaseButton::new("pair-computer", "Pair with a computer")
                .secondary()
                .on_click(self.on(Action::ScanCode, cx));
            section.child(div().flex().child(scan))
        } else if let Some(code) = &self.model.code {
            let cancel = BaseButton::new("cancel-pair", "Cancel")
                .secondary()
                .on_click(self.on(Action::CancelPair, cx));
            let steps = [
                "On your phone, open Settings and tap \"Pair with a computer\".",
                "The code works once, for 5 minutes.",
            ];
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
                        .child("Pair a phone"),
                )
                .child(BaseQr::new(code.clone()))
                .children(steps.map(|step| note(step, cx).text_center()))
                .child(cancel);
            section.child(ComplexCard::new("pairing").child(card))
        } else {
            let pair = BaseButton::new("pair-phone", "Pair a phone")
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
            None | Some(Update::Latest) => Some(check("Check for updates", cx)),
            Some(Update::Checking) => Some(check("Check for updates", cx).loading()),
            Some(Update::Failed(_)) => Some(check("Try again", cx)),
            Some(Update::Out(version)) => {
                let label = if self.model.phone {
                    "Open Obtainium".to_owned()
                } else {
                    format!("Update to {version}")
                };
                let button = BaseButton::new("update", label)
                    .primary()
                    .icon(IconName::Download);
                Some(button.on_click(self.on(Action::Update, cx)))
            }
            Some(Update::Busy(_)) => None,
            Some(Update::Done(_)) => {
                let button = BaseButton::new("update-restart", "Restart AFE lock").primary();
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
        let modes = BaseSegmented::new("mode", ["System", "Light", "Dark"])
            .chosen(MODES.iter().position(|&m| m == look.mode).unwrap_or(0))
            .on_pick(cx.listener(|this, index: &usize, window, cx| {
                let mut look = this.model.look;
                look.mode = MODES.get(*index).copied().unwrap_or_default();
                this.run(Action::SetLook(look), window, cx);
            }));
        let export = BaseButton::new("export", "Export...")
            .secondary()
            .icon(IconName::Upload)
            .on_click(cx.listener(|this, _, window, cx| this.export(window, cx)));
        let import = BaseButton::new("import", "Import...")
            .secondary()
            .icon(IconName::Download)
            .on_click(cx.listener(|this, _, window, cx| this.import(window, cx)));
        let error = self.error_line(cx);
        let permissions = self.model.phone.then(|| {
            let open = BaseButton::new("what-is-needed", "What AFE lock needs")
                .secondary()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.checklist = true;
                    cx.notify();
                }));
            let marks = ComplexNeedMarks(self.need_states());
            let row = div().flex().flex_wrap().items_center().gap_3();
            ComplexSection::new("This phone").child(row.child(open).child(marks))
        });
        let objects = self.model.phone.then(|| {
            let rows = [
                (
                    Method::Barcode,
                    "Barcode",
                    "register-barcode",
                    "remove-barcode",
                ),
                (Method::Nfc, "NFC tag", "register-nfc", "remove-nfc"),
            ]
            .map(|(method, name, register, remove)| {
                let known = self.model.keys.contains(&method);
                let label = if known { "Replace" } else { "Register" };
                let read = Action::ReadKey {
                    method,
                    target: None,
                };
                let register = BaseButton::new(register, label)
                    .secondary()
                    .on_click(self.on(read, cx));
                let remove = known.then(|| {
                    BaseButton::new(remove, "Remove")
                        .quiet()
                        .on_click(self.on(Action::RemoveKey(method), cx))
                });
                let state = if known { "registered" } else { "none yet" };
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(format!("{name}: {state}"))
                    .child(div().flex().gap_2().child(register).children(remove))
            });
            ComplexSection::new("Unlock objects")
                .child("Put them out of reach: unlocking needs a walk to them.")
                .children(rows)
        });
        let devices = self.devices_section(cx);
        let hours = BaseSegmented::new("hours", ["24 hour", "12 hour (AM, PM)"])
            .chosen(usize::from(self.model.twelve))
            .on_pick(cx.listener(|this, index: &usize, window, cx| {
                let twelve = *index == 1;
                this.run(Action::SetHours { twelve }, window, cx);
            }));
        let version = self.version_card(cx);
        let body = div()
            .flex()
            .flex_col()
            .gap_6()
            .children(permissions)
            .child(devices)
            .children(objects)
            .child(
                ComplexSection::new("Colours")
                    .child(div().flex().flex_wrap().gap_1().children(swatches))
                    .child(modes),
            )
            .child(ComplexSection::new("Hours").child(div().flex().child(hours)))
            .child(
                ComplexSection::new("Backup")
                    .child(
                        "Everything you set up, in one file. Importing is refused during a lock.",
                    )
                    .child(div().flex().gap_2().child(export).child(import))
                    .children(error),
            )
            .child(version);
        Page::new(Self::header("Settings", "Colours and your data."), body)
    }
}
