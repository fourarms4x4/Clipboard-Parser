use std::path::Path;
use std::sync::mpsc::SyncSender;

use crate::WorkItem;

pub fn handle_menu_event(
    event: &muda::MenuEvent,
    ids: &super::MenuIds,
    work_tx: &SyncSender<WorkItem>,
    db_dir: &Path,
) {
    if event.id() == &ids.send_jd {
        let _ = work_tx.try_send(WorkItem::SendToJD);
    } else if event.id() == &ids.export_all {
        let _ = work_tx.try_send(WorkItem::ExportAll);
    } else if event.id() == &ids.open_folder {
        open::that(db_dir).ok();
    } else if event.id() == &ids.quit {
        unsafe { windows::Win32::UI::WindowsAndMessaging::PostQuitMessage(0) };
    }
}
