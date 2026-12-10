//! Applying a reviewed plan: safe moves, collision handling, an undo journal.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{Context, Result};
use rusqlite::Connection;

use crate::config::NamingSettings;
use crate::memory::{self, Journal, JournalItem};
use crate::model::{ApplyReport, FailedFile, FileKind, MovedFile, UndoReport};
use crate::naming;

#[derive(Debug, Clone)]
pub struct ApplyCandidate {
    pub id: String,
    pub source: PathBuf,
    pub ext: String,
    pub kind: FileKind,
    pub original_name: String,
    pub stem: String,
    pub category: String,
    pub year: Option<i32>,
}

pub fn apply_batch(
    root: &Path,
    candidates: Vec<ApplyCandidate>,
    naming_settings: &NamingSettings,
    conn: &mut Connection,
    provider: &str,
    data_dir: &Path,
) -> Result<ApplyReport> {
    let started = Instant::now();
    let root = root
        .canonicalize()
        .with_context(|| format!("Cannot open folder: {}", root.display()))?;
    let batch_id = uuid::Uuid::new_v4().to_string();
    let created_at = chrono::Utc::now().to_rfc3339();
    let mut reserved: HashSet<PathBuf> = HashSet::new();
    let mut moved: Vec<MovedFile> = Vec::new();
    let mut failed: Vec<FailedFile> = Vec::new();
    let mut skipped = 0usize;
    let mut journal_items: Vec<JournalItem> = Vec::new();

    for candidate in candidates {
        let source = candidate.source.clone();
        if !source.exists() {
            failed.push(FailedFile {
                id: candidate.id,
                name: candidate.original_name,
                error: "File is no longer there (moved or deleted since the scan).".into(),
            });
            continue;
        }
        let ext = naming::sanitize_ext(&candidate.ext);
        let stem = {
            let s = naming::sanitize_stem(&candidate.stem);
            if s.is_empty() || s == "untitled" {
                naming::sanitize_stem(
                    source
                        .file_stem()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_else(|| "untitled".to_string())
                        .as_str(),
                )
            } else {
                s
            }
        };
        let stem = {
            let suffix = format!(".{ext}");
            if !ext.is_empty() && stem.to_lowercase().ends_with(&suffix) {
                let cut = stem.len() - suffix.len();
                stem[..cut].to_string()
            } else {
                stem
            }
        };
        let category = naming::sanitize_component(&candidate.category, "Other");

        let target_dir = if naming_settings.organize {
            let mut dir = root.join(&category);
            if naming_settings.include_year {
                if let Some(year) = candidate.year.filter(|y| (1900..=2100).contains(y)) {
                    dir = dir.join(year.to_string());
                }
            }
            dir
        } else {
            match source.parent() {
                Some(parent) => parent.to_path_buf(),
                None => {
                    failed.push(FailedFile {
                        id: candidate.id,
                        name: candidate.original_name,
                        error: "Cannot determine the file's folder.".into(),
                    });
                    continue;
                }
            }
        };

        // Lexical containment check: a category can never escape the root.
        if !path_is_inside(&target_dir, &root) {
            failed.push(FailedFile {
                id: candidate.id,
                name: candidate.original_name,
                error: "Refusing to move outside the chosen folder.".into(),
            });
            continue;
        }

        if let Err(e) = fs::create_dir_all(&target_dir) {
            failed.push(FailedFile {
                id: candidate.id,
                name: candidate.original_name,
                error: format!("Could not create {}: {e}", target_dir.display()),
            });
            continue;
        }

        let desired = target_dir.join(naming::join_filename(&stem, &ext));
        if desired == source {
            skipped += 1;
            continue;
        }
        let destination = naming::unique_path(&target_dir, &stem, &ext, &mut reserved);

        match move_file(&source, &destination) {
            Ok(()) => {
                let rel_to = destination
                    .strip_prefix(&root)
                    .unwrap_or(&destination)
                    .to_string_lossy()
                    .to_string();
                moved.push(MovedFile {
                    id: candidate.id.clone(),
                    from: source.to_string_lossy().to_string(),
                    to: destination.to_string_lossy().to_string(),
                    rel_to: rel_to.clone(),
                    category: category.clone(),
                });
                journal_items.push(JournalItem {
                    id: candidate.id,
                    from: source.to_string_lossy().to_string(),
                    to: destination.to_string_lossy().to_string(),
                    rel_to,
                    category,
                    kind: candidate.kind,
                    original_name: candidate.original_name,
                });
            }
            Err(e) => failed.push(FailedFile {
                id: candidate.id,
                name: candidate.original_name,
                error: format!("Move failed: {e}"),
            }),
        }
    }

    let mut batch_id_out = None;
    if !journal_items.is_empty() {
        let journal = Journal {
            batch_id: batch_id.clone(),
            created_at,
            root: root.to_string_lossy().to_string(),
            items: journal_items,
        };
        let history_dir = data_dir.join("history");
        if let Err(e) = fs::create_dir_all(&history_dir) {
            eprintln!("[sift] could not create history dir: {e}");
        } else {
            let path = history_dir.join(format!("{batch_id}.json"));
            match serde_json::to_vec_pretty(&journal) {
                Ok(bytes) => {
                    if let Err(e) = fs::write(&path, bytes) {
                        eprintln!("[sift] could not write journal: {e}");
                    }
                }
                Err(e) => eprintln!("[sift] could not serialize journal: {e}"),
            }
        }
        if let Err(e) = memory::record_batch(conn, &journal, provider) {
            eprintln!("[sift] could not record decisions: {e}");
        }
        batch_id_out = Some(batch_id);
    }

    Ok(ApplyReport {
        batch_id: batch_id_out,
        moved,
        skipped,
        failed,
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

pub fn undo_last(conn: &mut Connection) -> Result<UndoReport> {
    let Some(journal) = memory::latest_batch(conn)? else {
        return Ok(UndoReport::default());
    };
    let mut restored = Vec::new();
    let mut failed = Vec::new();
    let mut skipped = 0usize;
    let mut reserved: HashSet<PathBuf> = HashSet::new();

    for item in &journal.items {
        let current = PathBuf::from(&item.to);
        let original = PathBuf::from(&item.from);
        if !current.exists() {
            skipped += 1;
            continue;
        }
        if let Some(parent) = original.parent() {
            if let Err(e) = fs::create_dir_all(parent) {
                failed.push(FailedFile {
                    id: item.id.clone(),
                    name: item.original_name.clone(),
                    error: format!("Could not recreate the original folder: {e}"),
                });
                continue;
            }
        }
        let parent = original.parent().unwrap_or_else(|| Path::new("."));
        let stem = original
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| item.original_name.clone());
        let ext = original
            .extension()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let destination = naming::unique_path(parent, &stem, &ext, &mut reserved);

        match move_file(&current, &destination) {
            Ok(()) => restored.push(MovedFile {
                id: item.id.clone(),
                from: current.to_string_lossy().to_string(),
                to: destination.to_string_lossy().to_string(),
                rel_to: item.rel_to.clone(),
                category: item.category.clone(),
            }),
            Err(e) => failed.push(FailedFile {
                id: item.id.clone(),
                name: item.original_name.clone(),
                error: format!("Could not restore: {e}"),
            }),
        }
    }

    memory::mark_undone(conn, &journal.batch_id)?;

    Ok(UndoReport {
        batch_id: Some(journal.batch_id),
        restored,
        failed,
        skipped,
    })
}

fn path_is_inside(path: &Path, root: &Path) -> bool {
    // Both paths are lexical joins of sanitized components; canonicalizing the
    // not-yet-created destination is not possible, so compare components.
    path.components().count() >= root.components().count()
        && path
            .components()
            .zip(root.components())
            .all(|(a, b)| a == b)
        && !path
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
}

pub fn move_file(source: &Path, destination: &Path) -> io::Result<()> {
    if source == destination {
        return Ok(());
    }
    // Case-only renames need a two-step dance on case-insensitive filesystems.
    if source.to_string_lossy().to_lowercase() == destination.to_string_lossy().to_lowercase() {
        let tmp = source.with_file_name(format!(".sift-{}", uuid::Uuid::new_v4()));
        fs::rename(source, &tmp)?;
        return match fs::rename(&tmp, destination) {
            Ok(()) => Ok(()),
            Err(e) => {
                let _ = fs::rename(&tmp, source);
                Err(e)
            }
        };
    }

    match fs::rename(source, destination) {
        Ok(()) => Ok(()),
        Err(_) => {
            // Cross-device move (or a filesystem that refuses rename): copy.
            fs::copy(source, destination)?;
            if let Err(e) = fs::remove_file(source) {
                let _ = fs::remove_file(destination);
                return Err(e);
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::NamingSettings;
    use crate::memory;

    fn candidate(id: &str, source: &Path, stem: &str, category: &str) -> ApplyCandidate {
        ApplyCandidate {
            id: id.into(),
            source: source.to_path_buf(),
            ext: source
                .extension()
                .map(|e| e.to_string_lossy().to_string())
                .unwrap_or_default(),
            kind: FileKind::Image,
            original_name: source
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default(),
            stem: stem.into(),
            category: category.into(),
            year: None,
        }
    }

    #[test]
    fn applies_and_undoes() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("root");
        fs::create_dir_all(&root).unwrap();
        let photo = root.join("IMG_1.jpg");
        fs::write(&photo, b"photo").unwrap();
        let mut conn = memory::open(&dir.path().join("m.sqlite")).unwrap();
        let settings = NamingSettings::default();

        let report = apply_batch(
            &root,
            vec![candidate("1", &photo, "clouds_over_lake", "Nature")],
            &settings,
            &mut conn,
            "test",
            dir.path(),
        )
        .unwrap();
        assert_eq!(report.moved.len(), 1);
        assert!(root.join("Nature").join("clouds_over_lake.jpg").exists());
        assert!(!photo.exists());

        let undo = undo_last(&mut conn).unwrap();
        assert_eq!(undo.restored.len(), 1);
        assert!(photo.exists());
        assert!(!root.join("Nature").join("clouds_over_lake.jpg").exists());
        let decisions: u64 = conn
            .query_row("SELECT COUNT(*) FROM decisions", [], |row| row.get(0))
            .unwrap();
        assert_eq!(decisions, 0, "undo should also unlearn the batch");
    }

    #[test]
    fn collision_gets_a_suffix() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::write(root.join("a.jpg"), b"a").unwrap();
        fs::write(root.join("b.jpg"), b"b").unwrap();
        let mut conn = memory::open(&dir.path().join("m.sqlite")).unwrap();
        let report = apply_batch(
            root,
            vec![
                candidate("1", &root.join("a.jpg"), "sunset", "Nature"),
                candidate("2", &root.join("b.jpg"), "sunset", "Nature"),
            ],
            &NamingSettings::default(),
            &mut conn,
            "test",
            dir.path(),
        )
        .unwrap();
        assert_eq!(report.moved.len(), 2);
        let names: Vec<String> = report
            .moved
            .iter()
            .map(|m| {
                Path::new(&m.to)
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .to_string()
            })
            .collect();
        assert!(names.contains(&"sunset.jpg".to_string()));
        assert!(names.contains(&"sunset (2).jpg".to_string()));
    }

    #[test]
    fn sanitizes_traversal_categories() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("root");
        fs::create_dir_all(&root).unwrap();
        let file = root.join("x.txt");
        fs::write(&file, b"x").unwrap();
        let mut conn = memory::open(&dir.path().join("m.sqlite")).unwrap();
        let report = apply_batch(
            &root,
            vec![candidate("1", &file, "safe", "../../evil")],
            &NamingSettings::default(),
            &mut conn,
            "test",
            dir.path(),
        )
        .unwrap();
        assert_eq!(report.moved.len(), 1);
        let to = Path::new(&report.moved[0].to);
        assert!(to.starts_with(root.canonicalize().unwrap()));
    }
}
