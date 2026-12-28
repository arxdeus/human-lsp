//! Structural readability diagnostics based on the text a person sees.

#[macro_use]
mod text;

mod checks;
pub mod config;
pub mod gate;
pub mod languages;
mod lines;
pub mod lsp;
mod report;
pub mod rules;

pub use checks::{Options, analyze};
pub use report::Diagnostic;
