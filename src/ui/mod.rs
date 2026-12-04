//! The Report Issue dialog. An app opens it with [`open`], passing its
//! [`ReportContext`] and, for a failed action, a [`Prefill`].

mod context;
mod delivery;
mod dialog;
mod form;
mod kind;
mod prefill;
mod state;
mod text;

pub use context::{Diagnostic, ReportContext, diagnostics_markdown};
pub use dialog::open;
pub use kind::Kind;
pub use prefill::Prefill;
pub use text::{Lookup, fill, keys, text};
