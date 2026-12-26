use crate::egui;
use std::{
    collections::HashMap,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Graphics::Gdi::*,
    UI::{Shell::*, WindowsAndMessaging::*},
};
fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}
pub fn open_folder(path: &Path) {
    if !path.is_dir() {
        return;
    }
    unsafe {
        ShellExecuteW(
            null_mut(),
            windows_sys::w!("explore"),
            wide(path).as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        );
    }
}
fn executable(name: &str) -> Option<PathBuf> {
    let exe = match name.to_lowercase().as_str() {
        "chrome" => "Google/Chrome/Application/chrome.exe",
        "brave" => "BraveSoftware/Brave-Browser/Application/brave.exe",
        "firefox" => "Mozilla Firefox/firefox.exe",
        "edge" => "Microsoft/Edge/Application/msedge.exe",
        "vs code" => "Programs/Microsoft VS Code/Code.exe",
        "android studio" => "Android/Android Studio/bin/studio64.exe",
        "steam" => "Steam/steam.exe",
        "cursor" => "Programs/cursor/Cursor.exe",
        "windows" => "explorer.exe",
        "spotify" => "Spotify/Spotify.exe",
        _ => {
            if name.is_empty()
                || !name
                    .chars()
                    .all(|c| c.is_alphanumeric() || " _-".contains(c))
            {
                return None;
            }
            return [
                "LOCALAPPDATA",
                "ProgramFiles",
                "ProgramFiles(x86)",
                "APPDATA",
            ]
            .iter()
            .filter_map(std::env::var_os)
            .map(|root| PathBuf::from(root).join(name).join(format!("{name}.exe")))
            .find(|p| p.is_file());
        }
    };
    [
        "ProgramFiles",
        "ProgramFiles(x86)",
        "LOCALAPPDATA",
        "APPDATA",
        "WINDIR",
    ]
    .iter()
    .filter_map(std::env::var_os)
    .map(|root| PathBuf::from(root).join(exe))
    .find(|p| p.is_file())
}
fn bitmap(path: &Path) -> Option<egui::ColorImage> {
    // Draw the icon into an owned 32-bit top-down DIB, then release every GDI object.
    unsafe {
        let mut info = SHFILEINFOW::default();
        if SHGetFileInfoW(
            wide(path).as_ptr(),
            0,
            &mut info,
            std::mem::size_of_val(&info) as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        ) == 0
        {
            return None;
        }
        let dc = CreateCompatibleDC(null_mut());
        let mut bytes = null_mut();
        let header = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: 32,
            biHeight: -32,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        };
        let dib = CreateDIBSection(
            dc,
            &BITMAPINFO {
                bmiHeader: header,
                ..Default::default()
            },
            DIB_RGB_COLORS,
            &mut bytes,
            null_mut(),
            0,
        );
        let mut image = None;
        if !dc.is_null() && !dib.is_null() && !bytes.is_null() {
            let prev = SelectObject(dc, dib);
            std::ptr::write_bytes(bytes.cast::<u8>(), 0, 4096);
            if DrawIconEx(dc, 0, 0, info.hIcon, 32, 32, 0, null_mut(), DI_NORMAL) != 0 {
                GdiFlush();
                let bgra = std::slice::from_raw_parts_mut(bytes.cast::<u8>(), 4096);
                for pixel in bgra.as_chunks_mut::<4>().0 {
                    pixel.swap(0, 2);
                }
                if bgra.as_chunks::<4>().0.iter().any(|c| c[3] != 0) {
                    image = Some(egui::ColorImage::from_rgba_premultiplied([32, 32], bgra));
                }
            }
            SelectObject(dc, prev);
        }
        if !dib.is_null() {
            DeleteObject(dib);
        }
        if !dc.is_null() {
            DeleteDC(dc);
        }
        DestroyIcon(info.hIcon);
        image
    }
}
#[derive(Default)]
pub struct Icons(HashMap<String, Option<egui::TextureHandle>>);
impl Icons {
    pub fn paint(&mut self, ui: &mut egui::Ui, name: &str) {
        let icon = self.0.entry(name.to_owned()).or_insert_with(|| {
            executable(name).and_then(|p| bitmap(&p)).map(|im| {
                ui.ctx()
                    .load_texture(name, im, egui::TextureOptions::LINEAR)
            })
        });
        if let Some(tex) = icon {
            ui.image((tex.id(), egui::vec2(28., 28.)));
        } else {
            let (r, _) = ui.allocate_exact_size(egui::vec2(28., 28.), egui::Sense::hover());
            let p = ui.painter();
            p.circle_filled(r.center(), 14., egui::Color32::from_rgb(46, 52, 78));
            p.text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                name.chars()
                    .next()
                    .unwrap_or('?')
                    .to_uppercase()
                    .to_string(),
                egui::FontId::proportional(16.),
                crate::ui::CYAN,
            );
        }
    }
}
