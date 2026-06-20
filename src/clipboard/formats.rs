#![allow(dead_code)]
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, PartialEq)]
pub enum ClipboardKind {
    Text,
    Url,
    Html,
    Image,
    Files,
}

impl ClipboardKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            ClipboardKind::Text => "text",
            ClipboardKind::Url => "url",
            ClipboardKind::Html => "html",
            ClipboardKind::Image => "image",
            ClipboardKind::Files => "files",
        }
    }

    pub fn extension(&self) -> &'static str {
        match self {
            ClipboardKind::Text | ClipboardKind::Url => "txt",
            ClipboardKind::Html => "html",
            ClipboardKind::Image => "png",
            ClipboardKind::Files => "txt",
        }
    }
}

pub fn content_hash(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hex::encode(hasher.finalize())
}

pub fn content_hash_str(s: &str) -> String {
    content_hash(s.as_bytes())
}

pub fn is_url(s: &str) -> bool {
    let s = s.trim();
    s.starts_with("http://") || s.starts_with("https://")
}
