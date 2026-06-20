#![allow(dead_code)]
use anyhow::Result;
use rusqlite::Connection;
use std::path::Path;

use crate::clipboard::monitor::unix_to_ts_str;
use crate::db::store::{self, StoredItem};

pub fn export_range(conn: &Connection, from: i64, to: i64, dir: &Path) -> Result<usize> {
    let items = store::query_range(conn, from, to)?;
    let mut count = 0;
    let now = chrono::Utc::now().timestamp();

    for item in &items {
        if let Err(e) = write_item(item, dir) {
            tracing::warn!("Export failed for item {}: {e}", item.id);
            continue;
        }
        store::mark_exported(conn, item.id, now)?;
        count += 1;
    }
    Ok(count)
}

fn write_item(item: &StoredItem, base: &Path) -> Result<()> {
    match item.kind.as_str() {
        "image" => {
            // Image was already written to blob_path during capture; just note it's exported.
        }
        _ => {
            let Some(text) = &item.text_content else {
                return Ok(());
            };
            let ts = unix_to_ts_str(item.captured_at);
            let hash8 = item_hash8(text);
            let ext = match item.kind.as_str() {
                "html" => "html",
                _ => "txt",
            };
            let subdir = base.join(&item.kind);
            std::fs::create_dir_all(&subdir)?;
            let path = subdir.join(format!("{ts}_{hash8}.{ext}"));
            std::fs::write(&path, text.as_bytes())?;
        }
    }
    Ok(())
}

fn item_hash8(s: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(s.as_bytes());
    hex::encode(&h.finalize()[..4])
}

pub fn export_urls_to_file(conn: &Connection, path: &Path) -> Result<usize> {
    let items = store::query_range(conn, 0, i64::MAX)?;
    let urls: Vec<&str> = items
        .iter()
        .filter(|i| i.kind == "url")
        .filter_map(|i| i.text_content.as_deref())
        .collect();
    let count = urls.len();
    std::fs::write(path, urls.join("\n"))?;
    Ok(count)
}
