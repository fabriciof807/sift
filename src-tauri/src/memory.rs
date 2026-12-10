//! Local learning store: accepted decisions become few-shot hints, repeated
//! analyses are cached, and every applied batch leaves an undo journal.
//!
//! Everything lives in one SQLite file under the app's data directory. There
//! is no sync, no account and no network path out of this module.

use std::path::Path;

use anyhow::{Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::model::{Analysis, CategoryCount, FileKind, MemoryExample, MemoryHints, MemoryStats};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JournalItem {
    pub id: String,
    pub from: String,
    pub to: String,
    pub rel_to: String,
    pub category: String,
    pub kind: FileKind,
    pub original_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Journal {
    pub batch_id: String,
    pub created_at: String,
    pub root: String,
    pub items: Vec<JournalItem>,
}

pub fn open(path: &Path) -> Result<Connection> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    let conn = Connection::open(path).with_context(|| format!("opening {}", path.display()))?;
    conn.pragma_update(None, "journal_mode", "WAL").ok();
    conn.pragma_update(None, "synchronous", "NORMAL").ok();
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS decisions (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            kind TEXT NOT NULL,
            original_name TEXT NOT NULL,
            final_stem TEXT NOT NULL,
            category TEXT NOT NULL,
            provider TEXT NOT NULL,
            accepted_at TEXT NOT NULL,
            batch_id TEXT
        );
        CREATE INDEX IF NOT EXISTS idx_decisions_kind ON decisions(kind, id DESC);
        CREATE TABLE IF NOT EXISTS batches (
            id TEXT PRIMARY KEY,
            created_at TEXT NOT NULL,
            root TEXT NOT NULL,
            items_json TEXT NOT NULL,
            undone INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE IF NOT EXISTS analysis_cache (
            cache_key TEXT PRIMARY KEY,
            provider_sig TEXT NOT NULL,
            payload TEXT NOT NULL,
            created_at INTEGER NOT NULL
        );
        "#,
    )?;
    // Safe migration for databases created before decisions were linked to batches.
    let has_batch = conn
        .prepare("PRAGMA table_info(decisions)")?
        .query_map([], |row| row.get::<_, String>(1))?
        .filter_map(Result::ok)
        .any(|name| name == "batch_id");
    if !has_batch {
        conn.execute("ALTER TABLE decisions ADD COLUMN batch_id TEXT", [])?;
    }
    Ok(conn)
}

pub fn record_batch(conn: &mut Connection, journal: &Journal, provider: &str) -> Result<()> {
    let tx = conn.transaction()?;
    for item in &journal.items {
        tx.execute(
            "INSERT INTO decisions (kind, original_name, final_stem, category, provider, accepted_at, batch_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                kind_str(item.kind),
                item.original_name,
                Path::new(&item.to)
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default(),
                item.category,
                provider,
                journal.created_at,
                journal.batch_id,
            ],
        )?;
    }
    tx.execute(
        "INSERT OR REPLACE INTO batches (id, created_at, root, items_json, undone)
         VALUES (?1, ?2, ?3, ?4, 0)",
        params![
            journal.batch_id,
            journal.created_at,
            journal.root,
            serde_json::to_string(&journal.items)?
        ],
    )?;
    tx.commit()?;
    Ok(())
}

pub fn latest_batch(conn: &Connection) -> Result<Option<Journal>> {
    let row: Option<(String, String, String, String)> = conn
        .query_row(
            "SELECT id, created_at, root, items_json FROM batches WHERE undone = 0 ORDER BY created_at DESC, rowid DESC LIMIT 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()?;
    let Some((batch_id, created_at, root, items_json)) = row else {
        return Ok(None);
    };
    let items: Vec<JournalItem> = serde_json::from_str(&items_json)?;
    Ok(Some(Journal {
        batch_id,
        created_at,
        root,
        items,
    }))
}

pub fn mark_undone(conn: &Connection, batch_id: &str) -> Result<()> {
    conn.execute(
        "UPDATE batches SET undone = 1 WHERE id = ?1",
        params![batch_id],
    )?;
    // An undone batch should not keep steering future suggestions.
    conn.execute(
        "DELETE FROM decisions WHERE batch_id = ?1",
        params![batch_id],
    )?;
    Ok(())
}

pub fn hints(conn: &Connection, kind: FileKind, limit: usize) -> Result<MemoryHints> {
    let mut stmt = conn.prepare(
        "SELECT kind, original_name, final_stem, category, accepted_at
         FROM decisions WHERE kind = ?1 ORDER BY id DESC LIMIT ?2",
    )?;
    let examples: Vec<MemoryExample> = stmt
        .query_map(params![kind_str(kind), limit as i64], |row| {
            Ok(MemoryExample {
                kind: parse_kind(&row.get::<_, String>(0)?),
                original_name: row.get(1)?,
                final_stem: row.get(2)?,
                category: row.get(3)?,
                accepted_at: row.get(4)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut stmt = conn.prepare(
        "SELECT category, COUNT(*) as n FROM decisions GROUP BY category ORDER BY n DESC LIMIT 8",
    )?;
    let category_counts = stmt
        .query_map([], |row| {
            Ok(CategoryCount {
                category: row.get(0)?,
                count: row.get::<_, i64>(1)? as u64,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(MemoryHints {
        examples,
        category_counts,
    })
}

pub fn stats(conn: &Connection) -> Result<MemoryStats> {
    let decisions: u64 =
        conn.query_row("SELECT COUNT(*) FROM decisions", [], |r| r.get::<_, i64>(0))? as u64;
    let batches: u64 =
        conn.query_row("SELECT COUNT(*) FROM batches", [], |r| r.get::<_, i64>(0))? as u64;
    let undoable: u64 =
        conn.query_row("SELECT COUNT(*) FROM batches WHERE undone = 0", [], |r| {
            r.get::<_, i64>(0)
        })? as u64;
    let cached: u64 = conn.query_row("SELECT COUNT(*) FROM analysis_cache", [], |r| {
        r.get::<_, i64>(0)
    })? as u64;

    let mut stmt = conn.prepare(
        "SELECT category, COUNT(*) as n FROM decisions GROUP BY category ORDER BY n DESC LIMIT 8",
    )?;
    let top_categories = stmt
        .query_map([], |row| {
            Ok(CategoryCount {
                category: row.get(0)?,
                count: row.get::<_, i64>(1)? as u64,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut stmt = conn.prepare(
        "SELECT kind, original_name, final_stem, category, accepted_at
         FROM decisions ORDER BY id DESC LIMIT 6",
    )?;
    let recent = stmt
        .query_map([], |row| {
            Ok(MemoryExample {
                kind: parse_kind(&row.get::<_, String>(0)?),
                original_name: row.get(1)?,
                final_stem: row.get(2)?,
                category: row.get(3)?,
                accepted_at: row.get(4)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(MemoryStats {
        decisions,
        batches,
        undoable,
        cached_analyses: cached,
        top_categories,
        recent,
    })
}

pub fn cache_get(conn: &Connection, key: &str, provider_sig: &str) -> Result<Option<Analysis>> {
    let payload: Option<(String, String)> = conn
        .query_row(
            "SELECT provider_sig, payload FROM analysis_cache WHERE cache_key = ?1",
            params![key],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((sig, payload)) = payload else {
        return Ok(None);
    };
    if sig != provider_sig {
        return Ok(None);
    }
    let mut analysis: Analysis = serde_json::from_str(&payload)?;
    analysis.cached = true;
    Ok(Some(analysis))
}

pub fn cache_put(
    conn: &Connection,
    key: &str,
    provider_sig: &str,
    analysis: &Analysis,
) -> Result<()> {
    let payload = serde_json::to_string(analysis)?;
    conn.execute(
        "INSERT OR REPLACE INTO analysis_cache (cache_key, provider_sig, payload, created_at)
         VALUES (?1, ?2, ?3, ?4)",
        params![key, provider_sig, payload, chrono::Utc::now().timestamp()],
    )?;
    Ok(())
}

pub fn prune_cache(conn: &Connection, days: i64) -> Result<usize> {
    let cutoff = chrono::Utc::now().timestamp() - days.max(1) * 86_400;
    let deleted = conn.execute(
        "DELETE FROM analysis_cache WHERE created_at < ?1",
        params![cutoff],
    )?;
    Ok(deleted)
}

pub fn clear(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "DELETE FROM decisions; DELETE FROM batches; DELETE FROM analysis_cache; VACUUM;",
    )?;
    Ok(())
}

fn kind_str(kind: FileKind) -> &'static str {
    kind.as_str()
}

fn parse_kind(raw: &str) -> FileKind {
    match raw {
        "image" => FileKind::Image,
        "pdf" => FileKind::Pdf,
        "text" => FileKind::Text,
        "document" => FileKind::Document,
        "audio" => FileKind::Audio,
        "video" => FileKind::Video,
        _ => FileKind::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn journal() -> Journal {
        Journal {
            batch_id: "b1".into(),
            created_at: "2026-01-01T00:00:00Z".into(),
            root: "/tmp".into(),
            items: vec![JournalItem {
                id: "1".into(),
                from: "/tmp/IMG_1.jpg".into(),
                to: "/tmp/Nature/clouds.jpg".into(),
                rel_to: "Nature/clouds.jpg".into(),
                category: "Nature".into(),
                kind: FileKind::Image,
                original_name: "IMG_1.jpg".into(),
            }],
        }
    }

    #[test]
    fn records_and_reads_hints() {
        let mut conn = open(Path::new(":memory:")).unwrap();
        record_batch(&mut conn, &journal(), "heuristic").unwrap();
        let hints = hints(&conn, FileKind::Image, 5).unwrap();
        assert_eq!(hints.examples.len(), 1);
        assert_eq!(hints.examples[0].category, "Nature");
        let first = stats(&conn).unwrap();
        assert_eq!(first.decisions, 1);
        assert_eq!(first.undoable, 1);
        assert!(latest_batch(&conn).unwrap().is_some());
        mark_undone(&conn, "b1").unwrap();
        assert!(latest_batch(&conn).unwrap().is_none());
        assert_eq!(stats(&conn).unwrap().decisions, 0);
        assert_eq!(stats(&conn).unwrap().undoable, 0);
    }

    #[test]
    fn cache_respects_provider_signature() {
        let conn = open(Path::new(":memory:")).unwrap();
        let analysis = Analysis {
            title: "Clouds".into(),
            stem: "clouds".into(),
            category: "Nature".into(),
            description: "Clouds".into(),
            confidence: 0.9,
            tags: vec![],
            engine: "ollama".into(),
            model: "llava".into(),
            needs_review: false,
            warning: None,
            cached: false,
        };
        cache_put(&conn, "k", "sig-a", &analysis).unwrap();
        assert!(cache_get(&conn, "k", "sig-a").unwrap().unwrap().cached);
        assert!(cache_get(&conn, "k", "sig-b").unwrap().is_none());
    }
}
