pub mod menu_actions;

use anyhow::Result;
use muda::{Menu, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{TrayIcon, TrayIconBuilder};

pub struct AppTray {
    pub _icon: TrayIcon,
    pub menu_ids: MenuIds,
}

pub struct MenuIds {
    pub send_jd: MenuId,
    pub export_all: MenuId,
    pub open_folder: MenuId,
    pub quit: MenuId,
}

pub fn create_tray() -> Result<AppTray> {
    let send_jd = MenuItem::new("Send Pending URLs to JDownloader", true, None);
    let export_all = MenuItem::new("Export All URLs to File…", true, None);
    let open_folder = MenuItem::new("Open Database Folder", true, None);
    let quit = MenuItem::new("Quit", true, None);

    let menu_ids = MenuIds {
        send_jd: send_jd.id().clone(),
        export_all: export_all.id().clone(),
        open_folder: open_folder.id().clone(),
        quit: quit.id().clone(),
    };

    let menu = Menu::new();
    menu.append(&send_jd)?;
    menu.append(&export_all)?;
    menu.append(&PredefinedMenuItem::separator())?;
    menu.append(&open_folder)?;
    menu.append(&PredefinedMenuItem::separator())?;
    menu.append(&quit)?;

    let icon = create_icon()?;
    let tray_icon = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_icon(icon)
        .with_tooltip("Clipboard Parser")
        .build()?;

    Ok(AppTray {
        _icon: tray_icon,
        menu_ids,
    })
}

fn create_icon() -> Result<tray_icon::Icon> {
    const SIZE: u32 = 16;
    let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let border = x == 0 || y == 0 || x == SIZE - 1 || y == SIZE - 1;
            if border {
                rgba.extend_from_slice(&[0x2A, 0x7A, 0xB8, 0xFF]);
            } else {
                rgba.extend_from_slice(&[0x4A, 0x9E, 0xD6, 0xFF]);
            }
        }
    }
    Ok(tray_icon::Icon::from_rgba(rgba, SIZE, SIZE)?)
}
