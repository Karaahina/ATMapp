// Etats de la fenetre overlay pilotes directement par Win32 : jamais d'activation (League garde le focus).
// Tauri/tao rappelle ShowWindow(SW_SHOW) a chaque changement de style, ce qui volerait le focus au jeu :
// ici on change les styles nous-memes, sans activer la fenetre (equivalent de showInactive d'Electron).
use std::sync::atomic::{AtomicIsize, Ordering};
use tauri::WebviewWindow;

static HWND: AtomicIsize = AtomicIsize::new(0);

#[cfg(windows)]
mod ffi {
    #[link(name = "user32")]
    extern "system" {
        pub fn ShowWindowAsync(h: isize, cmd: i32) -> i32;
        pub fn GetWindowLongPtrW(h: isize, idx: i32) -> isize;
        pub fn SetWindowLongPtrW(h: isize, idx: i32, v: isize) -> isize;
        pub fn SetWindowPos(h: isize, after: isize, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
    }
    pub const GWL_EXSTYLE: i32 = -20;
    pub const WS_EX_TRANSPARENT: isize = 0x20;
    pub const WS_EX_LAYERED: isize = 0x0008_0000;
    pub const WS_EX_NOACTIVATE: isize = 0x0800_0000;
    pub const SWP_NOSIZE: u32 = 0x1;
    pub const SWP_NOMOVE: u32 = 0x2;
    pub const SWP_NOZORDER: u32 = 0x4;
    pub const SWP_NOACTIVATE: u32 = 0x10;
    pub const SWP_FRAMECHANGED: u32 = 0x20;
    pub const SWP_ASYNCWINDOWPOS: u32 = 0x4000;
    pub const HWND_TOPMOST: isize = -1;
    pub const SW_HIDE: i32 = 0;
    pub const SW_SHOWNOACTIVATE: i32 = 4;
}

/// A appeler une fois, sur le fil principal, juste apres la creation de la fenetre.
pub fn init(w: &WebviewWindow) {
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(h) = w.window_handle() {
            if let RawWindowHandle::Win32(h) = h.as_raw() {
                HWND.store(h.hwnd.get(), Ordering::SeqCst);
            }
        }
    }
    let _ = w;
}

fn hwnd() -> isize {
    HWND.load(Ordering::SeqCst)
}

#[cfg(windows)]
fn set_ex(bits: isize, on: bool) {
    use ffi::*;
    let h = hwnd();
    if h == 0 {
        return;
    }
    unsafe {
        let cur = GetWindowLongPtrW(h, GWL_EXSTYLE);
        let new = if on { cur | bits } else { cur & !bits };
        if new != cur {
            SetWindowLongPtrW(h, GWL_EXSTYLE, new);
            SetWindowPos(
                h,
                0,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_ASYNCWINDOWPOS,
            );
        }
    }
}

/// La souris traverse la fenetre (mode jeu) ou non.
pub fn set_ignore(w: &WebviewWindow, on: bool) {
    #[cfg(windows)]
    if hwnd() != 0 {
        set_ex(ffi::WS_EX_TRANSPARENT | ffi::WS_EX_LAYERED, on);
        return;
    }
    let _ = w.set_ignore_cursor_events(on);
}

pub fn set_focusable(w: &WebviewWindow, on: bool) {
    #[cfg(windows)]
    if hwnd() != 0 {
        set_ex(ffi::WS_EX_NOACTIVATE, !on);
        return;
    }
    let _ = w.set_focusable(on);
}

/// Affiche sans activer (showInactive) ou masque.
pub fn set_shown(w: &WebviewWindow, show: bool) {
    #[cfg(windows)]
    if hwnd() != 0 {
        unsafe {
            ffi::ShowWindowAsync(hwnd(), if show { ffi::SW_SHOWNOACTIVATE } else { ffi::SW_HIDE });
        }
        return;
    }
    let _ = if show { w.show() } else { w.hide() };
}

/// League en sans bordure peut repasser devant : on remet l'overlay au premier plan.
pub fn top(w: &WebviewWindow) {
    #[cfg(windows)]
    if hwnd() != 0 {
        use ffi::*;
        unsafe {
            SetWindowPos(hwnd(), HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        }
        return;
    }
    let _ = w.set_always_on_top(true);
}
