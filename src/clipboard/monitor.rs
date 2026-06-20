use anyhow::{Context, Result};
use chrono::TimeZone;
use windows::ApplicationModel::DataTransfer::{
    Clipboard, ClipboardHistoryItemsResultStatus, StandardDataFormats,
};
use windows::Storage::Streams::{DataReader, IRandomAccessStream};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, RemoveClipboardFormatListener,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, WINDOW_EX_STYLE,
    WINDOW_STYLE, WNDCLASSW,
};
use windows::core::{Interface, PCWSTR};

use crate::clipboard::formats::{content_hash, content_hash_str, is_url, ClipboardKind};
use crate::clipboard::html_format::extract_fragment;
use crate::config::AppConfig;
use crate::db::store::{self, NewItem};
use rusqlite::Connection;
use std::path::Path;

pub const WM_CLIPBOARDUPDATE: u32 = 0x031D;

// HWND_MESSAGE pseudo-handle: parent for message-only windows
const HWND_MESSAGE: HWND = HWND(-3isize as *mut core::ffi::c_void);

pub fn create_clipboard_window() -> Result<HWND> {
    unsafe {
        let class_name: Vec<u16> = "ClipboardParserMsg\0".encode_utf16().collect();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(clipboard_wndproc),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(class_name.as_ptr()),
            PCWSTR::null(),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            None,
            None,
            None,
        )
        .context("CreateWindowExW failed")?;

        AddClipboardFormatListener(hwnd)?;
        Ok(hwnd)
    }
}

pub fn destroy_clipboard_window(hwnd: HWND) {
    unsafe {
        let _ = RemoveClipboardFormatListener(hwnd);
        let _ = DestroyWindow(hwnd);
    }
}

unsafe extern "system" fn clipboard_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_CLIPBOARDUPDATE {
        if let Some(tx) = crate::WORK_TX.get() {
            let _ = tx.try_send(crate::WorkItem::ProcessClipboard);
        }
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

pub fn process_clipboard_change(conn: &Connection, config: &AppConfig) -> Result<usize> {
    let result = Clipboard::GetHistoryItemsAsync()
        .context("GetHistoryItemsAsync")?
        .get()
        .context("clipboard history get")?;

    if result.Status()? != ClipboardHistoryItemsResultStatus::Success {
        return Ok(0);
    }

    let items = result.Items()?;
    let count = items.Size()? as u32;
    let known_ids = store::known_winrt_ids(conn)?;
    let mut inserted = 0;

    for i in 0..count {
        let item = items.GetAt(i)?;
        let winrt_id = item.Id()?.to_string();

        if known_ids.contains(&winrt_id) {
            continue;
        }

        let ts = item.Timestamp()?;
        let captured_at = winrt_time_to_unix(ts.UniversalTime);
        let content = item.Content()?;

        match extract_item(captured_at, &winrt_id, &content, &config.export_dir) {
            Ok(new_item) => match store::insert(conn, &new_item) {
                Ok(true) => inserted += 1,
                Ok(false) => {}
                Err(e) => tracing::warn!("DB insert error: {e}"),
            },
            Err(e) => tracing::warn!("Clipboard item {i} extract failed: {e}"),
        }
    }

    Ok(inserted)
}

fn extract_item(
    captured_at: i64,
    winrt_id: &str,
    content: &windows::ApplicationModel::DataTransfer::DataPackageView,
    export_dir: &Path,
) -> Result<NewItem> {
    // 1. Storage items (files / folders)
    if let Ok(fmt) = StandardDataFormats::StorageItems() {
        if content.Contains(&fmt).unwrap_or(false) {
            if let Ok(op) = content.GetStorageItemsAsync() {
                if let Ok(items) = op.get() {
                    let mut paths = Vec::new();
                    for i in 0..items.Size().unwrap_or(0) {
                        if let Ok(item) = items.GetAt(i) {
                            if let Ok(path) = item.Path() {
                                paths.push(path.to_string());
                            }
                        }
                    }
                    if !paths.is_empty() {
                        let text = paths.join("\n");
                        let hash = content_hash_str(&text);
                        return Ok(NewItem {
                            winrt_id: Some(winrt_id.to_string()),
                            captured_at,
                            kind: ClipboardKind::Files.as_str().to_string(),
                            content_hash: hash,
                            text_content: Some(text),
                            blob_path: None,
                        });
                    }
                }
            }
        }
    }

    // 2. Bitmap (image)
    if let Ok(fmt) = StandardDataFormats::Bitmap() {
        if content.Contains(&fmt).unwrap_or(false) {
            if let Ok(op) = content.GetBitmapAsync() {
                if let Ok(stream_ref) = op.get() {
                    if let Ok(open_op) = stream_ref.OpenReadAsync() {
                        if let Ok(stream_wct) = open_op.get() {
                            if let Ok(stream) = stream_wct.cast::<IRandomAccessStream>() {
                                if let Ok(bytes) = read_stream_bytes(&stream) {
                                    let hash = content_hash(&bytes);
                                    let hash8 = &hash[..8];
                                    let ts_str = unix_to_ts_str(captured_at);
                                    let rel = format!("image/{ts_str}_{hash8}.png");
                                    let full = export_dir.join(&rel);
                                    if let Some(p) = full.parent() {
                                        std::fs::create_dir_all(p).ok();
                                    }
                                    match image::load_from_memory(&bytes) {
                                        Ok(img) => {
                                            if img
                                                .save_with_format(
                                                    &full,
                                                    image::ImageFormat::Png,
                                                )
                                                .is_ok()
                                            {
                                                return Ok(NewItem {
                                                    winrt_id: Some(winrt_id.to_string()),
                                                    captured_at,
                                                    kind: ClipboardKind::Image
                                                        .as_str()
                                                        .to_string(),
                                                    content_hash: hash,
                                                    text_content: None,
                                                    blob_path: Some(rel),
                                                });
                                            }
                                        }
                                        Err(e) => tracing::warn!("Image decode failed: {e}"),
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // 3. HTML
    if let Ok(fmt) = StandardDataFormats::Html() {
        if content.Contains(&fmt).unwrap_or(false) {
            if let Ok(op) = content.GetHtmlFormatAsync() {
                if let Ok(hstr) = op.get() {
                    let cf_html = hstr.to_string();
                    let fragment = extract_fragment(&cf_html).to_string();
                    let hash = content_hash_str(&fragment);
                    return Ok(NewItem {
                        winrt_id: Some(winrt_id.to_string()),
                        captured_at,
                        kind: ClipboardKind::Html.as_str().to_string(),
                        content_hash: hash,
                        text_content: Some(fragment),
                        blob_path: None,
                    });
                }
            }
        }
    }

    // 4. URI / WebLink
    if let Ok(fmt) = StandardDataFormats::WebLink() {
        if content.Contains(&fmt).unwrap_or(false) {
            if let Ok(op) = content.GetWebLinkAsync() {
                if let Ok(uri) = op.get() {
                    if let Ok(abs) = uri.AbsoluteUri() {
                        let url = abs.to_string();
                        let hash = content_hash_str(&url);
                        return Ok(NewItem {
                            winrt_id: Some(winrt_id.to_string()),
                            captured_at,
                            kind: ClipboardKind::Url.as_str().to_string(),
                            content_hash: hash,
                            text_content: Some(url),
                            blob_path: None,
                        });
                    }
                }
            }
        }
    }

    // 5. Plain text (may be a URL)
    if let Ok(fmt) = StandardDataFormats::Text() {
        if content.Contains(&fmt).unwrap_or(false) {
            if let Ok(op) = content.GetTextAsync() {
                if let Ok(hstr) = op.get() {
                    let text = hstr.to_string();
                    let kind = if is_url(&text) {
                        ClipboardKind::Url
                    } else {
                        ClipboardKind::Text
                    };
                    let hash = content_hash_str(&text);
                    return Ok(NewItem {
                        winrt_id: Some(winrt_id.to_string()),
                        captured_at,
                        kind: kind.as_str().to_string(),
                        content_hash: hash,
                        text_content: Some(text),
                        blob_path: None,
                    });
                }
            }
        }
    }

    anyhow::bail!("No supported format in clipboard item")
}

fn read_stream_bytes(stream: &IRandomAccessStream) -> Result<Vec<u8>> {
    let size = stream.Size()? as u32;
    if size == 0 {
        return Ok(vec![]);
    }
    let input_stream = stream.GetInputStreamAt(0)?;
    let reader = DataReader::CreateDataReader(&input_stream)?;
    reader.LoadAsync(size)?.get()?;
    let mut bytes = vec![0u8; size as usize];
    reader.ReadBytes(&mut bytes)?;
    Ok(bytes)
}

fn winrt_time_to_unix(universal_time: i64) -> i64 {
    const WINDOWS_TO_UNIX_EPOCH: i64 = 11_644_473_600;
    universal_time / 10_000_000 - WINDOWS_TO_UNIX_EPOCH
}

pub fn unix_to_ts_str(unix_secs: i64) -> String {
    chrono::Utc
        .timestamp_opt(unix_secs, 0)
        .single()
        .unwrap_or_else(chrono::Utc::now)
        .format("%Y%m%d-%H%M%S")
        .to_string()
}
