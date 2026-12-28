//! All afe-lock behavior: no graphics, no system calls. Behavior is specified in `specs/`.

mod backup;
mod core;
mod edit;
mod locks;
mod model;
mod unlock;

pub use crate::core::Core;
pub use model::*;
