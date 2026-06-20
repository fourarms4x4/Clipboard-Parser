#![allow(dead_code)]
use anyhow::Result;
use rusqlite::{params, Connection};

#[derive(Debug)]
pub struct NewItem {
    pub winrt_id: Option<String>,
    pub captured_at: i64,
    pub kind: String,
    pub content_hash: String,
    pub text_content: Option<String>,
    pub blob_path: Option<String>,
}

#[derive(Debug)]
pub struct StoredItem {
    pub id: i64,
    pub captured_at: i64,
    pub kind: String,
    pub text_content: Option<String>,
    pub blob_path: Option<String>,
    pub sent_to_jd: bool,
}

pub fn insert(conn: &Connection, item: &NewItem) -> Result<bool> {
    let rows = conn.execute(
        "INSERT OR IGNORE INTO clipboard_items
         (winrt_id, captured_at, kind, content_hash, text_content, blob_path)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            item.winrt_id,
            item.captured_at,
            item.kind,
            item.content_hash,
            item.text_content,
            item.blob_path,
        ],
    )?;
    Ok(rows > 0)
}

pub fn count(conn: &Connection) -> Result<i64> {
    Ok(conn.query_row("SELECT COUNT(*) FROM clipboard_items", [], |r| r.get(0))?)
}

pub fn query_range(conn: &Connection, from: i64, to: i64) -> Result<Vec<StoredItem>> {
    let mut stmt = conn.prepare(
        "SELECT id, captured_at, kind, text_content, blob_path, sent_to_jd
         FROM clipboard_items WHERE captured_at BETWEEN ?1 AND ?2
         ORDER BY captured_at ASC",
    )?;
    let items = stmt.query_map(params![from, to], |r| {
        Ok(StoredItem {
            id: r.get(0)?,
            captured_at: r.get(1)?,
            kind: r.get(2)?,
            text_content: r.get(3)?,
            blob_path: r.get(4)?,
            sent_to_jd: r.get::<_, i32>(5)? != 0,
        })
    })?;
    Ok(items.filter_map(|r| r.ok()).collect())
}

pub fn pending_urls(conn: &Connection) -> Result<Vec<(i64, String)>> {
    let mut stmt = conn.prepare(
        "SELECT id, text_content FROM clipboard_items
         WHERE kind='url' AND sent_to_jd=0 AND text_content IS NOT NULL",
    )?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

pub fn mark_sent(conn: &Connection, ids: &[i64]) -> Result<()> {
    for id in ids {
        conn.execute("UPDATE clipboard_items SET sent_to_jd=1 WHERE id=?1", params![id])?;
    }
    Ok(())
}

pub fn mark_exported(conn: &Connection, id: i64, ts: i64) -> Result<()> {
    conn.execute(
        "UPDATE clipboard_items SET exported_at=?1 WHERE id=?2",
        params![ts, id],
    )?;
    Ok(())
}

pub fn known_winrt_ids(conn: &Connection) -> Result<std::collections::HashSet<String>> {
    let mut stmt = conn.prepare("SELECT winrt_id FROM clipboard_items WHERE winrt_id IS NOT NULL")?;
    let ids = stmt.query_map([], |r| r.get::<_, String>(0))?;
    Ok(ids.filter_map(|r| r.ok()).collect())
}
