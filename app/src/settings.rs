//! The Settings window, made of standard Windows controls.

use std::cell::{Cell, RefCell};
use std::ptr::{null, null_mut};

use timy_core::config::{Clock, Config, FONT_SIZES, MAX_CLOCKS, MAX_FORMAT_CHARS, MAX_NAME_CHARS, Position};
use timy_core::format::format;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemServices::SS_NOPREFIX;
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::{PCWSTR, w};

use crate::win::{narrow, wide};
use crate::zones::{self, Choice, Zone};
use crate::{store, strip};

const CLASS: PCWSTR = w!("TimySettings");
const STYLE: WINDOW_STYLE = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
const EX_STYLE: WINDOW_EX_STYLE = WS_EX_CONTROLPARENT;
const WIDTH: i32 = 472;
const HEIGHT: i32 = 422;

const UPDATE_PREVIEW: u32 = WM_APP;

const ID_OK: i32 = 1;
const ID_CANCEL: i32 = 2;
const ID_APPLY: i32 = 3;
const ID_FORMAT: i32 = 10;
const ID_PREVIEW: i32 = 11;
const ID_FONT: i32 = 12;
const ID_FONT_ARROWS: i32 = 13;
const ID_POSITION: i32 = 14;
const ID_START: i32 = 15;
const ID_BACKGROUND: i32 = 16;
/// One of each per clock, so clock 2 has the ids 21, 31 and 41.
const ID_SHOW: i32 = 20;
const ID_NAME: i32 = 30;
const ID_ZONE: i32 = 40;

const FORMATS: [&str; 7] =
    ["HH:mm", "HH:mm:ss", "h:mm tt", "h:mm:ss tt", "ddd HH:mm", "ddd h:mm tt", "d MMM HH:mm"];

const POSITIONS: [(Position, &str); 3] = [
    (Position::Auto, "Automatic"),
    (Position::Tray, "Next to the system tray"),
    (Position::Left, "Left end of the taskbar"),
];

/// Filled in for clocks that are still switched off.
const SUGGESTIONS: [(&str, &str); MAX_CLOCKS] = [
    ("UTC", "UTC"),
    ("Eastern Standard Time", "NYC"),
    ("GMT Standard Time", "LON"),
    ("Tokyo Standard Time", "TYO"),
];

thread_local! {
    static WINDOW: Cell<HWND> = const { Cell::new(null_mut()) };
    static FONT: Cell<HFONT> = const { Cell::new(null_mut()) };
    static CHOICES: RefCell<Vec<Choice>> = const { RefCell::new(Vec::new()) };
    /// The controls and their places, in units of 1/96 inch: left, top, width, height.
    static PLACES: RefCell<Vec<(HWND, [i32; 4])>> = const { RefCell::new(Vec::new()) };
}

/// Opens the window, or brings it to the front when it is already open.
pub fn open() {
    unsafe {
        if WINDOW.get().is_null() {
            create();
        }
        let window = WINDOW.get();
        ShowWindow(window, SW_SHOWNORMAL);
        SetForegroundWindow(window);
    }
}

pub fn close() {
    if !WINDOW.get().is_null() {
        unsafe { DestroyWindow(WINDOW.get()) };
    }
}

/// Gives a message to the window for Tab, Enter, Esc and the Alt shortcuts.
pub fn handles(message: &MSG) -> bool {
    !WINDOW.get().is_null() && unsafe { IsDialogMessageW(WINDOW.get(), message) } != 0
}

unsafe fn create() {
    unsafe {
        let instance = GetModuleHandleW(null());
        let classes = INITCOMMONCONTROLSEX {
            dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_UPDOWN_CLASS | ICC_STANDARD_CLASSES,
        };
        InitCommonControlsEx(&classes);
        // Registering the class a second time fails, which does no harm.
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            hIcon: LoadIconW(instance, std::ptr::without_provenance(1)),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: GetSysColorBrush(COLOR_BTNFACE),
            lpszClassName: CLASS,
            ..Default::default()
        };
        RegisterClassW(&class);
        let window = CreateWindowExW(
            EX_STYLE,
            CLASS,
            w!("Timy settings"),
            STYLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            WIDTH,
            HEIGHT,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if window.is_null() {
            return;
        }
        WINDOW.set(window);
        CHOICES.set(zones::choices());
        add_controls(window);
        fill(window, &strip::config());

        let dpi = GetDpiForWindow(window);
        let mut frame = RECT { left: 0, top: 0, right: scale(WIDTH, dpi), bottom: scale(HEIGHT, dpi) };
        AdjustWindowRectExForDpi(&mut frame, STYLE, 0, EX_STYLE, dpi);
        let (width, height) = (frame.right - frame.left, frame.bottom - frame.top);
        let mut monitor = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetMonitorInfoW(MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST), &mut monitor);
        let area = monitor.rcWork;
        let x = (area.left + area.right - width) / 2;
        let y = (area.top + area.bottom - height) / 2;
        SetWindowPos(window, null_mut(), x, y, width, height, SWP_NOZORDER | SWP_NOACTIVATE);
        arrange(window, dpi);
    }
}

unsafe fn add_controls(window: HWND) {
    let add = |class: PCWSTR, text: &str, style: u32, id: i32, place: [i32; 4]| unsafe {
        let edge = if class == WC_EDIT { WS_EX_CLIENTEDGE } else { 0 };
        let control = CreateWindowExW(
            edge,
            class,
            wide(text).as_ptr(),
            WS_CHILD | WS_VISIBLE | style,
            0,
            0,
            0,
            0,
            window,
            std::ptr::without_provenance_mut(id as usize),
            GetModuleHandleW(null()),
            null(),
        );
        PLACES.with_borrow_mut(|places| places.push((control, place)));
        control
    };
    let check = WS_TABSTOP | BS_AUTOCHECKBOX as u32;
    let list = WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32;
    let edit = WS_TABSTOP | ES_AUTOHSCROLL as u32;

    add(WC_STATIC, "Name", 0, -1, [56, 14, 80, 18]);
    add(WC_STATIC, "Time zone", 0, -1, [152, 14, 200, 18]);
    for row in 0..MAX_CLOCKS as i32 {
        let y = 36 + row * 32;
        add(WC_BUTTON, &format!("&{}", row + 1), check, ID_SHOW + row, [16, y + 2, 34, 20]);
        let name = add(WC_EDIT, "", edit, ID_NAME + row, [56, y, 84, 24]);
        unsafe { SendMessageW(name, EM_SETLIMITTEXT, MAX_NAME_CHARS, 0) };
        let zone = add(WC_COMBOBOX, "", list, ID_ZONE + row, [152, y, 304, 400]);
        CHOICES.with_borrow(|choices| add_items(zone, choices.iter().map(|choice| choice.label.as_str())));
    }

    add(WC_STATIC, "Time &format", 0, -1, [16, 183, 130, 18]);
    let combo = WS_TABSTOP | WS_VSCROLL | (CBS_DROPDOWN | CBS_AUTOHSCROLL) as u32;
    let formats = add(WC_COMBOBOX, "", combo, ID_FORMAT, [152, 180, 150, 300]);
    add_items(formats, FORMATS.into_iter());
    unsafe { SendMessageW(formats, CB_LIMITTEXT, MAX_FORMAT_CHARS, 0) };
    add(WC_STATIC, "", SS_NOPREFIX, ID_PREVIEW, [312, 183, 150, 18]);
    let help =
        "HH or h hour, mm minutes, ss seconds, tt AM/PM,\nddd weekday, d day, MMM month, 'text' as it is";
    add(WC_STATIC, help, SS_NOPREFIX, -1, [152, 208, 310, 34]);

    add(WC_STATIC, "Font si&ze", 0, -1, [16, 255, 130, 18]);
    let size = add(WC_EDIT, "", edit | ES_NUMBER as u32, ID_FONT, [152, 252, 60, 24]);
    unsafe { SendMessageW(size, EM_SETLIMITTEXT, 2, 0) };
    let arrows = UDS_SETBUDDYINT | UDS_ALIGNRIGHT | UDS_ARROWKEYS | UDS_NOTHOUSANDS;
    let arrows = add(UPDOWN_CLASSW, "", arrows, ID_FONT_ARROWS, [0; 4]);
    unsafe { SendMessageW(arrows, UDM_SETRANGE32, *FONT_SIZES.start() as usize, *FONT_SIZES.end() as isize) };

    add(WC_STATIC, "&Position", 0, -1, [16, 287, 130, 18]);
    let position = add(WC_COMBOBOX, "", list, ID_POSITION, [152, 284, 220, 200]);
    add_items(position, POSITIONS.into_iter().map(|(_, label)| label));

    add(WC_BUTTON, "Solid &background", check, ID_BACKGROUND, [152, 318, 200, 20]);
    add(WC_BUTTON, "Start with &Windows", check, ID_START, [152, 344, 200, 20]);

    let button = WS_TABSTOP | BS_PUSHBUTTON as u32;
    add(WC_BUTTON, "OK", WS_TABSTOP | BS_DEFPUSHBUTTON as u32, ID_OK, [176, 382, 88, 26]);
    add(WC_BUTTON, "Cancel", button, ID_CANCEL, [272, 382, 88, 26]);
    add(WC_BUTTON, "&Apply", button, ID_APPLY, [368, 382, 88, 26]);
}

fn add_items<'a>(combo: HWND, items: impl Iterator<Item = &'a str>) {
    for item in items {
        unsafe { SendMessageW(combo, CB_ADDSTRING, 0, wide(item).as_ptr() as isize) };
    }
}

/// Places every control and sets its font for this DPI.
unsafe fn arrange(window: HWND, dpi: u32) {
    unsafe {
        let mut metrics =
            NONCLIENTMETRICSW { cbSize: size_of::<NONCLIENTMETRICSW>() as u32, ..Default::default() };
        let size = metrics.cbSize;
        SystemParametersInfoForDpi(SPI_GETNONCLIENTMETRICS, size, (&raw mut metrics).cast(), 0, dpi);
        let old = FONT.replace(CreateFontIndirectW(&metrics.lfMessageFont));
        let places = PLACES.with_borrow(Clone::clone);
        for (control, [x, y, width, height]) in places {
            SendMessageW(control, WM_SETFONT, FONT.get() as usize, 1);
            let flags = SWP_NOZORDER | SWP_NOACTIVATE;
            let [x, y, width, height] = [x, y, width, height].map(|value| scale(value, dpi));
            SetWindowPos(control, null_mut(), x, y, width, height, flags);
        }
        DeleteObject(old);
        // The arrows place themselves inside their edit field.
        let field = GetDlgItem(window, ID_FONT);
        SendMessageW(GetDlgItem(window, ID_FONT_ARROWS), UDM_SETBUDDY, field as usize, 0);
        InvalidateRect(window, null(), 1);
    }
}

fn scale(value: i32, dpi: u32) -> i32 {
    (value * dpi as i32 + 48) / 96
}

/// Shows these settings in the controls.
unsafe fn fill(window: HWND, config: &Config) {
    unsafe {
        for (row, (zone, name)) in SUGGESTIONS.into_iter().enumerate() {
            let id = row as i32;
            let shown = config.clocks.get(row);
            let (zone, name) = shown.map_or((zone, name), |clock| (&clock.zone, &clock.name));
            CheckDlgButton(window, ID_SHOW + id, u32::from(shown.is_some()));
            SetDlgItemTextW(window, ID_NAME + id, wide(name).as_ptr());
            let index = CHOICES.with_borrow(|choices| {
                choices.iter().position(|choice| choice.key.eq_ignore_ascii_case(zone))
            });
            SendDlgItemMessageW(window, ID_ZONE + id, CB_SETCURSEL, index.unwrap_or(usize::MAX), 0);
        }
        // The first clock is always on.
        EnableWindow(GetDlgItem(window, ID_SHOW), 0);
        enable_rows(window);

        SetDlgItemTextW(window, ID_FORMAT, wide(&config.format).as_ptr());
        SendDlgItemMessageW(window, ID_FONT_ARROWS, UDM_SETPOS32, 0, config.font_size as isize);
        SetDlgItemInt(window, ID_FONT, config.font_size, 0);
        let position = POSITIONS.iter().position(|(position, _)| *position == config.position);
        SendDlgItemMessageW(window, ID_POSITION, CB_SETCURSEL, position.unwrap_or(0), 0);
        CheckDlgButton(window, ID_BACKGROUND, u32::from(config.background));
        CheckDlgButton(window, ID_START, u32::from(store::starts_with_windows()));
        update_preview(window);
    }
}

unsafe fn enable_rows(window: HWND) {
    for row in 0..MAX_CLOCKS as i32 {
        unsafe {
            let on = i32::from(IsDlgButtonChecked(window, ID_SHOW + row) == BST_CHECKED);
            EnableWindow(GetDlgItem(window, ID_NAME + row), on);
            EnableWindow(GetDlgItem(window, ID_ZONE + row), on);
        }
    }
}

unsafe fn text(window: HWND, id: i32) -> String {
    let mut buffer = [0u16; 128];
    unsafe { GetDlgItemTextW(window, id, buffer.as_mut_ptr(), buffer.len() as i32) };
    narrow(&buffer)
}

/// The settings as they are in the controls now.
unsafe fn read(window: HWND) -> Config {
    unsafe {
        let clocks = (0..MAX_CLOCKS as i32)
            .filter(|row| IsDlgButtonChecked(window, ID_SHOW + row) == BST_CHECKED)
            .map(|row| {
                let index = SendDlgItemMessageW(window, ID_ZONE + row, CB_GETCURSEL, 0, 0);
                let zone = CHOICES.with_borrow(|choices| {
                    let choice = usize::try_from(index).ok().and_then(|index| choices.get(index));
                    choice.map_or("UTC".into(), |choice| choice.key.clone())
                });
                Clock { zone, name: text(window, ID_NAME + row) }
            })
            .collect();
        let position = SendDlgItemMessageW(window, ID_POSITION, CB_GETCURSEL, 0, 0);
        let position = usize::try_from(position).ok().and_then(|index| POSITIONS.get(index));
        Config {
            clocks,
            format: text(window, ID_FORMAT),
            font_size: GetDlgItemInt(window, ID_FONT, null_mut(), 0),
            position: position.map_or(Position::Auto, |(position, _)| *position),
            background: IsDlgButtonChecked(window, ID_BACKGROUND) == BST_CHECKED,
        }
        .normalized()
    }
}

unsafe fn update_preview(window: HWND) {
    unsafe {
        let config = read(window);
        let sample = Zone::find(&config.clocks[0].zone)
            .at(&zones::utc_now())
            .map(|moment| format(&config.format, &moment, &zones::names()))
            .unwrap_or_default();
        SetDlgItemTextW(window, ID_PREVIEW, wide(&sample).as_ptr());
    }
}

/// Saves and shows the settings. Returns false when something could not be saved.
unsafe fn apply(window: HWND) -> bool {
    unsafe {
        let config = read(window);
        let start = IsDlgButtonChecked(window, ID_START) == BST_CHECKED;
        strip::set_config(config.clone());
        // Show what is really used: an empty format or a size outside the limits was corrected.
        SetDlgItemTextW(window, ID_FORMAT, wide(&config.format).as_ptr());
        SetDlgItemInt(window, ID_FONT, config.font_size, 0);
        update_preview(window);
        let saved = store::save(&config).and_then(|()| {
            if start == store::starts_with_windows() { Ok(()) } else { store::set_start_with_windows(start) }
        });
        if let Err(error) = &saved {
            let message = wide(&format!("The settings could not be saved.\n\n{error}"));
            MessageBoxW(window, message.as_ptr(), w!("Timy"), MB_OK | MB_ICONERROR);
        }
        saved.is_ok()
    }
}

unsafe extern "system" fn window_proc(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_COMMAND => {
                let (id, event) = ((w & 0xFFFF) as i32, (w >> 16) as u32);
                match id {
                    ID_OK if apply(window) => {
                        DestroyWindow(window);
                    }
                    ID_APPLY => {
                        apply(window);
                    }
                    ID_CANCEL => {
                        DestroyWindow(window);
                    }
                    ID_FORMAT if event == CBN_EDITCHANGE || event == CBN_SELCHANGE => {
                        // Posted, because the field still has its old text while this event is handled.
                        PostMessageW(window, UPDATE_PREVIEW, 0, 0);
                    }
                    _ if (ID_SHOW..ID_SHOW + MAX_CLOCKS as i32).contains(&id) => enable_rows(window),
                    _ => {}
                }
                return 0;
            }
            UPDATE_PREVIEW => {
                update_preview(window);
                return 0;
            }
            WM_DPICHANGED => {
                let area = &*(l as *const RECT);
                let (width, height) = (area.right - area.left, area.bottom - area.top);
                let flags = SWP_NOZORDER | SWP_NOACTIVATE;
                SetWindowPos(window, null_mut(), area.left, area.top, width, height, flags);
                arrange(window, (w & 0xFFFF) as u32);
                return 0;
            }
            WM_DESTROY => {
                WINDOW.set(null_mut());
                PLACES.take();
                CHOICES.take();
                return 0;
            }
            WM_NCDESTROY => {
                DeleteObject(FONT.replace(null_mut()));
            }
            _ => {}
        }
        DefWindowProcW(window, message, w, l)
    }
}
