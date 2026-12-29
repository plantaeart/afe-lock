//! Colours and backup (S-UI-005).

use std::path::PathBuf;

use afe_lock_core::Method;
use gpui_kit::assets::IconName;
use gpui_kit::{Context, ParentElement as _, PathPromptOptions, Styled as _, Window, div};

use super::{Action, Backend, Page, Screens, dark_window};
use crate::base::{BaseButton, BaseSegmented};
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
        let permissions = (!self.model.missing.is_empty()).then(|| {
            let rows = self.model.missing.iter().enumerate().map(|(index, &p)| {
                let allow = BaseButton::new(("allow-permission", index), "Allow")
                    .secondary()
                    .on_click(self.on(Action::Allow(p), cx));
                let (title, why) = Self::words(p);
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(title)
                    .child(why)
                    .child(div().flex().child(allow))
            });
            let rows: Vec<_> = rows.collect();
            ComplexSection::new("Permissions").children(rows)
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
        let body = div()
            .flex()
            .flex_col()
            .gap_6()
            .children(permissions)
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
