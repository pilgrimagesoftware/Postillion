//! The Report Issue window. An app opens it with [`open`], passing its
//! [`ReportContext`] and, for a failed action, a [`Prefill`].

mod context;
mod delivery;
mod form;
mod kind;
mod prefill;
mod state;
mod window;

pub use context::{Diagnostic, ReportContext, diagnostics_markdown};
pub use kind::Kind;
pub use prefill::Prefill;
pub use crate::text::{self, Lookup, fill, keys, text};
pub use window::open;
