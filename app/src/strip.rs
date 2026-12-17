//! The strip of clocks on the taskbar.
//!
//! Windows 11 has no supported way to extend the taskbar, so the strip is a transparent child window of
//! the taskbar window. As a child it hides, moves and goes behind full-screen apps together with the
//! taskbar. It is drawn with GDI into one small bitmap, and only when its text changes.

use std::cell::{Cell, RefCell};
use std::ptr::{null, null_mut};

use tiny_core::config::Config;
use tiny_core::format::{Names, format, shows_seconds};
use tiny_core::layout::{Bar, Metrics, Widths, arrange, strip_x};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::HKEY_CURRENT_USER;
use windows_sys::Win32::UI::Accessibility::*;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;

use crate::controller::{self, TIMER_MOVED, TIMER_TICK};
use crate::win::{narrow, reg_dword, wide};
use crate::zones::{self, Zone};

const CLASS: windows_sys::core::PCWSTR = w!("TinyStrip");
const UNKNOWN_TIME: &str = "--:--";

thread_local! {
    static STRIP: RefCell<Option<Strip>> = const { RefCell::new(None) };
    /// The taskbar, its notification area and its Start button, for `on_moved`, which runs outside of `STRIP`.
    static WATCHED: Cell<[HWND; 3]> = const { Cell::new([null_mut(); 3]) };
}

struct Strip {
    controller: HWND,
    config: Config,
    zones: Vec<Zone>,
    names: Names,
    window: HWND,
    taskbar: HWND,
    hook: HWINEVENTHOOK,
    font: HFONT,
    font_dpi: u32,
    drawn: Option<Picture>,
    placed: Option<RECT>,
}

/// Everything that decides how the strip looks. The strip is drawn again only when this changes.
#[derive(PartialEq)]
struct Picture {
    /// Name and time of each clock.
    texts: Vec<(String, String)>,
    height: i32,
    dpi: u32,
    light: bool,
    background: bool,
}

pub fn start(controller: HWND, config: Config) {
    unsafe {
        let class = WNDCLASSW {
            style: CS_DBLCLKS,
            lpfnWndProc: Some(window_proc),
            hInstance: GetModuleHandleW(null()),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: CLASS,
            ..Default::default()
        };
        RegisterClassW(&class);
    }
    let strip = Strip {
        controller,
        zones: config.clocks.iter().map(|clock| Zone::find(&clock.zone)).collect(),
        config,
        names: zones::names(),
        window: null_mut(),
        taskbar: null_mut(),
        hook: null_mut(),
        font: null_mut(),
        font_dpi: 0,
        drawn: None,
        placed: None,
    };
    STRIP.set(Some(strip));
    refresh();
}

pub fn stop() {
    if let Some(strip) = STRIP.take() {
        unsafe {
            UnhookWinEvent(strip.hook);
            DestroyWindow(strip.window);
            DeleteObject(strip.font);
        }
    }
}

pub fn config() -> Config {
    STRIP.with_borrow(|strip| strip.as_ref().map(|s| s.config.clone())).unwrap_or_default()
}

pub fn set_config(config: Config) {
    with(|strip| {
        strip.config = config;
        strip.reload();
    });
}

/// Shows the current time, and moves the strip if the taskbar changed.
pub fn refresh() {
    with(Strip::refresh);
}

/// Like `refresh`, after the clock, the time zones or the appearance of Windows may have changed.
pub fn reload() {
    with(Strip::reload);
}

fn with(action: impl FnOnce(&mut Strip)) {
    STRIP.with_borrow_mut(|strip| {
        if let Some(strip) = strip {
            action(strip);
        }
    });
}

impl Strip {
    fn reload(&mut self) {
        self.zones = self.config.clocks.iter().map(|clock| Zone::find(&clock.zone)).collect();
        self.names = zones::names();
        self.font_dpi = 0;
        self.drawn = None;
        self.refresh();
    }

    fn refresh(&mut self) {
        self.draw();
        let now = zones::utc_now();
        let ms = u32::from(now.wMilliseconds);
        let wait = if shows_seconds(&self.config.format) {
            1000 - ms
        } else {
            60_000 - (u32::from(now.wSecond) * 1000 + ms).min(59_999)
        };
        // A few milliseconds late, so the timer does not fire just before the time changes.
        unsafe { SetTimer(self.controller, TIMER_TICK, wait + 5, None) };
    }

    fn draw(&mut self) {
        unsafe {
            let taskbar = FindWindowW(w!("Shell_TrayWnd"), null());
            if taskbar.is_null() {
                return; // Explorer is not running. Windows tells the controller when it is back.
            }
            if taskbar != self.taskbar || IsWindow(self.window) == 0 {
                self.attach(taskbar);
            }
            let mut bar = RECT::default();
            if IsWindow(self.window) == 0 || GetClientRect(taskbar, &mut bar) == 0 {
                return;
            }
            if bar.bottom > bar.right {
                ShowWindow(self.window, SW_HIDE); // A vertical taskbar has no room for the strip.
                self.placed = None;
                return;
            }

            let dpi = GetDpiForWindow(taskbar).max(96);
            let picture = Picture {
                texts: self.texts(),
                height: bar.bottom,
                dpi,
                light: reg_dword(
                    HKEY_CURRENT_USER,
                    r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
                    "SystemUsesLightTheme",
                ) == Some(1),
                background: self.config.background,
            };
            let mut width = self.placed.map_or(0, |rect| rect.right);
            if self.drawn.as_ref() != Some(&picture) {
                self.use_font(dpi);
                let Some(new_width) = self.paint(&picture) else { return };
                width = new_width;
                self.drawn = Some(picture);
            }
            self.place(width, bar, dpi);
        }
    }

    /// Creates the strip window inside this taskbar and watches the taskbar for changes.
    unsafe fn attach(&mut self, taskbar: HWND) {
        unsafe {
            UnhookWinEvent(self.hook);
            DestroyWindow(self.window);
            self.window = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_NOACTIVATE,
                CLASS,
                w!("Tiny"),
                WS_CHILD,
                0,
                0,
                0,
                0,
                taskbar,
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            let mut process = 0;
            let thread = GetWindowThreadProcessId(taskbar, &mut process);
            self.hook = SetWinEventHook(
                EVENT_OBJECT_LOCATIONCHANGE,
                EVENT_OBJECT_LOCATIONCHANGE,
                null_mut(),
                Some(on_moved),
                process,
                thread,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            );
        }
        self.taskbar = taskbar;
        self.drawn = None;
        self.placed = None;
    }

    fn texts(&self) -> Vec<(String, String)> {
        let now = zones::utc_now();
        let time = |zone: &Zone| match zone.at(&now) {
            Some(moment) => format(&self.config.format, &moment, &self.names),
            None => UNKNOWN_TIME.into(),
        };
        self.config
            .clocks
            .iter()
            .zip(&self.zones)
            .map(|(clock, zone)| (clock.name.clone(), time(zone)))
            .collect()
    }

    unsafe fn use_font(&mut self, dpi: u32) {
        if self.font_dpi == dpi {
            return;
        }
        unsafe {
            DeleteObject(self.font);
            // The font of the Windows 11 taskbar, then the one of Windows 10.
            self.font = create_font("Segoe UI Variable Text", self.config.font_size, dpi)
                .or_else(|| create_font("Segoe UI", self.config.font_size, dpi))
                .unwrap_or(GetStockObject(DEFAULT_GUI_FONT));
        }
        self.font_dpi = dpi;
    }

    /// Draws the strip and returns its width.
    unsafe fn paint(&self, picture: &Picture) -> Option<i32> {
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            let old_font = SelectObject(dc, self.font);
            let texts: Vec<[Vec<u16>; 2]> = picture
                .texts
                .iter()
                .map(|(name, time)| [name.encode_utf16().collect(), time.encode_utf16().collect()])
                .collect();
            let measure = |text: &[u16]| {
                let mut size = SIZE::default();
                GetTextExtentPoint32W(dc, text.as_ptr(), text.len() as i32, &mut size);
                size.cx
            };
            let widths: Vec<Widths> = texts
                .iter()
                .map(|[name, time]| Widths { name: measure(name), time: measure(time) })
                .collect();
            let mut font = TEXTMETRICW::default();
            GetTextMetricsW(dc, &mut font);
            let metrics = Metrics {
                bar_height: picture.height,
                line_height: font.tmHeight,
                space: scale(5, picture.dpi),
                padding: scale(7, picture.dpi),
            };
            let layout = arrange(&widths, metrics);

            let (width, height) = (layout.width, picture.height);
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height, // top row first
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            let mut done = false;
            if !bitmap.is_null() && !bits.is_null() {
                let old_bitmap = SelectObject(dc, bitmap);
                SetBkMode(dc, TRANSPARENT as i32);
                SetTextColor(dc, 0x00FF_FFFF);
                for ([name, time], place) in texts.iter().zip(&layout.places) {
                    TextOutW(dc, place.name.0, place.name.1, name.as_ptr(), name.len() as i32);
                    TextOutW(dc, place.time.0, place.time.1, time.as_ptr(), time.len() as i32);
                }
                GdiFlush();

                // GDI knows no transparency. White text on black gives the coverage of each pixel, which
                // becomes its opacity. At least 1, because clicks fall through fully transparent pixels.
                let (ink, paper) = if picture.light { (0x00, 0xF0) } else { (0xFF, 0x20) };
                let paper_alpha = if picture.background { 0xFF } else { 1 };
                let pixels = std::slice::from_raw_parts_mut(bits.cast::<u32>(), (width * height) as usize);
                for pixel in pixels {
                    let ink_alpha = *pixel & 0xFF;
                    let rest = paper_alpha * (255 - ink_alpha) / 255;
                    let alpha = (ink_alpha + rest).max(1);
                    let gray = (ink * ink_alpha + paper * rest) / 255;
                    *pixel = (alpha << 24) | (gray * 0x0001_0101);
                }

                let size = SIZE { cx: width, cy: height };
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: 255,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                };
                let origin = POINT::default();
                done = UpdateLayeredWindow(
                    self.window,
                    null_mut(),
                    null(),
                    &size,
                    dc,
                    &origin,
                    0,
                    &blend,
                    ULW_ALPHA,
                ) != 0;
                SelectObject(dc, old_bitmap);
            }
            DeleteObject(bitmap);
            SelectObject(dc, old_font);
            DeleteDC(dc);
            done.then_some(width)
        }
    }

    /// Moves the strip to its place, and above the other parts of the taskbar.
    unsafe fn place(&mut self, width: i32, bar: RECT, dpi: u32) {
        unsafe {
            let tray = FindWindowExW(self.taskbar, null_mut(), w!("TrayNotifyWnd"), null());
            let start = FindWindowExW(self.taskbar, null_mut(), w!("Start"), null());
            WATCHED.set([self.taskbar, tray, start]);
            let left_edge = |part: HWND| {
                let mut rect = RECT::default();
                (!part.is_null() && GetWindowRect(part, &mut rect) != 0).then(|| {
                    let mut corner = POINT { x: rect.left, y: rect.top };
                    ScreenToClient(self.taskbar, &mut corner);
                    corner.x
                })
            };
            // The Widgets button is at the left end too. It is on unless the user switched it off.
            let widgets = reg_dword(
                HKEY_CURRENT_USER,
                r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
                "TaskbarDa",
            ) != Some(0);
            let parts = Bar {
                width: bar.right,
                tray_left: left_edge(tray),
                free_left: if widgets { 0 } else { left_edge(start).unwrap_or(0) },
            };
            let x = strip_x(width, parts, self.config.position, scale(4, dpi));

            // Left, top, width, height.
            let wanted = RECT { left: x, top: 0, right: width, bottom: bar.bottom };
            let same = self
                .placed
                .is_some_and(|p| (p.left, p.right, p.bottom) == (wanted.left, wanted.right, wanted.bottom));
            if !same || GetWindow(self.taskbar, GW_CHILD) != self.window {
                let flags = SWP_NOACTIVATE | SWP_SHOWWINDOW;
                SetWindowPos(self.window, HWND_TOP, x, 0, width, bar.bottom, flags);
                self.placed = Some(wanted);
            }
        }
    }
}

fn scale(value: i32, dpi: u32) -> i32 {
    (value * dpi as i32 + 48) / 96
}

/// A font by its exact name, or `None` when it is not installed.
unsafe fn create_font(face: &str, points: u32, dpi: u32) -> Option<HFONT> {
    unsafe {
        let height = -((points * dpi + 36) / 72).cast_signed();
        let font = CreateFontW(
            height,
            0,
            0,
            0,
            FW_NORMAL as i32,
            0,
            0,
            0,
            u32::from(DEFAULT_CHARSET),
            u32::from(OUT_DEFAULT_PRECIS),
            u32::from(CLIP_DEFAULT_PRECIS),
            u32::from(ANTIALIASED_QUALITY),
            u32::from(DEFAULT_PITCH),
            wide(face).as_ptr(),
        );
        let dc = CreateCompatibleDC(null_mut());
        let old = SelectObject(dc, font);
        let mut actual = [0u16; 64];
        GetTextFaceW(dc, actual.len() as i32, actual.as_mut_ptr());
        SelectObject(dc, old);
        DeleteDC(dc);
        if narrow(&actual).eq_ignore_ascii_case(face) {
            return Some(font);
        }
        DeleteObject(font);
        None
    }
}

/// Something on the taskbar moved. When it was the taskbar or the notification area, the strip follows
/// once the movement is over.
unsafe extern "system" fn on_moved(
    _hook: HWINEVENTHOOK,
    _event: u32,
    window: HWND,
    object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    if object == OBJID_WINDOW && !window.is_null() && WATCHED.get().contains(&window) {
        unsafe { SetTimer(controller::window(), TIMER_MOVED, 50, None) };
    }
}

unsafe extern "system" fn window_proc(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
            WM_LBUTTONDBLCLK => {
                PostMessageW(controller::window(), controller::OPEN_SETTINGS, 0, 0);
                return 0;
            }
            WM_RBUTTONUP => {
                PostMessageW(controller::window(), controller::OPEN_MENU, 0, 0);
                return 0;
            }
            _ => {}
        }
        DefWindowProcW(window, message, w, l)
    }
}
