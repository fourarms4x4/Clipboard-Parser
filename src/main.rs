#![windows_subsystem = "windows"]

mod clipboard;
mod config;
mod db;
mod export;
mod jdownloader;
mod tray;

use std::sync::{mpsc, OnceLock};
use windows::Win32::System::Com::{
    CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_MULTITHREADED,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, TranslateMessage, WM_QUIT,
};

pub static WORK_TX: OnceLock<mpsc::SyncSender<WorkItem>> = OnceLock::new();

pub enum WorkItem {
    ProcessClipboard,
    SendToJD,
    ExportAll,
    Quit,
}

fn main() -> anyhow::Result<()> {
    let log_path = dirs::data_local_dir()
        .unwrap_or_default()
        .join("clipboard-parser")
        .join("clipboard-parser.log");
    std::fs::create_dir_all(log_path.parent().unwrap()).ok();

    tracing_subscriber::fmt()
        .with_writer(move || {
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&log_path)
                .expect("open log file")
        })
        .init();

    // STA required for Win32 tray / clipboard window
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };

    let config = config::AppConfig::load();

    let (tx, rx) = mpsc::sync_channel::<WorkItem>(64);
    WORK_TX.set(tx.clone()).expect("WORK_TX already set");

    // Background MTA thread: all WinRT + DB + HTTP work
    let config_bg = config.clone();
    std::thread::spawn(move || background_worker(rx, config_bg));

    // Clipboard change notification window (must be on this STA thread)
    let hwnd = clipboard::monitor::create_clipboard_window()?;

    // System tray (must be on this STA thread)
    let app_tray = tray::create_tray()?;

    // Trigger initial history import
    tx.try_send(WorkItem::ProcessClipboard).ok();

    let db_dir = config
        .db_path
        .parent()
        .unwrap_or(std::path::Path::new("."))
        .to_path_buf();

    // Win32 message loop — PeekMessage so we can drain tray/menu channels
    loop {
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    tx.send(WorkItem::Quit).ok();
                    clipboard::monitor::destroy_clipboard_window(hwnd);
                    CoUninitialize();
                    return Ok(());
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        while tray_icon::TrayIconEvent::receiver().try_recv().is_ok() {}

        while let Ok(event) = muda::MenuEvent::receiver().try_recv() {
            tray::menu_actions::handle_menu_event(&event, &app_tray.menu_ids, &tx, &db_dir);
        }

        std::thread::sleep(std::time::Duration::from_millis(16));
    }
}

fn background_worker(rx: mpsc::Receiver<WorkItem>, config: config::AppConfig) {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };

    let conn = match db::schema::open_and_migrate(&config.db_path) {
        Ok(c) => c,
        Err(e) => {
            tracing::error!("Failed to open DB: {e}");
            return;
        }
    };

    match clipboard::monitor::process_clipboard_change(&conn, &config) {
        Ok(n) => tracing::info!("Initial dump: {n} new items"),
        Err(e) => tracing::error!("Initial dump error: {e}"),
    }

    for item in rx {
        match item {
            WorkItem::ProcessClipboard => {
                match clipboard::monitor::process_clipboard_change(&conn, &config) {
                    Ok(0) => {}
                    Ok(n) => tracing::info!("Captured {n} new items"),
                    Err(e) => tracing::error!("Clipboard error: {e}"),
                }
            }
            WorkItem::SendToJD => {
                match db::store::pending_urls(&conn) {
                    Ok(urls) if !urls.is_empty() => {
                        let ids: Vec<i64> = urls.iter().map(|(id, _)| *id).collect();
                        let url_strs: Vec<String> =
                            urls.into_iter().map(|(_, url)| url).collect();
                        match jdownloader::client::send_urls(&config.jd_api_url, &url_strs) {
                            Ok(()) => {
                                db::store::mark_sent(&conn, &ids).ok();
                                tracing::info!("Sent {} URLs to JDownloader", ids.len());
                            }
                            Err(e) => tracing::error!("JDownloader error: {e}"),
                        }
                    }
                    _ => {}
                }
            }
            WorkItem::ExportAll => {
                let ts = chrono::Utc::now().format("%Y%m%d-%H%M%S").to_string();
                let out_file = config.export_dir.join(format!("urls_{ts}.txt"));
                std::fs::create_dir_all(&config.export_dir).ok();
                match export::writer::export_urls_to_file(&conn, &out_file) {
                    Ok(n) => {
                        tracing::info!("Exported {n} URLs to {}", out_file.display());
                        open::that(&config.export_dir).ok();
                    }
                    Err(e) => tracing::error!("Export error: {e}"),
                }
            }
            WorkItem::Quit => break,
        }
    }

    unsafe { CoUninitialize() };
}
