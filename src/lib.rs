//! Shared "report an issue" logic for the Pilgrimage Software GPUI apps:
//! scrubbing attached logs, composing the issue body and compose URL, and
//! filing through `gh` with a browser fallback, and the Report Issue window.

pub mod body;
pub mod forge;
pub mod logs;
pub mod report;
pub mod screenshots;
pub mod scrub;
pub mod submit;
pub mod text;
#[cfg(feature = "gpui")]
pub mod ui;

pub use forge::{ForgeRunner, GhRunner};
pub use logs::LogSource;
pub use report::{Attachment, Config, ConfigError, Features, Report};
pub use scrub::ScrubRule;
pub use submit::{Outcome, submit};
