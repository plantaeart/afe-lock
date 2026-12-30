//! The names and icons of the apps in groups, which travel in a backup so that they are
//! still shown where no device has them (S-CORE-006 R9).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use afe_lock_core::{App, Platform};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::desk::System;
use crate::icons::{self, Icon};
use crate::service::Service;

/// Where they are kept among the settings.
pub(crate) const SETTING: &str = "backup-apps";
/// A longer name in a file is cut.
const NAME: usize = 100;

/// An app a backup named.
#[derive(Debug, Serialize, Deserialize)]
pub struct KnownApp {
    pub platform: Platform,
    pub id: String,
    pub name: String,
    pub icon: Option<PathBuf>,
}

/// One as written in a backup, with its icon's bytes, or as kept here, with its digest.
#[derive(Serialize, Deserialize)]
struct Entry<I> {
    platform: Platform,
    id: String,
    name: String,
    icon: Option<I>,
}

impl<S: System> Service<S> {
    fn backup_icons(&self) -> PathBuf {
        self.folder().join("backup-icons")
    }

    fn kept(&self) -> Vec<Entry<String>> {
        let kept = self.settings().get(SETTING);
        kept.and_then(|text| serde_json::from_str(text).ok())
            .unwrap_or_default()
    }

    pub(crate) fn known(&self) -> Vec<KnownApp> {
        let folder = self.backup_icons();
        self.kept()
            .into_iter()
            .map(|app| KnownApp {
                platform: app.platform,
                id: app.id,
                name: app.name,
                icon: app.icon.and_then(|digest| icons::kept(&folder, &digest)),
            })
            .collect()
    }

    /// Each app of a group that something here can name, as a backup writes it.
    pub(crate) fn named_apps(&self) -> Value {
        let grouped: BTreeSet<App> = self
            .core()
            .groups()
            .flat_map(|group| group.apps.iter().cloned())
            .collect();
        // The later ones are the better known: an old backup, a paired device, this one.
        let mut named = BTreeMap::new();
        for app in self.known() {
            named.insert((app.platform, app.id), (app.name, app.icon));
        }
        for app in self.others() {
            named.insert((app.platform, app.id), (app.name, app.icon));
        }
        let platform = self.platform();
        for entry in self.listed_apps() {
            named.insert((platform, entry.id), (entry.name, entry.icon));
        }
        let pack = |file: &Path| icons::pack(&icons::digest(file)?, file);
        let written: Vec<Entry<Icon>> = grouped
            .into_iter()
            .filter_map(|app| {
                let (name, icon) = named.remove(&(app.platform, app.id.clone()))?;
                Some(Entry {
                    platform: app.platform,
                    id: app.id,
                    name,
                    icon: icon.as_deref().and_then(pack),
                })
            })
            .collect();
        serde_json::to_value(written).unwrap_or_default()
    }

    /// Keeps what an imported backup says of its apps; what is not well formed is left.
    pub(crate) fn keep_named(&mut self, apps: &Value) {
        let folder = self.backup_icons();
        let mut kept: BTreeMap<(Platform, String), Entry<String>> = self
            .kept()
            .into_iter()
            .map(|app| ((app.platform, app.id.clone()), app))
            .collect();
        for app in apps.as_array().into_iter().flatten() {
            let Ok(app) = Entry::<Icon>::deserialize(app) else {
                continue;
            };
            let digest = app.icon.and_then(|icon| {
                icons::keep(&folder, &icon);
                icons::kept(&folder, &icon.digest).map(|_| icon.digest)
            });
            let entry = Entry {
                platform: app.platform,
                id: app.id.clone(),
                name: app.name.chars().take(NAME).collect(),
                icon: digest,
            };
            kept.insert((app.platform, app.id), entry);
        }
        let kept: Vec<_> = kept.into_values().collect();
        if let Ok(text) = serde_json::to_string(&kept) {
            self.set_setting(SETTING, text);
        }
    }
}
