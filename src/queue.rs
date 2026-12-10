use anyhow::{Context, Result};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::Path;
use uuid::Uuid;

use crate::title::MediaItem;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueuedScrobble {
    pub id: String,
    pub media: MediaItem,
    pub progress_percent: f64,
    pub duration_seconds: Option<f64>,
    pub position_seconds: f64,
}

pub struct ScrobbleQueue {
    connection: Connection,
}

impl ScrobbleQueue {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() { std::fs::create_dir_all(parent)?; }
        let connection = Connection::open(path).with_context(|| format!("Opening queue database {}", path.display()))?;
        connection.execute_batch(
            "PRAGMA journal_mode=WAL;
             PRAGMA foreign_keys=ON;
             CREATE TABLE IF NOT EXISTS scrobbles (
                id TEXT PRIMARY KEY,
                payload TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'pending',
                attempts INTEGER NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL DEFAULT (unixepoch()),
                last_error TEXT
             );
             CREATE INDEX IF NOT EXISTS idx_scrobbles_pending ON scrobbles(status, created_at);"
        )?;
        Ok(Self { connection })
    }

    pub fn enqueue(&mut self, mut item: QueuedScrobble) -> Result<()> {
        if item.id.is_empty() { item.id = Uuid::new_v4().to_string(); }
        let payload = serde_json::to_string(&item)?;
        self.connection.execute(
            "INSERT INTO scrobbles(id, payload) VALUES (?1, ?2)",
            params![item.id, payload],
        )?;
        Ok(())
    }

    pub fn pending(&self, limit: usize) -> Result<Vec<QueuedScrobble>> {
        let mut statement = self.connection.prepare(
            "SELECT payload FROM scrobbles WHERE status='pending' ORDER BY created_at LIMIT ?1"
        )?;
        let rows = statement.query_map([limit as i64], |row| row.get::<_, String>(0))?;
        let mut items = Vec::new();
        for row in rows { items.push(serde_json::from_str(&row?)?); }
        Ok(items)
    }

    pub fn mark_sent(&self, id: &str) -> Result<()> {
        self.connection.execute("UPDATE scrobbles SET status='sent', last_error=NULL WHERE id=?1", [id])?;
        Ok(())
    }

    pub fn mark_failed(&self, id: &str, error: &str) -> Result<()> {
        self.connection.execute(
            "UPDATE scrobbles SET attempts=attempts+1, last_error=?2 WHERE id=?1",
            params![id, error.chars().take(1000).collect::<String>()],
        )?;
        Ok(())
    }

    pub fn pending_count(&self) -> Result<u64> {
        Ok(self.connection.query_row("SELECT COUNT(*) FROM scrobbles WHERE status='pending'", [], |r| r.get(0))?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persists_pending_items() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("queue.sqlite3");
        let mut queue = ScrobbleQueue::open(&path).unwrap();
        let item = QueuedScrobble {
            id: String::new(),
            media: MediaItem { title: "Arrival".into(), year: Some(2016), media_type: "movie".into(), player: "mpv".into(), track_id: None },
            progress_percent: 42.0,
            duration_seconds: Some(116.0),
            position_seconds: 48.72,
        };
        queue.enqueue(item).unwrap();
        assert_eq!(queue.pending_count().unwrap(), 1);
        assert_eq!(queue.pending(10).unwrap()[0].media.title, "Arrival");
    }
}
