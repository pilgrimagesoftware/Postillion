//! The Report Issue dialog. An app opens it with [`open`], passing its
//! [`ReportContext`] and, for a failed action, a [`Prefill`].

mod context;
mod dialog;
mod form;
mod prefill;
mod state;

pub use context::{Diagnostic, ReportContext, diagnostics_markdown};
pub use dialog::open;
pub use prefill::Prefill;
