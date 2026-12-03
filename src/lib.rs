mod ast;
mod cargo;
pub mod configuration;
mod error;
mod format_range;
mod format_text;
mod generation;
mod parser;
mod sorting;

pub use error::FormatError;
pub use error::ParseError;
pub use format_range::format_text_range;
pub use format_text::format_text;

/// Re-exported so that the pool [`format_text`] and [`format_text_range`] take can be made without
/// depending on dprint-core.
pub use dprint_core::formatting::ArenaPool;

#[cfg(feature = "tracing")]
pub use format_text::trace_file;

#[cfg(feature = "wasm")]
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
mod wasm_plugin;
