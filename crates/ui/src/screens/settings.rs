//! Colours and backup (S-UI-005).

use std::path::PathBuf;

use afe_lock_core::Method;
use gpui_kit::assets::IconName;
use gpui_kit::{Context, ParentElement as _, PathPromptOptions, Styled as _, Window, div};

use super::{Action, Backend, Page, Question, Screens, Then, dark_window};
use crate::base::{BaseButton, BaseQr, BaseSegmented, note};
use crate::complex::{ComplexPaletteSwatch, ComplexSection};
use crate::design::{Mode, PALETTES, is_dark, palette};

const MODES: [Mode; 3] = [Mode::System, Mode::Light, Mode::Dark];

impl<B: Backend> Screens<B> {
    /// Asks where to write the backup, then writes it.
    fn export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let home = std::env::var_os("HOME").map_or_else(std::env::temp_dir, PathBuf::from);
        let chosen = cx.prompt_for_new_path(&home, Some("afe-lock-backup.json"));
        cx.spawn_in(window, async move |this, cx| {
            // Closed without a choice: nothing to do.
            if let Ok(Ok(Some(path))) = chosen.await {
                this.update_in(cx, |this, window, cx| {
                    this.run(Action::Export(path), window, cx)
                })
                .ok();
            }
        })
        .detach();
    }

    /// Asks for a backup, then reads it.
    fn import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = chosen.await
                && let Some(path) = paths.into_iter().next()
            {
                this.update_in(cx, |this, window, cx| {
                    this.run(Action::Import(path), window, cx)
                })
                .ok();
            }
        })
        .detach();
    }

    /// The paired devices, and how one is added.
    fn devices_section(&self, cx: &mut Context<Self>) -> ComplexSection {
        let rows = self
            .model
            .devices
            .iter()
            .enumerate()
            .map(|(index, device)| {
                let (id, name) = (device.id.clone(), device.name.clone());
                let remove = BaseButton::new(("unpair", index), "Remove")
                    .quiet()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.question = Some(Question {
                            title: format!("Remove {name}?").into(),
                            text: "It keeps what it has, and no lock is lifted.".into(),
                            action: "Remove".into(),
                            danger: true,
                            then: Then::Run(Box::new(Action::Unpair(id.clone()))),
                        });
                        cx.notify();
                    }));
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(device.name.clone())
                    .child(remove)
            });
        let section = ComplexSection::new("Devices")
            .child("Paired devices share profiles, groups and locks.")
            .children(rows);
        if self.model.phone {
            let scan = BaseButton::new("pair-computer", "Pair with a computer")
                .secondary()
                .on_click(self.on(Action::ScanCode, cx));
            section.child(div().flex().child(scan))
        } else if let Some(code) = &self.model.code {
            let cancel = BaseButton::new("cancel-pair", "Cancel")
                .secondary()
                .on_click(self.on(Action::CancelPair, cx));
            section
                .child(div().flex().child(BaseQr::new(code.clone())))
                .child(note(
                    "On your phone, open Settings and tap \"Pair with a computer\". The code works once, for 5 minutes.",
                    cx,
                ))
                .child(div().flex().child(cancel))
        } else {
            let pair = BaseButton::new("pair-phone", "Pair a phone")
                .secondary()
                .on_click(self.on(Action::Pair, cx));
            section.child(div().flex().child(pair))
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
            let open = BaseButton::new("what-is-needed", "What afe-lock needs")
                .secondary()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.checklist = true;
                    cx.notify();
                }));
            ComplexSection::new("This phone").child(div().flex().child(open))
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
            .child(
                ComplexSection::new("Backup")
                    .child(
                        "Everything you set up, in one file. Importing is refused during a lock.",
                    )
                    .child(div().flex().gap_2().child(export).child(import))
                    .children(error),
            );
        Page::new(Self::header("Settings", "Colours and your data."), body)
    }
}
