//! Times formatting the `.toml` files of corpus directories, so that the performance of two
//! versions can be compared. Every file is formatted on one thread with the default configuration
//! and a reused arena pool, like the CLI does.
//!
//! ```sh
//! cargo run --release --example bench -- [mode] [--rounds <n>] <corpus dirs...>
//! ```
//!
//! Modes:
//!
//! - `bench` (default): The median and min milliseconds to format all the corpus files.
//! - `fingerprint`: A hash of the formatted text of every file, which shows whether a change
//!   affected the output.

use std::hash::Hash;
use std::hash::Hasher;
use std::path::Path;
use std::path::PathBuf;
use std::time::Instant;

use dprint_plugin_toml::configuration::ConfigurationBuilder;
use dprint_plugin_toml::format_text;
use dprint_plugin_toml::ArenaPool;

const SKIPPED_DIR_NAMES: &[&str] = &["node_modules", ".git", "target"];

fn main() {
  let mut mode = "bench".to_string();
  let mut rounds = 10;
  let mut dirs = Vec::new();
  let mut args = std::env::args().skip(1);
  while let Some(arg) = args.next() {
    match arg.as_str() {
      "--rounds" => rounds = args.next().unwrap().parse().unwrap(),
      "bench" | "fingerprint" => mode = arg,
      _ => dirs.push(PathBuf::from(arg)),
    }
  }
  assert!(!dirs.is_empty(), "Provide the corpus directories.");

  let mut paths = Vec::new();
  for dir in &dirs {
    collect_toml_files(dir, &mut paths);
  }
  paths.sort();
  let files = paths
    .into_iter()
    .filter_map(|path| std::fs::read_to_string(&path).ok().map(|text| (path, text)))
    .collect::<Vec<_>>();
  let total_bytes = files.iter().map(|(_, text)| text.len()).sum::<usize>();
  eprintln!("{} files, {} KB", files.len(), total_bytes / 1024);

  let config = ConfigurationBuilder::new().build();
  let arena_pool = ArenaPool::new();
  match mode.as_str() {
    "fingerprint" => {
      let mut hasher = std::collections::hash_map::DefaultHasher::new();
      for (path, text) in &files {
        match format_text(path, text, &config, &arena_pool) {
          Ok(result) => result.hash(&mut hasher),
          Err(err) => err.to_string().hash(&mut hasher),
        }
      }
      println!("{:016x}", hasher.finish());
    }
    _ => {
      let mut times = Vec::with_capacity(rounds);
      for _ in 0..rounds {
        let start = Instant::now();
        for (path, text) in &files {
          let _ = std::hint::black_box(format_text(path, text, &config, &arena_pool));
        }
        times.push(start.elapsed().as_secs_f64() * 1000.0);
      }
      times.sort_by(|a, b| a.partial_cmp(b).unwrap());
      println!("median {:.2}ms, min {:.2}ms", times[times.len() / 2], times[0]);
    }
  }
}

fn collect_toml_files(dir: &Path, paths: &mut Vec<PathBuf>) {
  let Ok(entries) = std::fs::read_dir(dir) else {
    return;
  };
  for entry in entries.flatten() {
    let path = entry.path();
    let Ok(file_type) = entry.file_type() else {
      continue;
    };
    if file_type.is_dir() {
      if !SKIPPED_DIR_NAMES.iter().any(|name| path.file_name().is_some_and(|n| n == *name)) {
        collect_toml_files(&path, paths);
      }
    } else if path.extension().is_some_and(|e| e == "toml") {
      paths.push(path);
    }
  }
}
