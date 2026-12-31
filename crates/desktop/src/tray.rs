//! The guard in the top bar while the service runs (S-DESK-004 R9).

use ksni::MenuItem;
use ksni::blocking::{Handle, TrayMethods as _};
use ksni::menu::StandardItem;

use crate::install_linux::tray_icon_name;
use crate::name::{slug, title};

/// What the tray menu offers, in the language spoken.
pub fn tray_label() -> String {
    afe_lock_core::tr!("tray.open", app = title())
}

/// The icon, for as long as it is held.
pub struct Tray {
    shown: Handle<Item>,
}

impl Tray {
    /// Says the menu again, once the language has changed.
    pub fn refresh(&self) {
        // `None` only once the icon is gone, with nothing left to say.
        let _ = self.shown.update(|_| {});
    }
}

struct Item(Box<dyn FnMut() + Send>);

impl ksni::Tray for Item {
    fn id(&self) -> String {
        slug().into()
    }

    fn title(&self) -> String {
        title().into()
    }

    fn icon_name(&self) -> String {
        tray_icon_name()
    }

    fn activate(&mut self, _: i32, _: i32) {
        (self.0)();
    }

    // Opening is all it offers: nothing here stops a lock.
    fn menu(&self) -> Vec<MenuItem<Item>> {
        let open = StandardItem {
            label: tray_label(),
            activate: Box::new(|item: &mut Item| (item.0)()),
            ..StandardItem::default()
        };
        vec![open.into()]
    }
}

/// Shows the icon, calling `open` when it is pressed. A desktop with no place for it yet
/// gets it once it has one.
pub fn show_tray(open: impl FnMut() + Send + 'static) -> Result<Tray, String> {
    let item = Item(Box::new(open)).assume_sni_available(true);
    let shown = item.spawn().map_err(|error| error.to_string())?;
    Ok(Tray { shown })
}
