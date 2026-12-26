//! Notification area integration. The eframe window and the subclass callback
//! run on the same UI thread. Never hold a borrow across a nested menu loop.
use super::Scope;
use std::sync::atomic::{AtomicPtr, Ordering};
static HANDLE: AtomicPtr<std::ffi::c_void> = AtomicPtr::new(std::ptr::null_mut());
#[derive(PartialEq, Clone, Copy)]
enum Startup {
    Normal,
    Waiting,
    Open,
    Exit,
}
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{cell::Cell, ptr::null};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::{Shell::*, WindowsAndMessaging::*},
};
const ICON_ID: u32 = 1;
const CALLBACK: u32 = WM_APP + 0x371;
const SETTLE: usize = 0x43ac;
const HIDE: u32 = WM_APP + 0x372;
const SHOW: u32 = 0x4701;
const EXIT: u32 = 0x4702;
const FIRST_SCAN: u32 = 0x4710;

thread_local! {
    static MENU_SCOPES:Cell<Vec<Scope>>=const{Cell::new(Vec::new())};
    static REQUEST:Cell<Option<Scope>>=const{Cell::new(None)};
    static ENABLED:Cell<bool>=const{Cell::new(true)};
    static PAINTS_LEFT: Cell<u8> = const { Cell::new(0) };
    static STARTUP:Cell<Startup>=const{Cell::new(Startup::Normal)};
    static REGISTERED:Cell<bool>=const{Cell::new(false)};
}

// A native tray host needs neither OpenGL nor egui until a menu action opens the app.
pub fn wait_for_open(app: &mut crate::App) -> bool {
    unsafe {
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            windows_sys::w!("STATIC"),
            windows_sys::w!("CacheVoid"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        if hwnd.is_null() {
            return true;
        }
        attach(hwnd);
        if !REGISTERED.get() {
            DestroyWindow(hwnd);
            return true;
        }
        STARTUP.set(Startup::Waiting);
        app.guard.configure(&app.prefs);
        let mut msg = MSG::default();
        while STARTUP.get() == Startup::Waiting {
            let result = GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0);
            if result <= 0 {
                STARTUP.set(if result == 0 {
                    Startup::Exit
                } else {
                    Startup::Open
                });
                break;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let open = STARTUP.replace(Startup::Normal) == Startup::Open;
        DestroyWindow(hwnd);
        open
    }
}
pub fn take_request(allow: bool) -> Option<Scope> {
    ENABLED.set(allow);
    REQUEST.take().filter(|_| allow)
}

pub fn install(cc: &eframe::CreationContext<'_>) {
    let Ok(handle) = cc.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(window) = handle.as_raw() else {
        return;
    };
    let hwnd = window.hwnd.get() as HWND;
    attach(hwnd);
}
fn attach(hwnd: HWND) {
    HANDLE.store(hwnd, Ordering::Release);
    // The handle comes from the live eframe window on this thread.
    unsafe {
        let restart = RegisterWindowMessageW(windows_sys::w!("TaskbarCreated"));
        if SetWindowSubclass(hwnd, Some(callback), ICON_ID as usize, restart as usize) != 0 {
            REGISTERED.set(notify(hwnd, NIM_ADD));
        }
    }
}

fn notify(hwnd: HWND, operation: NOTIFY_ICON_MESSAGE) -> bool {
    let mut tip = [0; 128];
    for (dst, src) in tip.iter_mut().zip("CacheVoid".encode_utf16()) {
        *dst = src;
    }
    // Resource 1 is embedded by build.rs. LoadIconW returns a shared icon.
    unsafe {
        let icon = LoadIconW(GetModuleHandleW(null()), ICON_ID as usize as *const u16);
        if icon.is_null() && operation == NIM_ADD {
            return false;
        }
        let data = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: ICON_ID,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: CALLBACK,
            hIcon: icon,
            szTip: tip,
            ..Default::default()
        };
        Shell_NotifyIconW(operation, &data) != 0
    }
}

fn show(hwnd: HWND) {
    if STARTUP.get() == Startup::Waiting {
        STARTUP.set(Startup::Open);
        unsafe {
            PostMessageW(hwnd, WM_NULL, 0, 0);
        }
        return;
    }
    // Restore a minimized window while preserving maximized state.
    unsafe {
        KillTimer(hwnd, SETTLE);
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        } else if IsWindowVisible(hwnd) == 0 {
            ShowWindow(hwnd, SW_SHOW);
        }
        SetForegroundWindow(hwnd);
        PostMessageW(hwnd, WM_PAINT, 0, 0);
    }
}

fn scopes() -> Vec<Scope> {
    let mut items = vec![Scope::Home, Scope::Quick, Scope::All];
    items.extend(
        super::cache::disks()
            .unwrap_or_default()
            .into_iter()
            .map(Scope::Disk),
    );
    items.extend([Scope::Temp, Scope::Browser, Scope::Dev]);
    items
}

fn popup(hwnd: HWND, compact: bool) {
    let items = if compact {
        vec![Scope::Quick]
    } else {
        scopes()
    };
    let scan_flags = if ENABLED.get() { MF_STRING } else { MF_GRAYED };
    // TrackPopupMenu runs synchronously. Windows copies each UTF-16 label.
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        AppendMenuW(
            menu,
            MF_STRING,
            SHOW as usize,
            crate::l10n::t("Abrir CacheVoid")
                .encode_utf16()
                .chain([0])
                .collect::<Vec<_>>()
                .as_ptr(),
        );
        SetMenuDefaultItem(menu, SHOW, 0);
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        for (i, scope) in items.iter().enumerate() {
            if *scope == Scope::Temp {
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
            }
            let title: Vec<u16> = scope.title().encode_utf16().chain([0]).collect();
            AppendMenuW(menu, scan_flags, FIRST_SCAN as usize + i, title.as_ptr());
        }
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(
            menu,
            MF_STRING,
            EXIT as usize,
            crate::l10n::t("Sair do CacheVoid")
                .encode_utf16()
                .chain([0])
                .collect::<Vec<_>>()
                .as_ptr(),
        );
        let mut point = POINT::default();
        GetCursorPos(&mut point);
        SetForegroundWindow(hwnd);
        MENU_SCOPES.set(items);
        TrackPopupMenu(menu, TPM_RIGHTBUTTON, point.x, point.y, 0, hwnd, null());
        DestroyMenu(menu);
        PostMessageW(hwnd, WM_NULL, 0, 0);
    }
}

unsafe extern "system" fn callback(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    restart: usize,
) -> LRESULT {
    // Windows invokes this subclass on the window's owning thread. Forward all
    // standard window messages so winit keeps its normal lifecycle.
    unsafe {
        match msg {
            WM_CLOSE | WM_ENDSESSION
                if STARTUP.get() == Startup::Waiting && (msg == WM_CLOSE || w != 0) =>
            {
                STARTUP.set(Startup::Exit);
                PostMessageW(hwnd, WM_NULL, 0, 0);
                return 0;
            }
            WM_COMMAND if l == 0 && w == EXIT as usize => {
                if STARTUP.get() == Startup::Waiting {
                    PostMessageW(hwnd, WM_CLOSE, 0, 0);
                    return 0;
                }
                if IsWindowVisible(hwnd) == 0 {
                    show(hwnd);
                }
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
                return 0;
            }
            WM_COMMAND if l == 0 && w == SHOW as usize => {
                show(hwnd);
                return 0;
            }
            WM_COMMAND
                if l == 0 && (FIRST_SCAN as usize..FIRST_SCAN as usize + 32).contains(&w) =>
            {
                let scopes = MENU_SCOPES.take();
                if ENABLED.get()
                    && let Some(target) = scopes.get(w - FIRST_SCAN as usize)
                {
                    REQUEST.set(Some(target.clone()));
                    show(hwnd);
                }
                return 0;
            }
            CALLBACK if w == ICON_ID as usize => {
                match l as u32 {
                    NIN_BALLOONUSERCLICK => {
                        REQUEST.set(Some(Scope::Quick));
                        show(hwnd);
                    }
                    WM_LBUTTONUP => popup(hwnd, true),
                    WM_RBUTTONUP | WM_CONTEXTMENU => popup(hwnd, false),
                    _ => {}
                }
                return 0;
            }
            WM_SIZE if w == SIZE_MINIMIZED as usize && REGISTERED.get() => {
                PostMessageW(hwnd, HIDE, 0, 0);
            }
            HIDE => {
                if REGISTERED.get() && IsIconic(hwnd) != 0 {
                    ShowWindow(hwnd, SW_HIDE);
                    // Windows suppresses normal redraws after SW_HIDE. Drain
                    // deferred egui layout and animation passes so winit
                    // leaves Poll mode. Stop the timer once the queue settles.
                    settle(60);
                }
                return 0;
            }
            WM_TIMER if w == SETTLE => {
                let remaining = PAINTS_LEFT.get().saturating_sub(1);
                PAINTS_LEFT.set(remaining);
                if remaining == 0 || IsWindowVisible(hwnd) != 0 {
                    KillTimer(hwnd, SETTLE);
                }
                if IsWindowVisible(hwnd) == 0 {
                    PostMessageW(hwnd, WM_PAINT, 0, 0);
                }
                return 0;
            }
            WM_NCDESTROY => {
                HANDLE.store(std::ptr::null_mut(), Ordering::Release);
                notify(hwnd, NIM_DELETE);
                REGISTERED.set(false);
                RemoveWindowSubclass(hwnd, Some(callback), id);
            }
            _ if restart != 0 && msg as usize == restart => {
                REGISTERED.set(notify(hwnd, NIM_ADD));
                if !REGISTERED.get() && IsWindowVisible(hwnd) == 0 {
                    show(hwnd)
                }
            }
            _ => {}
        }
        DefSubclassProc(hwnd, msg, w, l)
    }
}

pub fn refresh_if_visible() {
    let hwnd = HANDLE.load(Ordering::Acquire);
    unsafe {
        if !hwnd.is_null() && IsWindowVisible(hwnd) != 0 {
            PostMessageW(hwnd, WM_PAINT, 0, 0);
        }
    }
}
pub fn alert(message: &str) {
    let hwnd = HANDLE.load(Ordering::Acquire);
    if hwnd.is_null() {
        return;
    }
    let mut title = [0; 64];
    let mut body = [0; 256];
    for (dst, c) in title.iter_mut().zip("CacheVoid Guard".encode_utf16()) {
        *dst = c
    }
    for (dst, c) in body.iter_mut().take(255).zip(message.encode_utf16()) {
        *dst = c
    }
    let data = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: ICON_ID,
        uFlags: NIF_INFO,
        szInfoTitle: title,
        szInfo: body,
        dwInfoFlags: NIIF_INFO,
        ..Default::default()
    };
    unsafe {
        Shell_NotifyIconW(NIM_MODIFY, &data);
    }
}
#[test]
fn tray_request_is_consumed_once() {
    REQUEST.set(Some(Scope::Quick));
    assert!(matches!(take_request(true), Some(Scope::Quick)));
    assert!(take_request(true).is_none());
    REQUEST.set(Some(Scope::All));
    assert!(take_request(false).is_none());
    assert!(take_request(true).is_none());
}
pub fn settle(interval_ms: u32) {
    PAINTS_LEFT.set(4);
    unsafe {
        SetTimer(HANDLE.load(Ordering::Acquire), SETTLE, interval_ms, None);
    }
}
pub fn hidden() -> bool {
    let hwnd = HANDLE.load(Ordering::Acquire);
    !hwnd.is_null() && unsafe { IsIconic(hwnd) != 0 && IsWindowVisible(hwnd) == 0 }
}
