use crate::{profiles, sound::PRESETS};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::sync::atomic::{AtomicBool, AtomicUsize};
use std::{
    ptr::null,
    sync::atomic::{AtomicU32, Ordering},
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};
static HIDDEN: AtomicBool = AtomicBool::new(false);
static WINDOW: AtomicUsize = AtomicUsize::new(0);
const CLOCK: usize = 0x35a0;
const TRAY: u32 = WM_APP + 0x3a4;
static BOOT: AtomicBool = AtomicBool::new(false);
const OPEN: u32 = WM_APP + 0x3a6;
const EXIT: u32 = WM_APP + 0x3a5;
static RESTART: AtomicU32 = AtomicU32::new(0);
static RESTORE: AtomicU32 = AtomicU32::new(0);
unsafe fn notify(h: HWND, op: u32) -> bool {
    let mut d: NOTIFYICONDATAW = std::mem::zeroed();
    d.cbSize = std::mem::size_of_val(&d) as u32;
    d.hWnd = h;
    d.uID = 101;
    d.uFlags = NIF_MESSAGE | NIF_TIP | NIF_ICON;
    d.uCallbackMessage = TRAY;
    d.hIcon = LoadImageW(
        GetModuleHandleW(null()),
        101usize as _,
        IMAGE_ICON,
        GetSystemMetrics(SM_CXSMICON),
        GetSystemMetrics(SM_CYSMICON),
        LR_SHARED,
    );
    if d.hIcon.is_null() && op != NIM_DELETE {
        return false;
    }
    for (p, c) in d
        .szTip
        .iter_mut()
        .zip(crate::lang::tr("Cloud III • Ses paneli").encode_utf16())
    {
        *p = c
    }
    Shell_NotifyIconW(op, &d) != 0
}
unsafe fn show(h: HWND) {
    if BOOT.load(Ordering::Relaxed) {
        PostMessageW(h, OPEN, 0, 0);
        return;
    }
    HIDDEN.store(false, Ordering::Relaxed);
    ShowWindow(
        h,
        if IsIconic(h) != 0 {
            SW_RESTORE
        } else {
            SW_SHOW
        },
    );
    SetForegroundWindow(h);
}
unsafe extern "system" fn callback(
    h: HWND,
    m: u32,
    w: WPARAM,
    l: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    if m != 0 && m == RESTORE.load(Ordering::Relaxed) {
        show(h);
        return 0;
    }
    if m != 0 && m == RESTART.load(Ordering::Relaxed) {
        if !notify(h, NIM_ADD) && !notify(h, NIM_MODIFY) {
            show(h);
        }
        return 0;
    }
    match m {
        WM_WINDOWPOSCHANGING if HIDDEN.load(Ordering::Relaxed) && l != 0 => {
            let pos = &mut *(l as *mut WINDOWPOS);
            pos.flags &= !SWP_SHOWWINDOW;
            pos.flags |= SWP_NOACTIVATE;
        }
        WM_HOTKEY if (901..=903).contains(&w) => {
            if w == 903 {
                profiles::bypass()
            } else {
                let n = PRESETS.len();
                profiles::select(
                    (profiles::current().unwrap_or(0) + if w == 901 { n - 1 } else { 1 }) % n,
                );
            }
            return 0;
        }
        WM_TIMER if w == CLOCK => {
            profiles::tick();
            return 0;
        }
        WM_ENDSESSION if w != 0 => {
            profiles::exit();
        }

        WM_CLOSE if !profiles::flag("exit-x") => {
            if notify(h, NIM_MODIFY) || notify(h, NIM_ADD) {
                HIDDEN.store(true, Ordering::Relaxed);
                ShowWindow(h, SW_HIDE);
                return 0;
            }
        }
        TRAY => {
            match l as u32 {
                WM_LBUTTONUP | WM_LBUTTONDBLCLK | NIN_SELECT => show(h),
                WM_RBUTTONUP | WM_CONTEXTMENU => {
                    let menu = CreatePopupMenu();
                    if !menu.is_null() {
                        AppendMenuW(menu, MF_STRING, 4, wide_label("Mini ses paneli").as_ptr());
                        AppendMenuW(
                            menu,
                            MF_STRING,
                            1,
                            wide_label("Cloud III panelini aç").as_ptr(),
                        );
                        AppendMenuW(menu, MF_SEPARATOR, 0, null());
                        let checked = |value: bool| if value { MF_CHECKED } else { MF_UNCHECKED };
                        let current = profiles::current();
                        for i in 0..PRESETS.len() {
                            if i == 7 {
                                AppendMenuW(menu, MF_SEPARATOR, 0, null());
                            }
                            let title: Vec<u16> = crate::lang::tr(profiles::label(i))
                                .encode_utf16()
                                .chain([0])
                                .collect();
                            AppendMenuW(
                                menu,
                                MF_STRING | checked(current == Some(i)),
                                10 + i,
                                title.as_ptr(),
                            );
                        }
                        AppendMenuW(menu, MF_SEPARATOR, 0, null());
                        AppendMenuW(
                            menu,
                            MF_STRING | checked(profiles::enabled()),
                            3,
                            wide_label("Otomatik oyun profilleri").as_ptr(),
                        );
                        AppendMenuW(menu, MF_STRING, 2, wide_label("Panelden çık").as_ptr());
                        let mut pos: POINT = std::mem::zeroed();
                        GetCursorPos(&mut pos);
                        SetForegroundWindow(h);
                        let choice = TrackPopupMenu(
                            menu,
                            TPM_RETURNCMD | TPM_RIGHTBUTTON,
                            pos.x,
                            pos.y,
                            0,
                            h,
                            null(),
                        );
                        DestroyMenu(menu);
                        PostMessageW(h, WM_NULL, 0, 0);
                        if (10..10 + PRESETS.len() as i32).contains(&choice) {
                            profiles::select((choice - 10) as usize)
                        } else if choice == 3 {
                            profiles::toggle()
                        } else if choice == 4 {
                            MINI.store(true, Ordering::Relaxed);
                            show(h)
                        } else if choice == 1 {
                            MINI.store(false, Ordering::Relaxed);
                            show(h)
                        } else if choice == 2 {
                            PostMessageW(h, EXIT, 0, 0);
                        }
                    }
                }
                _ => (),
            }
            return 0;
        }
        EXIT => {
            keys(false);
            KillTimer(h, CLOCK);
            profiles::exit();
            notify(h, NIM_DELETE);
            RemoveWindowSubclass(h, Some(callback), 101);
            show(h);
            PostMessageW(h, WM_CLOSE, 0, 0);
            return 0;
        }
        WM_NCDESTROY => {
            keys(false);
            KillTimer(h, CLOCK);
            profiles::exit();
            notify(h, NIM_DELETE);
            RemoveWindowSubclass(h, Some(callback), 101);
        }
        _ => (),
    }
    DefSubclassProc(h, m, w, l)
}
pub fn target(quit: bool, hidden: bool) -> bool {
    unsafe {
        let h = FindWindowW(null(), w!("CloudPanel • HyperX Cloud III"));
        if !h.is_null() && !GetPropW(h, w!("CloudIII_Tray_12")).is_null() {
            if hidden {
                return true;
            }
            PostMessageW(
                h,
                if quit {
                    EXIT
                } else {
                    RegisterWindowMessageW(w!("CloudIII.Restore.12"))
                },
                0,
                0,
            );
            return true;
        }
        false
    }
}
pub fn attach(hidden: bool, cc: &eframe::CreationContext<'_>) -> bool {
    let Ok(handle) = cc.window_handle() else {
        return false;
    };
    let RawWindowHandle::Win32(native) = handle.as_raw() else {
        return false;
    };
    let h = native.hwnd.get() as HWND;
    install(h, hidden)
}
fn install(h: HWND, hidden: bool) -> bool {
    unsafe {
        let dark = 1i32;
        windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
            h,
            20,
            (&dark as *const i32).cast(),
            4,
        );
        RESTART.store(
            RegisterWindowMessageW(w!("TaskbarCreated")),
            Ordering::Relaxed,
        );
        RESTORE.store(
            RegisterWindowMessageW(w!("CloudIII.Restore.12")),
            Ordering::Relaxed,
        );
        if SetWindowSubclass(h, Some(callback), 101, 0) == 0 {
            return false;
        }
        if !notify(h, NIM_ADD) {
            RemoveWindowSubclass(h, Some(callback), 101);
            return false;
        }
        SetPropW(h, w!("CloudIII_Tray_12"), 1usize as _);
        WINDOW.store(h as usize, Ordering::Relaxed);
        HIDDEN.store(hidden, Ordering::Relaxed);
        SetTimer(h, CLOCK, 1600, None);
        if profiles::flag("keys") && !keys(true) {
            balloon("Kısayol kullanımda. Kısayollar etkinleştirilemedi.");
        }
        if hidden {
            ShowWindow(h, SW_HIDE);
        }

        true
    }
}

pub fn balloon(msg: &str) {
    unsafe {
        let h = WINDOW.load(Ordering::Relaxed) as HWND;
        if h.is_null() {
            return;
        }
        let mut d: NOTIFYICONDATAW = std::mem::zeroed();
        d.cbSize = std::mem::size_of_val(&d) as u32;
        d.hWnd = h;
        d.uID = 101;
        d.uFlags = NIF_INFO;
        d.dwInfoFlags = NIIF_INFO | NIIF_NOSOUND;
        for (p, c) in d
            .szInfoTitle
            .iter_mut()
            .zip(crate::lang::tr("Cloud III • Ekolayzır").encode_utf16())
        {
            *p = c
        }
        for (p, c) in d
            .szInfo
            .iter_mut()
            .zip(crate::lang::msg(msg).encode_utf16().take(254))
        {
            *p = c
        }
        Shell_NotifyIconW(NIM_MODIFY, &d);
    }
}

// Delay graphics initialization until the first request to open the dashboard.
pub fn startup() -> bool {
    unsafe {
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            w!("STATIC"),
            w!("CloudPanel • HyperX Cloud III"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        if h.is_null() {
            return true;
        }
        BOOT.store(true, Ordering::Relaxed);
        let mut open = true;
        if install(h, true) {
            let mut msg: MSG = std::mem::zeroed();
            loop {
                if GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) <= 0 {
                    open = false;
                    break;
                }
                if msg.hwnd == h && (msg.message == OPEN || msg.message == EXIT) {
                    open = msg.message == OPEN;
                    break;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            keys(false);
            KillTimer(h, CLOCK);
            notify(h, NIM_DELETE);
            RemoveWindowSubclass(h, Some(callback), 101);
            if !open {
                profiles::exit()
            }
        }
        DestroyWindow(h);
        BOOT.store(false, Ordering::Relaxed);
        WINDOW.store(0, Ordering::Relaxed);
        open
    }
}

pub static MINI: AtomicBool = AtomicBool::new(false);
pub fn visible() -> bool {
    let h = WINDOW.load(Ordering::Relaxed) as HWND;
    h.is_null() || (!HIDDEN.load(Ordering::Relaxed) && unsafe { IsIconic(h) == 0 })
}
pub fn keys(on: bool) -> bool {
    unsafe {
        let h = WINDOW.load(Ordering::Relaxed) as HWND;
        if h.is_null() {
            return false;
        }
        for i in 0..3 {
            UnregisterHotKey(h, 901 + i);
        }
        if on {
            for i in 0..3 {
                if RegisterHotKey(
                    h,
                    901 + i,
                    MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                    VK_F9 as u32 + i as u32,
                ) == 0
                {
                    keys(false);
                    return false;
                }
            }
        }
        true
    }
}

fn wide_label(s: &str) -> Vec<u16> {
    crate::lang::tr(s).encode_utf16().chain([0]).collect()
}
pub fn refresh() {
    unsafe {
        let h = WINDOW.load(Ordering::Relaxed) as HWND;
        if !h.is_null() {
            notify(h, NIM_MODIFY);
        }
    }
}
