//! The hidden window that owns the timers, hears about changes in Windows and opens the menu.
//!
//! Windows can deliver broadcast messages in the middle of almost any call into another process, also
//! while the strip is being drawn. So the handlers of such messages only start a timer, and the work is
//! done when the timer message arrives through the message loop.

use std::cell::Cell;
use std::env;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::{PCWSTR, w};

use crate::{settings, store, strip};

const CLASS: PCWSTR = w!("TinyController");

pub const TIMER_TICK: usize = 1;
pub const TIMER_MOVED: usize = 2;
const TIMER_RELOAD: usize = 3;

pub const OPEN_SETTINGS: u32 = WM_APP + 1;
pub const OPEN_MENU: u32 = WM_APP + 2;

const MENU_SETTINGS: i32 = 1;
const MENU_EXIT: i32 = 2;

thread_local! {
    static WINDOW: Cell<HWND> = const { Cell::new(null_mut()) };
    /// The message Windows sends when Explorer has made a new taskbar.
    static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
}

pub fn window() -> HWND {
    WINDOW.get()
}

pub fn run() {
    let quit = env::args().any(|arg| arg == "--quit");
    unsafe {
        // The mutex lives as long as the process. A second start talks to the first one and ends.
        CreateMutexW(null(), 0, w!("Local\\TinySingleInstance"));
        let already_running = GetLastError() == ERROR_ALREADY_EXISTS;
        if already_running || quit {
            let running = FindWindowW(CLASS, null());
            if !running.is_null() {
                let mut process = 0;
                GetWindowThreadProcessId(running, &mut process);
                AllowSetForegroundWindow(process);
                PostMessageW(running, if quit { WM_CLOSE } else { OPEN_SETTINGS }, 0, 0);
            }
            return;
        }

        let instance = GetModuleHandleW(null());
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: CLASS,
            ..Default::default()
        };
        RegisterClassW(&class);
        TASKBAR_CREATED.set(RegisterWindowMessageW(w!("TaskbarCreated")));
        // A normal hidden window: message-only windows do not get broadcasts.
        let none = null_mut();
        let window =
            CreateWindowExW(0, CLASS, w!("Tiny"), WS_POPUP, 0, 0, 0, 0, none, none, instance, null());
        if window.is_null() {
            return;
        }
        WINDOW.set(window);

        let saved = store::load();
        let first_start = saved.is_none();
        strip::start(window, saved.unwrap_or_default());
        if first_start {
            settings::open();
        }

        let mut message = MSG::default();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            if !settings::handles(&message) {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
}

unsafe extern "system" fn window_proc(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_TIMER => {
                match w {
                    TIMER_TICK => strip::refresh(),
                    TIMER_MOVED => {
                        KillTimer(window, w);
                        strip::refresh();
                    }
                    _ => {
                        KillTimer(window, w);
                        strip::reload();
                    }
                }
                return 0;
            }
            OPEN_SETTINGS => {
                settings::open();
                return 0;
            }
            OPEN_MENU => {
                menu(window);
                return 0;
            }
            WM_CLOSE => {
                settings::close();
                strip::stop();
                DestroyWindow(window);
                return 0;
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                return 0;
            }
            WM_TIMECHANGE | WM_SETTINGCHANGE | WM_DISPLAYCHANGE | WM_POWERBROADCAST => {
                SetTimer(window, TIMER_RELOAD, 200, None);
            }
            _ if message != 0 && message == TASKBAR_CREATED.get() => {
                SetTimer(window, TIMER_RELOAD, 200, None);
            }
            _ => {}
        }
        DefWindowProcW(window, message, w, l)
    }
}

unsafe fn menu(window: HWND) {
    unsafe {
        let menu = CreatePopupMenu();
        AppendMenuW(menu, MF_STRING, MENU_SETTINGS as usize, w!("&Settings…"));
        AppendMenuW(menu, MF_STRING, MENU_EXIT as usize, w!("E&xit Tiny"));
        SetMenuDefaultItem(menu, MENU_SETTINGS as u32, 0);
        let mut cursor = POINT::default();
        GetCursorPos(&mut cursor);
        // Without this the menu would stay open after a click somewhere else.
        SetForegroundWindow(window);
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
        let chosen = TrackPopupMenu(menu, flags, cursor.x, cursor.y, 0, window, null());
        DestroyMenu(menu);
        match chosen {
            MENU_SETTINGS => settings::open(),
            MENU_EXIT => {
                PostMessageW(window, WM_CLOSE, 0, 0);
            }
            _ => {}
        }
    }
}
