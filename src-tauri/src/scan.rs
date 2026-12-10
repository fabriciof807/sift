//! Folder walking and metadata extraction.
//!
//! Extraction is parallel but capped at four threads: decoding several 40 MP
//! photos at once is a fast way to run a laptop out of memory.

use std::path::{Path, PathBuf};
use std::time::{Instant, UNIX_EPOCH};

use anyhow::{bail, Context, Result};
use rayon::prelude::*;
use walkdir::WalkDir;

use crate::extract;
use crate::model::{FileItem, ScanResult};

const MAX_FILES: usize = 4_000;
const MAX_DEPTH: usize = 8;
const MAX_FILE_SIZE: u64 = 8 * 1024 * 1024 * 1024;

const IGNORED_DIRS: &[&str] = &[
    ".git",
    ".hg",
    ".svn",
    "node_modules",
    "__pycache__",
    ".cache",
    ".Trash",
    "$RECYCLE.BIN",
    "System Volume Information",
    "lost+found",
];

pub fn scan_folder(root: &Path, recursive: bool) -> Result<ScanResult> {
    let started = Instant::now();
    let root = root
        .canonicalize()
        .with_context(|| format!("Cannot open folder: {}", root.display()))?;
    let meta = std::fs::metadata(&root)?;
    if !meta.is_dir() {
        bail!("That is a file, not a folder. Drop the folder that contains it.");
    }

    let mut paths: Vec<PathBuf> = Vec::new();
    let mut skipped = 0usize;
    let mut truncated = false;

    let walker = WalkDir::new(&root)
        .follow_links(false)
        .max_depth(if recursive { MAX_DEPTH } else { 1 });

    for entry in walker.into_iter().filter_entry(|entry| {
        if entry.depth() == 0 {
            return true;
        }
        let name = entry.file_name().to_string_lossy();
        !(entry.file_type().is_dir()
            && (name.starts_with('.') || IGNORED_DIRS.contains(&name.as_ref())))
    }) {
        let Ok(entry) = entry else {
            skipped += 1;
            continue;
        };
        if entry.depth() == 0 {
            continue;
        }
        let name = entry.file_name().to_string_lossy();
        if name.starts_with('.') {
            if entry.file_type().is_file() {
                skipped += 1;
            }
            continue;
        }
        if !entry.file_type().is_file() || entry.file_type().is_symlink() {
            continue;
        }
        if paths.len() >= MAX_FILES {
            truncated = true;
            break;
        }
        match entry.metadata() {
            Ok(m) if m.len() > 0 && m.len() <= MAX_FILE_SIZE => {
                paths.push(entry.path().to_path_buf())
            }
            _ => skipped += 1,
        }
    }

    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .thread_name(|i| format!("sift-extract-{i}"))
        .build()
        .context("building extraction pool")?;

    let mut items: Vec<FileItem> = pool
        .install(|| {
            paths
                .par_iter()
                .map(|path| build_item(path, &root))
                .collect::<Vec<Option<FileItem>>>()
        })
        .into_iter()
        .flatten()
        .collect();

    // Newest first is the most useful default for a downloads folder.
    items.sort_by(|a, b| {
        b.modified_ms
            .cmp(&a.modified_ms)
            .then_with(|| a.name.cmp(&b.name))
    });

    Ok(ScanResult {
        root: root.to_string_lossy().to_string(),
        items,
        skipped,
        truncated,
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

fn build_item(path: &Path, root: &Path) -> Option<FileItem> {
    let fs_meta = std::fs::metadata(path).ok()?;
    let modified_ms = fs_meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let size = fs_meta.len();
    let name = path.file_name()?.to_string_lossy().to_string();
    let ext = extract::extension(path);
    let rel = path
        .strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .to_string();
    let kind = extract::detect_kind(path, &ext);
    let extracted = extract::extract(path, size, modified_ms);

    let id = blake3::hash(format!("{}:{}:{}", rel, size, modified_ms).as_bytes())
        .to_hex()
        .to_string()[..16]
        .to_string();

    Some(FileItem {
        id,
        path: path.to_string_lossy().to_string(),
        rel_path: rel,
        name,
        ext,
        kind,
        size,
        modified_ms,
        metadata: extracted.metadata,
        analysis: None,
        signature: extracted.signature,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn scans_nested_files_and_skips_hidden() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("nested")).unwrap();
        fs::write(dir.path().join("hello.txt"), "hello world from a test file").unwrap();
        fs::write(
            dir.path().join("nested").join("note.md"),
            "# A note\n\nsome content",
        )
        .unwrap();
        fs::write(dir.path().join(".secret"), "nope").unwrap();

        let result = scan_folder(dir.path(), true).unwrap();
        let names: Vec<&str> = result.items.iter().map(|i| i.name.as_str()).collect();
        assert!(names.contains(&"hello.txt"));
        assert!(names.contains(&"note.md"));
        assert!(!names.contains(&".secret"));
        let note = result.items.iter().find(|i| i.name == "note.md").unwrap();
        assert!(note
            .metadata
            .excerpt
            .as_deref()
            .unwrap_or("")
            .contains("A note"));
        assert_eq!(note.rel_path.replace('\\', "/"), "nested/note.md");
    }
}
