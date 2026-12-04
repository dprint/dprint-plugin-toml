use super::configuration::Configuration;
use super::generation::generate;
use crate::cargo;

use crate::ast::Root;
use crate::error::FormatError;
use crate::error::ParseError;
use crate::parser;

use dprint_core::configuration::resolve_new_line_kind;
use dprint_core::formatting::Arena;
use dprint_core::formatting::ArenaPool;
use dprint_core::formatting::PrintOptions;
use std::path::Path;

/// Formats a file.
///
/// Returns the formatted text, or `None` when it's the same as what was given.
///
/// The arena the file is formatted in is taken from `arena_pool`, which keeps its memory for the
/// next format. Reuse the same pool between files, since that's faster than allocating the memory
/// again each time.
pub fn format_text(file_path: &Path, text: &str, config: &Configuration, arena_pool: &ArenaPool) -> Result<Option<String>, FormatError> {
  let result = format_text_inner(file_path, text, config, arena_pool)?;
  if is_same_text(&result, text) {
    Ok(None)
  } else {
    Ok(Some(result))
  }
}

fn format_text_inner(file_path: &Path, text: &str, config: &Configuration, arena_pool: &ArenaPool) -> Result<String, FormatError> {
  let text = strip_bom(text);
  // the parsed file is allocated in the same arena as the print items
  let arena = arena_pool.create_arena();
  let root = parse_and_process_node(&arena, file_path, text, config)?;

  Ok(print(&arena, root, text, config))
}

/// Prints the parsed file, generating its print items in the arena it was parsed into.
pub(crate) fn print<'a>(arena: &'a Arena, root: &'a Root<'a>, text: &str, config: &'a Configuration) -> String {
  let print_items = generate(arena, root, config);
  dprint_core::formatting::print(print_items, config_to_print_options(text, config))
}

#[cfg(feature = "tracing")]
pub fn trace_file(file_path: &Path, text: &str, config: &Configuration) -> dprint_core::formatting::TracingResult {
  let arena_pool = ArenaPool::new();
  let arena = arena_pool.create_arena();
  let root = parse_and_process_node(&arena, file_path, text, config).unwrap();
  dprint_core::formatting::trace_printing(generate(&arena, root, config), config_to_print_options(text, config))
}

pub(crate) fn strip_bom(text: &str) -> &str {
  text.strip_prefix("\u{FEFF}").unwrap_or(text)
}

fn parse_and_process_node<'a>(arena: &'a Arena, file_path: &Path, text: &'a str, config: &Configuration) -> Result<&'a mut Root<'a>, FormatError> {
  let root = parse(arena, text)?;
  process_node(file_path, root, config, true);
  Ok(root)
}

/// Applies the sorting options and the `Cargo.toml` conventions. The entries of the file's tables
/// are only reordered when `reorder_entries` is set, which formatting a range leaves off when that
/// would move lines outside of the range. What's within a value is sorted either way.
pub(crate) fn process_node(file_path: &Path, root: &mut Root, config: &Configuration, reorder_entries: bool) {
  crate::sorting::apply_sorting(root, config, reorder_entries);

  // after the general sorting, so that a Cargo.toml keeps its conventional order rather than an
  // alphabetical one
  if config.cargo_apply_conventions && cargo::is_cargo_toml_file(file_path) {
    cargo::apply_cargo_toml_conventions(root, reorder_entries);
  }
}

/// Parses the text into the arena.
pub(crate) fn parse<'a>(arena: &'a Arena, text: &'a str) -> Result<&'a mut Root<'a>, ParseError> {
  parser::parse(arena.bump(), text).map_err(|err| {
    let (start, end) = highlight_range(&err, text);
    ParseError::new(dprint_core::formatting::utils::string_utils::format_diagnostic(
      Some((start, end)),
      &err.message,
      text,
    ))
  })
}

/// The range to underline beneath the offending line.
///
/// The diagnostic only underlines within a single line, and draws nothing at all for an empty range
/// or one that runs past the end of its line — which is exactly what an error at the end of the
/// input or inside an unterminated string produces. Keeping the range on its own line, and at least
/// one character wide, means every error gets a caret.
fn highlight_range(err: &parser::SyntaxError, text: &str) -> (usize, usize) {
  let line_end = text[err.span.start..].find('\n').map(|i| err.span.start + i).unwrap_or(text.len());
  let end = err.span.end.min(line_end);
  if end > err.span.start {
    (err.span.start, end)
  } else {
    // an empty range still needs something to point at: the character it sits before, or the one
    // it sits after when there is nothing left in the input
    let start = err.span.start.min(text.len());
    match text[start..].chars().next() {
      Some(c) => (start, start + c.len_utf8()),
      None => (text[..start].chars().next_back().map(|c| start - c.len_utf8()).unwrap_or(start), start),
    }
  }
}

fn config_to_print_options(text: &str, config: &Configuration) -> PrintOptions {
  PrintOptions {
    indent_width: config.indent_width,
    max_width: config.line_width,
    use_tabs: config.use_tabs,
    new_line_text: resolve_new_line_kind(text, config.new_line_kind),
    // the formatted text is usually about as long as the file text
    output_capacity: text.len() + text.len() / 16,
  }
}

/// Whether the formatted text is the same as the text, which it usually is since most files are
/// already formatted (and dprint formats its output again to check it's stable).
pub(crate) fn is_same_text(formatted: &str, text: &str) -> bool {
  if cfg!(target_arch = "wasm32") {
    // comparing slices calls `memcmp`, which compares a byte at a time in wasm
    is_same_by_chunks(formatted.as_bytes(), text.as_bytes())
  } else {
    formatted == text
  }
}

/// Whether the bytes are the same, comparing them 16 at a time, since arrays of a known size are
/// compared many bytes at a time.
fn is_same_by_chunks(a: &[u8], b: &[u8]) -> bool {
  if a.len() != b.len() {
    return false;
  }
  let (a_chunks, a_rest) = a.as_chunks::<16>();
  let (b_chunks, b_rest) = b.as_chunks::<16>();
  a_chunks.iter().zip(b_chunks).all(|(a_chunk, b_chunk)| a_chunk == b_chunk) && a_rest == b_rest
}

#[cfg(test)]
mod test {
  use super::*;

  #[test]
  fn compares_by_chunks_like_comparing_slices() {
    let text = (0..100u8).collect::<Vec<_>>();
    for len in 0..text.len() {
      let a = &text[..len];
      assert!(is_same_by_chunks(a, a));
      assert!(!is_same_by_chunks(a, &text[..len + 1]));
      // a difference at every position, so it's in a chunk and in the remainder
      for at in 0..len {
        let mut b = a.to_vec();
        b[at] ^= 1;
        assert!(!is_same_by_chunks(a, &b), "{len} {at}");
      }
    }
  }

  #[test]
  fn strips_bom() {
    let config = crate::configuration::ConfigurationBuilder::new().build();
    let file_text = crate::format_text::format_text(
      &std::path::PathBuf::from("file.toml"),
      "\u{FEFF}# 1\n# 2\n",
      &config,
      &dprint_core::formatting::ArenaPool::new(),
    )
    .unwrap();

    assert_eq!(file_text.unwrap(), "# 1\n# 2\n");
  }
}
