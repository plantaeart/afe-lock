//! The apps of this computer, so that the screens show real names and icons.

use afe_lock_core::Platform;
use afe_lock_desktop::{Entry, menu_folders};
use afe_lock_ui::screens::AppItem;

pub fn installed() -> Vec<AppItem> {
    let mut apps: Vec<AppItem> = Entry::read(&menu_folders())
        .into_iter()
        .map(|entry| AppItem {
            platform: Platform::Desktop,
            id: entry.id,
            name: entry.name,
            open: false,
            icon: entry.icon,
            device: None,
            away: false,
            coming: false,
            kind: entry.kind,
        })
        .collect();
    apps.sort_by_cached_key(|a| a.name.to_lowercase());
    apps
}
