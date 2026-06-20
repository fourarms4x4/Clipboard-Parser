use anyhow::Result;
use rusqlite::Connection;

pub fn open_and_migrate(path: &std::path::Path) -> Result<Connection> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let conn = Connection::open(path)?;
    conn.execute_batch("PRAGMA journal_mode=WAL;")?;
    migrate(&conn)?;
    Ok(conn)
}

fn migrate(conn: &Connection) -> Result<()> {
    conn.execute_batch("
        CREATE TABLE IF NOT EXISTS clipboard_items (
            id            INTEGER PRIMARY KEY AUTOINCREMENT,
            winrt_id      TEXT    UNIQUE,
            captured_at   INTEGER NOT NULL,
            kind          TEXT    NOT NULL,
            content_hash  TEXT    NOT NULL UNIQUE,
            text_content  TEXT,
            blob_path     TEXT,
            sent_to_jd    INTEGER NOT NULL DEFAULT 0,
            exported_at   INTEGER
        );
        CREATE INDEX IF NOT EXISTS idx_captured_at ON clipboard_items(captured_at);
        CREATE INDEX IF NOT EXISTS idx_kind        ON clipboard_items(kind);
        CREATE INDEX IF NOT EXISTS idx_sent_to_jd  ON clipboard_items(sent_to_jd) WHERE kind='url';
    ")?;
    Ok(())
}
