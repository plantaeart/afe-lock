//! The guard in the top bar while the service runs (S-DESK-004 R9).

use ksni::MenuItem;
use ksni::blocking::{Handle, TrayMethods as _};
use ksni::menu::StandardItem;

use crate::install_linux::TRAY_ICON;

/// The icon, for as long as it is held.
pub struct Tray {
    _shown: Handle<Item>,
}

struct Item(Box<dyn FnMut() + Send>);

impl ksni::Tray for Item {
    fn id(&self) -> String {
        "afe-lock".into()
    }

    fn title(&self) -> String {
        "AFE lock".into()
    }

    fn icon_name(&self) -> String {
        TRAY_ICON.into()
    }

    fn activate(&mut self, _: i32, _: i32) {
        (self.0)();
    }

    // Opening is all it offers: nothing here stops a lock.
    fn menu(&self) -> Vec<MenuItem<Item>> {
        let open = StandardItem {
            label: "Open AFE lock".into(),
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
    Ok(Tray { _shown: shown })
}
