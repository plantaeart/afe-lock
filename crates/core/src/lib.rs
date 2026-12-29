//! All afe-lock behavior: no graphics, no system calls. Behavior is specified in `specs/`.

mod backup;
mod core;
mod edit;
mod locks;
mod model;
mod saved;
mod share;
mod status;
mod unlock;

pub use crate::core::Core;
pub use crate::edit::{next_name, parse_daily_minutes, parse_minutes, rule_stricter};
pub use model::*;
pub use saved::{Kind, Saved, Stored};
pub use share::Bundle;
pub use status::{DailyTime, Opened, Phase, Status, Wait};
pub use unlock::CONFIRM_SECONDS;
