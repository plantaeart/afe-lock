//! All afe-lock behavior: no graphics, no system calls. Behavior is specified in `specs/`.

rust_i18n::i18n!("locales", fallback = "en");

mod backup;
mod core;
mod edit;
mod locks;
mod model;
mod ready;
mod saved;
mod share;
mod status;
mod unlock;

pub use crate::core::Core;
pub use crate::edit::{next_name, rule_stricter};
pub use model::*;
mod update;

pub use ready::{AppKind, READY, Ready, kind_of};
pub use saved::{Kind, Saved, Stored};
pub use share::Bundle;
pub use status::{DailyTime, Opened, Phase, Status, Wait};
pub use unlock::CONFIRM_SECONDS;
pub use update::{RELEASES, Update, newer};
pub mod words;
pub use words::{LANGUAGES, Language};
