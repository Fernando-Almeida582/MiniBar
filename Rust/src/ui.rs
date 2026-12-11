use crate::{
    config::Config,
    extras::LyricState,
    layout::{self, Rect},
    model::{Command, Snapshot},
    native::{self, Display, SpaceCache},
    paint, theme, winrt,
};
use std::{
    cell::RefCell,
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::SyncSender,
    },
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
    core::{PCWSTR, w},
};
const TRAY: u32 = WM_APP + 1;
const SIZE_TOGGLE: i32 = 6;
const DRAG_GRIP: i32 = 7;
const INLINE_SEEK: i32 = 8;
const INLINE_SEEK_HEIGHT: f64 = 43.;
const BATTERY_HIT_START: i32 = 20;
const SEEK_WIDTH: i32 = 324;
const SEEK_HEIGHT: i32 = 64;
const MIN_TEXT_WIDTH: f64 = 143.;
const TITLE_FONT_SIZES: [f64; 3] = [11., 10., 9.];
thread_local! {static APP:RefCell<Option<Rc<RefCell<App>>>>=const{RefCell::new(None)};}

fn fit_title(widths: &[i32], available: i32, scale: f64) -> (f64, bool) {
    let fitting = widths
        .iter()
        .position(|&width| (f64::from(width) * scale).ceil() as i32 <= available);
    (
        TITLE_FONT_SIZES[fitting.unwrap_or(widths.len() - 1)],
        fitting.is_none(),
    )
}

#[cfg(test)]
#[test]
fn lyric_font_uses_available_space_at_each_dpi() {
    let widths = [200, 181, 163];
    assert_eq!(fit_title(&widths, 200, 1.), (11., false));
    assert_eq!(fit_title(&widths, 230, 1.25), (10., false));
    assert_eq!(fit_title(&widths, 204, 1.25), (9., false));
    assert_eq!(fit_title(&widths, 203, 1.25), (9., true));
    assert_eq!(fit_title(&widths[..1], 230, 1.25), (11., true));
}
#[derive(Clone, Default)]
struct Boxes {
    previous: Rect,
    play: Rect,
    next: Rect,
    cover: Rect,
    media: Rect,
    battery: Rect,
    size_toggle: Rect,
    drag_grip: Rect,
    seek: Rect,
}
struct View {
    hwnd: HWND,
    display: Display,
    width: i32,
    height: i32,
    scale: f64,
    per_pixel: bool,
    boxes: Boxes,
    title_size: f64,
    title_overflows: bool,
    hover: i32,
    hover_since: Instant,
    visible: bool,
}
impl View {
    fn battery_cell(&self, index: usize, count: usize, portrait: bool) -> Rect {
        let area = self.boxes.battery;
        if portrait {
            Rect {
                top: area.top + unit(index as f64 * 38., self.scale),
                bottom: area.top + unit((index + 1) as f64 * 38., self.scale),
                ..area
            }
        } else {
            let edge = |i| area.left + area.width() * i as i32 / count as i32;
            Rect {
                left: edge(index),
                right: edge(index + 1),
                ..area
            }
        }
    }
}

struct Press {
    hwnd: HWND,
    hit: i32,
    start: POINT,
    origin: POINT,
    dragged: bool,
}
struct InlineSeek {
    source: String,
    key: String,
    preview: i64,
    sent: Option<Instant>,
}
#[derive(Clone, PartialEq)]
enum OverlayKind {
    None,
    Text(String),
    Seek,
}
struct Overlay {
    hwnd: HWND,
    target: HWND,
    kind: OverlayKind,
    width: i32,
    height: i32,
    scale: f64,
    dragging: bool,
    preview: i64,
    pending_seek: Option<Instant>,
    source: String,
    title: String,
}
impl Overlay {
    fn seek_edges(&self) -> (i32, i32) {
        let inset = unit(18., self.scale).min(self.width / 3);
        (inset, self.width - inset)
    }

    fn seek_hit(&self, x: i32, y: i32) -> bool {
        self.kind == OverlayKind::Seek
            && x >= unit(6., self.scale)
            && x < self.width - unit(6., self.scale)
            && y >= unit(28., self.scale)
            && y < self.height - unit(4., self.scale)
    }
}

pub struct App {
    root: HWND,
    views: Vec<View>,
    overlay: Overlay,
    inline_seek: Option<InlineSeek>,
    config: Arc<Mutex<Config>>,
    snapshot: Arc<Mutex<Snapshot>>,
    lyric_state: Arc<Mutex<LyricState>>,
    spaces: SpaceCache,
    commands: SyncSender<Command>,
    stop: Arc<AtomicBool>,
    state: Snapshot,
    title: String,
    lyric: bool,
    title_width: f64,
    title_line_widths: [i32; TITLE_FONT_SIZES.len()],
    lyric_width: Option<f64>,
    title_animating: bool,
    track_key: String,
    expanded: bool,
    manual_pause: Option<(String, Instant)>,
    press: Option<Press>,
    tray_icon: HICON,
    taskbar_created: u32,
    last_display_scan: Instant,
    display_handles: Vec<isize>,
    running: bool,
    smoke_until: Option<Instant>,
    memory_profile: bool,
    profile_started: Instant,
    profile_samples: Vec<serde_json::Value>,
    profile_next: Instant,
    initial_foreground: HWND,
}
pub fn run(
    config: Arc<Mutex<Config>>,
    snapshot: Arc<Mutex<Snapshot>>,
    lyric_state: Arc<Mutex<LyricState>>,
    spaces: SpaceCache,
    commands: SyncSender<Command>,
    stop: Arc<AtomicBool>,
) -> windows::core::Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instance = GetModuleHandleW(None)?;
        let class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hIcon: LoadIconW(Some(instance.into()), PCWSTR(1usize as *const u16))?,
            hIconSm: LoadIconW(Some(instance.into()), PCWSTR(1usize as *const u16))?,
            lpszClassName: w!("MiniBar.Rust.Window"),
            ..Default::default()
        };
        if RegisterClassExW(&class) == 0 {
            return Err(windows::core::Error::from_thread());
        }
        let root = create_window()?;
        let popup = create_window()?;
        let tray_icon = LoadIconW(
            Some(instance.into()),
            PCWSTR(if native::light_taskbar() {
                3usize
            } else {
                2usize
            } as *const u16),
        )?;
        let smoke = std::env::args().any(|a| a == "--smoke-test" || a == "--memory-profile");
        let memory_profile = std::env::args().any(|a| a == "--memory-profile");
        let app = Rc::new(RefCell::new(App {
            root,
            views: Vec::new(),
            overlay: Overlay {
                hwnd: popup,
                target: root,
                kind: OverlayKind::None,
                width: 0,
                height: 0,
                scale: 1.,
                dragging: false,
                preview: 0,
                pending_seek: None,
                source: String::new(),
                title: String::new(),
            },
            inline_seek: None,
            config,
            snapshot,
            lyric_state,
            spaces,
            commands,
            stop,
            state: Snapshot::default(),
            title: "Sem mídia ativa".into(),
            lyric: false,
            title_width: MIN_TEXT_WIDTH,
            title_line_widths: [0; TITLE_FONT_SIZES.len()],
            lyric_width: None,
            title_animating: false,
            track_key: String::new(),
            expanded: true,
            manual_pause: None,
            press: None,
            tray_icon,
            taskbar_created: RegisterWindowMessageW(w!("TaskbarCreated")),
            last_display_scan: Instant::now() - Duration::from_secs(2),
            display_handles: Vec::new(),
            running: true,
            smoke_until: smoke
                .then(|| Instant::now() + Duration::from_secs(if memory_profile { 30 } else { 3 })),
            memory_profile,
            profile_started: Instant::now(),
            profile_samples: Vec::new(),
            profile_next: Instant::now() + Duration::from_secs(1),
            initial_foreground: GetForegroundWindow(),
        }));
        APP.with(|slot| *slot.borrow_mut() = Some(app.clone()));
        if !smoke {
            app.borrow().tray(NIM_ADD);
        }
        SetTimer(Some(root), 1, 200, None);
        app.borrow_mut().tick();
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let valid = !smoke
            || (!app.borrow().views.is_empty()
                && app
                    .borrow()
                    .views
                    .iter()
                    .all(|v| v.width > 100 && v.height > 20));
        APP.with(|slot| *slot.borrow_mut() = None);
        let _ = UnregisterClassW(w!("MiniBar.Rust.Window"), Some(instance.into()));
        if valid {
            Ok(())
        } else {
            Err(windows::core::Error::from_hresult(windows::core::HRESULT(
                0x80004005u32 as i32,
            )))
        }
    }
}
unsafe fn create_window() -> windows::core::Result<HWND> {
    unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            w!("MiniBar.Rust.Window"),
            w!("MiniBar"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(GetModuleHandleW(None)?.into()),
            None,
        )
    }
}
unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if msg == WM_MOUSEACTIVATE {
            return LRESULT(MA_NOACTIVATE as isize);
        }
        if msg == WM_ERASEBKGND {
            return LRESULT(1);
        }
        let app = APP.with(|slot| slot.borrow().clone());
        if let Some(app) = app {
            if let Ok(mut app) = app.try_borrow_mut() {
                if let Some(result) = app.message(hwnd, msg, wp, lp) {
                    return result;
                }
            }
        }
        DefWindowProcW(hwnd, msg, wp, lp)
    }
}
fn point(lp: LPARAM) -> (i32, i32) {
    (lp.0 as u16 as i16 as i32, (lp.0 >> 16) as u16 as i16 as i32)
}
fn window_rect(hwnd: HWND) -> RECT {
    unsafe {
        let mut r = RECT::default();
        let _ = GetWindowRect(hwnd, &mut r);
        r
    }
}
fn unit(value: f64, scale: f64) -> i32 {
    (value * scale).round() as i32
}
fn r(x: f64, y: f64, w: f64, h: f64, s: f64) -> Rect {
    Rect {
        left: unit(x, s),
        top: unit(y, s),
        right: unit(x + w, s),
        bottom: unit(y + h, s),
    }
}
impl App {
    fn cfg(&self) -> Config {
        self.config
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
    fn tray(&self, operation: NOTIFY_ICON_MESSAGE) {
        unsafe {
            let mut data = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.root,
                uID: 1,
                uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
                uCallbackMessage: TRAY,
                hIcon: self.tray_icon,
                ..Default::default()
            };
            for (i, c) in "MiniBar".encode_utf16().enumerate() {
                data.szTip[i] = c;
            }
            let _ = Shell_NotifyIconW(operation, &data);
        }
    }
    fn sync_views(&mut self) {
        let config = self.cfg();
        let mut displays = native::displays();
        if displays.is_empty() {
            return;
        }
        if config.floating {
            let index = config
                .x
                .zip(config.y)
                .and_then(|(x, y)| displays.iter().position(|d| d.bounds.contains(x, y)))
                .unwrap_or(0);
            displays = vec![displays[index].clone()];
        }
        let handles: Vec<_> = displays.iter().map(|d| d.handle).collect();
        if handles == self.display_handles {
            for (v, d) in self.views.iter_mut().zip(displays) {
                v.display = d;
            }
            return;
        }
        self.hide_overlay();
        let mut old = std::mem::take(&mut self.views);
        for (index, display) in displays.into_iter().enumerate() {
            let hwnd = if index == 0 {
                self.root
            } else if old.len() > index {
                old[index].hwnd
            } else {
                unsafe { create_window().unwrap_or_default() }
            };
            if hwnd.0.is_null() {
                continue;
            }
            unsafe {
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    display.work.left + 8,
                    display.work.bottom - 60,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            self.views.push(View {
                hwnd,
                display,
                width: 1,
                height: 1,
                scale: 1.,
                per_pixel: false,
                boxes: Boxes::default(),
                title_size: TITLE_FONT_SIZES[0],
                title_overflows: false,
                hover: 0,
                hover_since: Instant::now(),
                visible: false,
            });
        }
        for view in old.drain(..) {
            if !self.views.iter().any(|v| v.hwnd == view.hwnd) {
                unsafe {
                    let _ = DestroyWindow(view.hwnd);
                }
            }
        }
        self.display_handles = handles;
    }
    fn tick(&mut self) {
        if !self.running {
            return;
        }
        if self.memory_profile && Instant::now() >= self.profile_next {
            self.profile_samples.push(crate::diagnostics::sample(
                self.profile_started,
                self.views.len(),
            ));
            self.profile_next = Instant::now() + Duration::from_secs(1);
        }
        if self
            .smoke_until
            .is_some_and(|deadline| Instant::now() > deadline)
        {
            if self.memory_profile {
                let path = std::env::var_os("MINIBAR_PROFILE_OUTPUT")
                    .map(std::path::PathBuf::from)
                    .unwrap_or_else(|| std::env::temp_dir().join("minibar-rust-memory.json"));
                let _ = std::fs::write(
                    path,
                    serde_json::to_vec_pretty(&self.profile_samples).unwrap_or_default(),
                );
            }
            if let Some(path) = std::env::var_os("MINIBAR_DIAGNOSTICS") {
                let mut counters =
                    windows::Win32::System::ProcessStatus::PROCESS_MEMORY_COUNTERS::default();
                counters.cb = std::mem::size_of_val(&counters) as u32;
                unsafe {
                    let _ = windows::Win32::System::ProcessStatus::GetProcessMemoryInfo(
                        windows::Win32::System::Threading::GetCurrentProcess(),
                        &mut counters,
                        std::mem::size_of::<
                            windows::Win32::System::ProcessStatus::PROCESS_MEMORY_COUNTERS,
                        >() as u32,
                    );
                }
                let spaces = self.spaces.lock().unwrap_or_else(|e| e.into_inner());
                let report = serde_json::json!({"version":env!("CARGO_PKG_VERSION"),"engine":"Rust Win32","windows":self.views.len(),"media_session":!self.state.media.source.is_empty(),"batteries":self.state.batteries.len(),"foreground_preserved":unsafe{GetForegroundWindow()}==self.initial_foreground,"popup_topmost":unsafe{GetWindowLongW(self.overlay.hwnd,GWL_EXSTYLE)}&WS_EX_TOPMOST.0 as i32!=0,"working_set_bytes":counters.WorkingSetSize,"dotnet":false,
                    "cached_taskbars":spaces.len(),"cached_intervals":spaces.values().map(Vec::len).sum::<usize>(),
                    "views":self.views.iter().map(|v|serde_json::json!({"width":v.width,"height":v.height,"scale":v.scale})).collect::<Vec<_>>()});
                let _ =
                    std::fs::write(path, serde_json::to_vec_pretty(&report).unwrap_or_default());
            }
            self.close();
            return;
        }
        if self.last_display_scan.elapsed() > Duration::from_secs(1) {
            self.sync_views();
            self.last_display_scan = Instant::now();
        }
        let previous_revision = self.state.revision;
        let previous_title = self.title.clone();
        let previous_lyric = self.lyric;
        self.state = self
            .snapshot
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let config = self.cfg();
        let windows_theme_changed = config.theme == 11 && theme::refresh_windows(false);
        if config.theme == 12 {
            unsafe {
                SetTimer(Some(self.root), 3, 50, None);
            }
        }
        let key = self.state.media.key();
        let track_changed = key != self.track_key;
        let had_inline_seek = self.inline_seek.is_some();
        if self.inline_seek.as_ref().is_some_and(|seek| {
            seek.key != key
                || seek.source != self.state.media.source
                || !self.state.media.seek
                || seek.sent.is_some_and(|sent| {
                    sent.elapsed() >= Duration::from_millis(900)
                        || self.state.media.position_now().abs_diff(seek.preview) < 750
                })
        }) {
            self.inline_seek = None;
        }
        if track_changed {
            self.track_key = key.clone();
            self.title_width = MIN_TEXT_WIDTH;
            self.manual_pause = None;
        }
        if track_changed || !config.show_track_lyrics {
            self.lyric_width = None;
        }
        self.title = self.state.media.title.clone();
        self.lyric = false;
        if config.show_track_lyrics {
            let lyrics = self.lyric_state.lock().unwrap_or_else(|e| e.into_inner());
            if lyrics.key == key {
                if let Some(line) = lyrics.lyrics.at(self.state.media.position_now()) {
                    self.title = line.to_owned();
                    self.lyric = true;
                }
            }
        }
        if self.smoke_until.is_some() {
            if let Ok(title) = std::env::var("MINIBAR_SMOKE_TITLE") {
                self.title = title;
                self.state.media.artist = "KSHMR · ÁÉ gjpq".into();
            }
        }
        self.title = self.title.replace(['\r', '\n'], " ");
        if self.title.chars().count() > 2048 {
            self.title = self.title.chars().take(2048).collect::<String>() + "…";
        }
        let title_changed = previous_title != self.title || previous_lyric != self.lyric;
        if track_changed || title_changed {
            self.title_line_widths[0] = paint::measure(&self.title, TITLE_FONT_SIZES[0], 1.);
            let width = f64::from(self.title_line_widths[0]);
            if self.lyric {
                for (measured, size) in self.title_line_widths[1..]
                    .iter_mut()
                    .zip(&TITLE_FONT_SIZES[1..])
                {
                    *measured = paint::measure(&self.title, *size, 1.);
                }
                self.lyric_width =
                    Some(self.lyric_width.unwrap_or(MIN_TEXT_WIDTH).max(width + 4.).min(4096.));
            } else {
                self.title_width = (width + 8.).clamp(MIN_TEXT_WIDTH, 480.);
            }
            for view in &mut self.views {
                if view.hover == 4 {
                    view.hover_since = Instant::now();
                }
            }
        }
        if self.manual_pause.as_ref().is_some_and(|(k, t)| {
            k != &key || (self.state.media.playing && t.elapsed() > Duration::from_millis(1500))
        }) {
            self.manual_pause = None;
        }
        for i in 0..self.views.len() {
            if !self
                .press
                .as_ref()
                .is_some_and(|p| p.dragged && p.hwnd == self.views[i].hwnd && config.floating)
            {
                self.position_view(i, &config);
            }
        }
        let mut cursor = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut cursor);
        }
        for v in &mut self.views {
            let b = window_rect(v.hwnd);
            if cursor.x < b.left || cursor.x >= b.right || cursor.y < b.top || cursor.y >= b.bottom
            {
                if v.hover != 0 {
                    v.hover = 0;
                    unsafe {
                        let _ = InvalidateRect(Some(v.hwnd), None, false);
                    }
                }
            }
        }
        self.update_overlay();
        if !self.memory_profile
            && self.smoke_until.is_some_and(|end| {
                end.saturating_duration_since(Instant::now()) < Duration::from_secs(1)
            })
        {
            // Synthetic timeline only in the isolated, off-screen smoke test.
            self.state.media.duration = 235_000;
            self.state.media.position = 118_000;
            self.state.media.playing = false;
            self.overlay.kind = OverlayKind::Seek;
            self.overlay.width = SEEK_WIDTH;
            self.overlay.height = SEEK_HEIGHT;
            self.overlay.scale = 1.;
            unsafe {
                let _ = SetLayeredWindowAttributes(self.overlay.hwnd, COLORREF(0), 255, LWA_ALPHA);
                let _ = SetWindowPos(
                    self.overlay.hwnd,
                    Some(HWND_NOTOPMOST),
                    -10000,
                    -9900,
                    SEEK_WIDTH,
                    SEEK_HEIGHT,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                let _ = InvalidateRect(Some(self.overlay.hwnd), None, false);
            }
            native::popup_front(self.overlay.hwnd);
        }
        self.sync_title_animation();
        let changed =
            previous_revision != self.state.revision || title_changed || windows_theme_changed;
        for v in &self.views {
            if v.visible
                && (changed
                    || (v.boxes.seek.width() > 0 && (self.state.media.playing || had_inline_seek)))
            {
                unsafe {
                    let _ = InvalidateRect(Some(v.hwnd), None, false);
                }
            }
        }
    }
    fn position_view(&mut self, index: usize, config: &Config) {
        unsafe {
            let maximum_scale = self
                .views
                .iter()
                .map(|v| {
                    GetDpiForWindow(v.hwnd)
                        .max(GetDpiForWindow(native::taskbar(&v.display)))
                        .max(96) as f64
                        / 96.
                })
                .fold(1_f64, f64::max);
            let view = &mut self.views[index];
            let dpi = (GetDpiForWindow(view.hwnd).max(96) as f64 / 96.).max(1.);
            let media_height = 28.;
            let show_details = self.expanded;
            let show_battery = config.battery_visible && show_details;
            let show_controls = config.media_visible && show_details;
            let show_seek = config.floating
                && show_controls
                && self.state.media.seek
                && self.state.media.duration > 0;
            let cover_size: f64 = if !config.media_visible {
                0.
            } else if config.floating {
                if config.compact { 34. } else { 46. }
            } else {
                27.
            };
            let battery_height: f64 = if !show_battery {
                0.
            } else if self.state.batteries.is_empty() {
                40.
            } else {
                29.
            };
            let widget_height = 6. + cover_size.max(media_height).max(battery_height);
            let scale = layout::uniform_scale(
                dpi,
                maximum_scale,
                widget_height,
                view.display.bounds.bottom - view.display.work.bottom,
                config.uniform_monitor_size,
                config.floating,
            );
            let scale_changed = (view.scale - scale).abs() > 0.001;
            view.scale = scale;
            let header = if config.floating { 30. } else { 0. };
            let control_y = header + (widget_height - media_height) / 2.;
            if !config.floating
                && config.hide_in_full_screen
                && native::fullscreen(view.hwnd, &view.display)
            {
                let _ = ShowWindow(view.hwnd, SW_HIDE);
                view.visible = false;
                return;
            }
            let portrait = config.floating && config.vertical;
            let battery_count = self.state.batteries.len().min(4);
            let battery_width = if show_battery {
                if battery_count == 0 {
                    136.
                } else {
                    battery_count as f64 * 30.
                }
            } else {
                0.
            };
            let preferred_text_width = self.title_width.max(self.lyric_width.unwrap_or_default());
            let preferred_text_width = if config.compact {
                preferred_text_width.min(152.)
            } else {
                preferred_text_width
            };
            let mut fixed = if config.floating { 12. } else { 36. };
            if config.media_visible {
                fixed += cover_size + 16.;
            }
            if show_controls {
                fixed += 78.;
            }
            if show_battery && !show_seek {
                fixed += battery_width + 8.;
            }
            let slot = if !config.floating {
                let occupied = self
                    .spaces
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .get(&view.display.handle)
                    .cloned();
                let requested = unit(
                    fixed + if config.media_visible { preferred_text_width } else { 0. },
                    scale,
                );
                let minimum = unit(fixed + if config.media_visible { 55. } else { 0. }, scale);
                occupied.and_then(|o| {
                    layout::choose(
                        view.display.bounds.left + unit(8., scale),
                        view.display.bounds.right - unit(8., scale),
                        &o,
                        requested,
                        minimum,
                        unit(8., scale),
                        config.dock_right,
                    )
                })
            } else {
                None
            };
            let text_width = preferred_text_width
                .min(slot.map_or(f64::INFINITY, |slot| {
                    (slot.width as f64 / scale - fixed).max(55.)
                }))
                .min((view.display.work.width() as f64 / scale - fixed - 16.).max(55.));
            let (width, height, mut boxes) = if portrait {
                let mut b = Boxes::default();
                let mut y = header;
                if config.media_visible {
                    let art = if config.compact { 64. } else { 88. };
                    b.cover = r((128. - art) / 2., y, art, art, scale);
                    y += art + 6.;
                    b.media = r(10., y, 108., media_height, scale);
                    y += media_height + 4.;
                }
                if show_controls {
                    b.previous = r(23., y, 26., 28., scale);
                    b.play = r(49., y, 26., 28., scale);
                    b.next = r(75., y, 26., 28., scale);
                    y += 33.;
                }
                if show_seek {
                    b.seek = r(14., y, 100., INLINE_SEEK_HEIGHT, scale);
                    y += INLINE_SEEK_HEIGHT;
                }
                if show_battery {
                    b.battery = r(
                        8.,
                        y,
                        112.,
                        if battery_count == 0 {
                            40.
                        } else {
                            battery_count as f64 * 38.
                        },
                        scale,
                    );
                    y += if battery_count == 0 {
                        44.
                    } else {
                        battery_count as f64 * 38. + 4.
                    };
                }
                (unit(128., scale), unit(y + 5., scale), b)
            } else {
                let mut b = Boxes::default();
                let mut x = 6.;
                if config.media_visible {
                    b.cover = r(x, header + (widget_height - cover_size) / 2., cover_size, cover_size, scale);
                    x += cover_size + 11.;
                    b.media = r(x, control_y, text_width, media_height, scale);
                    x += text_width + 5.;
                }
                if show_controls {
                    b.previous = r(x, control_y, 26., 28., scale);
                    b.play = r(x + 26., control_y, 26., 28., scale);
                    b.next = r(x + 52., control_y, 26., 28., scale);
                    x += 78.;
                }
                if show_battery && !show_seek {
                    x += 4.;
                    b.battery = r(x, header + (widget_height - battery_height) / 2., battery_width, battery_height, scale);
                    x += battery_width + 4.;
                }
                let width = if config.floating {
                    (x + 6.).max(battery_width + 12.).max(124.)
                } else {
                    b.size_toggle = r(x, (widget_height - 22.) / 2., 24., 22., scale);
                    x + 30.
                };
                let mut height = header + widget_height;
                if show_seek {
                    b.seek = r(14., height, width - 28., INLINE_SEEK_HEIGHT, scale);
                    height += INLINE_SEEK_HEIGHT;
                    if show_battery {
                        let devices_x = (width - battery_width) / 2.;
                        b.battery = r(devices_x, height + 2., battery_width, battery_height, scale);
                        height += battery_height + 6.;
                    }
                }
                (unit(width, scale), unit(height, scale), b)
            };
            if config.floating {
                let logical_width = f64::from(width) / scale;
                boxes.size_toggle = r(logical_width - 30., 4., 24., 22., scale);
                boxes.drag_grip = r((logical_width - 52.) / 2., 4., 52., 22., scale);
            }
            let widths = if self.lyric {
                self.title_line_widths.as_slice()
            } else {
                &self.title_line_widths[..1]
            };
            let (size, overflows) = fit_title(widths, boxes.media.width(), scale);
            view.title_size = size;
            view.title_overflows = boxes.media.width() > 0 && (self.lyric || !portrait) && overflows;
            let resized = width != view.width || height != view.height;
            if resized {
                view.width = width;
                view.height = height;
                let region = CreateRoundRectRgn(
                    0,
                    0,
                    width + 1,
                    height + 1,
                    unit(16., scale),
                    unit(16., scale),
                );
                if SetWindowRgn(view.hwnd, Some(region), true) == 0 {
                    let _ = DeleteObject(region.into());
                }
            }
            view.boxes = boxes;
            let chosen = theme::choose(config.theme, self.state.media.artwork.as_deref());
            let per_pixel = config.theme == 12;
            let composition_changed = view.per_pixel != per_pixel;
            if composition_changed {
                // SetLayeredWindowAttributes and UpdateLayeredWindow require a
                // layered-style reset when changing composition modes.
                let style = GetWindowLongW(view.hwnd, GWL_EXSTYLE);
                SetWindowLongW(view.hwnd, GWL_EXSTYLE, style & !(WS_EX_LAYERED.0 as i32));
                SetWindowLongW(view.hwnd, GWL_EXSTYLE, style | WS_EX_LAYERED.0 as i32);
                view.per_pixel = per_pixel;
                let _ = InvalidateRect(Some(view.hwnd), None, false);
            }
            if !per_pixel {
                let alpha = ((chosen.surface >> 24) & 255).max(190) as u8;
                let _ = SetLayeredWindowAttributes(view.hwnd, COLORREF(0), alpha, LWA_ALPHA);
            }
            if config.floating {
                let existing = window_rect(view.hwnd);
                let work = view.display.work;
                let x = config
                    .x
                    .unwrap_or(existing.left)
                    .clamp(work.left, (work.right - width).max(work.left));
                let y = config
                    .y
                    .unwrap_or(work.bottom - height - unit(12., scale))
                    .clamp(work.top, (work.bottom - height).max(work.top));
                let after = if config.behind {
                    HWND_NOTOPMOST
                } else {
                    HWND_TOPMOST
                };
                let _ = SetWindowPos(
                    view.hwnd,
                    Some(after),
                    x,
                    y,
                    width,
                    height,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            } else {
                native::place(
                    view.hwnd,
                    &view.display,
                    width,
                    height,
                    scale,
                    slot,
                    config.dock_right,
                    config.dock_behind,
                );
            }
            if self.smoke_until.is_some() {
                let _ = SetWindowPos(
                    view.hwnd,
                    Some(HWND_NOTOPMOST),
                    -10000 - index as i32 * 200,
                    -10000,
                    width,
                    height,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
            view.visible = true;
            // Per-pixel layered windows need their first surface submitted
            // explicitly before Windows can display them and deliver paints.
            if per_pixel && (composition_changed || resized || scale_changed) {
                self.paint_view(index);
            }
        }
    }
    fn paint_view(&self, index: usize) {
        let v = &self.views[index];
        let config = self.cfg();
        let t = theme::choose(config.theme, self.state.media.artwork.as_deref());
        let m = &self.state.media;
        let b = &v.boxes;
        let hover_elapsed = v.hover_since.elapsed().as_secs_f64();
        paint::player_buffered(
            v.hwnd,
            v.width,
            v.height,
            v.scale,
            config.theme == 12,
            |c| {
                if config.theme != 12 {
                    c.fill(
                        Rect {
                            left: 0,
                            top: 0,
                            right: v.width,
                            bottom: v.height,
                        },
                        t.surface,
                    );
                    c.round(
                        Rect {
                            left: 0,
                            top: 0,
                            right: v.width,
                            bottom: v.height,
                        },
                        t.surface,
                        t.border,
                        unit(16., v.scale),
                    );
                }
                if config.floating {
                    let grip = b.drag_grip;
                    let x = (grip.left + grip.right) / 2;
                    let y = (grip.top + grip.bottom) / 2;
                    let active = v.hover == DRAG_GRIP
                        || self.press.as_ref().is_some_and(|press| {
                            press.hwnd == v.hwnd && press.hit == DRAG_GRIP
                        });
                    let gray = theme::mix(t.surface, t.text, if active { 0.76 } else { 0.48 })
                        | 0xff000000;
                    let half_width = unit(16., v.scale);
                    let height = unit(if active { 4. } else { 3. }, v.scale);
                    c.round(
                        Rect {
                            left: x - half_width,
                            right: x + half_width,
                            top: y - height / 2,
                            bottom: y - height / 2 + height,
                        },
                        gray,
                        gray,
                        height,
                    );
                }
                let pressed = self.press.as_ref().is_some_and(|p| {
                    p.hwnd == v.hwnd && p.hit == SIZE_TOGGLE && !p.dragged
                });
                let button = theme::mix(t.surface, t.accent, if pressed { 0.53 } else { 0.20 });
                let surface = if v.hover == SIZE_TOGGLE || pressed {
                    button
                } else {
                    theme::mix(t.surface, t.text, 0.12) | 0xff000000
                };
                c.round(b.size_toggle, surface, t.border, unit(8., v.scale));
                let portrait = config.floating && config.vertical;
                let anchored_right = !config.floating && config.dock_right;
                let chevron = match (config.floating, anchored_right, self.expanded) {
                    (true, _, true) => "\u{e70e}",
                    (true, _, false) => "\u{e70d}",
                    (false, false, true) | (false, true, false) => "\u{e76b}",
                    (false, _, _) => "\u{e76c}",
                };
                c.text(b.size_toggle, chevron, 11., t.text, false, true, true);
                if config.media_visible {
                    if v.hover == 4 && !m.source.is_empty() {
                        let pressed = self
                            .press
                            .as_ref()
                            .is_some_and(|p| p.hwnd == v.hwnd && p.hit == 4 && !p.dragged);
                        let highlight =
                            theme::mix(t.surface, t.accent, if pressed { 0.53 } else { 0.20 });
                        c.round(
                            Rect {
                                left: b.cover.left.min(b.media.left) - unit(4., v.scale),
                                top: b.cover.top.min(b.media.top),
                                right: b.media.right + unit(5., v.scale),
                                bottom: b.cover.bottom.max(b.media.bottom),
                            },
                            highlight,
                            highlight,
                            unit(10., v.scale),
                        );
                    }
                    for (hit, rect, glyph, enabled) in [
                        (1, b.previous, "\u{e892}", m.previous),
                        (
                            2,
                            b.play,
                            if m.playing { "\u{e769}" } else { "\u{e768}" },
                            m.toggle,
                        ),
                        (3, b.next, "\u{e893}", m.next),
                    ] {
                        if rect.width() == 0 {
                            continue;
                        }
                        if enabled
                            && (v.hover == hit
                                || (hit == 2 && self.manual_pause.is_some() && !m.playing))
                        {
                            let pressed = self
                                .press
                                .as_ref()
                                .is_some_and(|p| p.hwnd == v.hwnd && p.hit == hit && !p.dragged);
                            let highlight =
                                theme::mix(t.surface, t.accent, if pressed { 0.53 } else { 0.20 });
                            c.round(rect, highlight, highlight, unit(10., v.scale));
                        }
                        c.text(
                            rect,
                            glyph,
                            12.,
                            if enabled {
                                t.text
                            } else {
                                theme::mix(t.surface, t.text, 0.38)
                            },
                            false,
                            true,
                            true,
                        );
                    }
                    if config.theme != 12 {
                        c.round(
                            b.cover,
                            theme::mix(t.surface, t.accent, 0.22),
                            t.border,
                            unit(5., v.scale),
                        );
                    }
                    if let Some(a) = m.artwork.as_deref() {
                        c.artwork(b.cover, a);
                    } else {
                        c.text(b.cover, "\u{e8d6}", 12., t.detail, false, true, true);
                    }
                    let mid = b.media.top + unit(15., v.scale);
                    let title_rect = Rect {
                        bottom: mid,
                        ..b.media
                    };
                    if v.hover == 4 && v.title_overflows {
                        c.scrolling_text(
                            title_rect,
                            &self.title,
                            v.title_size,
                            t.text,
                            hover_elapsed,
                        );
                    } else {
                        c.text(title_rect, &self.title, v.title_size, t.text, true, portrait, false);
                    }
                    c.text(
                        Rect {
                            top: mid,
                            bottom: b.media.bottom + unit(1., v.scale),
                            ..b.media
                        },
                        &m.artist,
                        10.,
                        t.detail,
                        false,
                        portrait,
                        false,
                    );
                }
                if b.seek.width() > 0 {
                    let dragging = self.press.as_ref().is_some_and(|press| {
                        press.hwnd == v.hwnd && press.hit == INLINE_SEEK
                    }) && self.inline_seek.is_some();
                    let value = self.inline_seek.as_ref().map_or_else(|| m.position_now(), |seek| seek.preview);
                    self.paint_timeline(c, &t, b.seek, value, dragging, true);
                }
                if b.battery.width() > 0 {
                    if self.state.batteries.is_empty() {
                        let top = Rect {
                            bottom: b.battery.top + unit(18., v.scale),
                            ..b.battery
                        };
                        c.text(top, "\u{e702}", 16., t.text, false, true, true);
                        let mut cross = top;
                        cross.left += unit(20., v.scale);
                        c.text(cross, "×", 10., 0xffed7777, true, true, false);
                        let label = if self.state.battery_error {
                            "Bateria indisponível"
                        } else {
                            "Nenhum dispositivo conectado"
                        };
                        c.text(
                            Rect {
                                top: top.bottom,
                                ..b.battery
                            },
                            label,
                            9.,
                            t.detail,
                            false,
                            true,
                            false,
                        );
                    } else {
                        let portrait = config.floating && config.vertical;
                        let n = self.state.batteries.len().min(4);
                        for (i, battery) in self.state.batteries.iter().take(4).enumerate() {
                            let rect = v.battery_cell(i, n, portrait);
                            let mid = rect.top + unit(16., v.scale);
                            c.text(
                                Rect {
                                    bottom: mid,
                                    ..rect
                                },
                                &battery.glyph.to_string(),
                                16.,
                                t.text,
                                false,
                                true,
                                true,
                            );
                            c.text(
                                Rect {
                                    top: mid,
                                    bottom: rect.bottom + unit(1., v.scale),
                                    ..rect
                                },
                                &battery.label(),
                                10.,
                                t.detail,
                                false,
                                true,
                                false,
                            );
                        }
                    }
                }
            },
        );
    }

    fn hit(&self, index: usize, x: i32, y: i32) -> i32 {
        let v = &self.views[index];
        let c = self.cfg();
        if v.boxes.size_toggle.contains(x, y) {
            return SIZE_TOGGLE;
        }
        if v.boxes.drag_grip.contains(x, y) {
            return DRAG_GRIP;
        }
        if v.boxes.seek.contains(x, y) && self.state.media.seek {
            return INLINE_SEEK;
        }
        if c.media_visible {
            for (id, rect) in [
                (1, v.boxes.previous),
                (2, v.boxes.play),
                (3, v.boxes.next),
                (
                    4,
                    Rect {
                        left: v.boxes.cover.left.min(v.boxes.media.left) - unit(4., v.scale),
                        top: v.boxes.cover.top.min(v.boxes.media.top),
                        right: v.boxes.cover.right.max(v.boxes.media.right) + unit(5., v.scale),
                        bottom: v.boxes.cover.bottom.max(v.boxes.media.bottom),
                    },
                ),
            ] {
                if rect.contains(x, y) {
                    return id;
                }
            }
        }
        if c.battery_visible && v.boxes.battery.contains(x, y) {
            let count = self.state.batteries.len().min(4);
            let portrait = c.floating && c.vertical;
            return (0..count)
                .find(|&i| v.battery_cell(i, count, portrait).contains(x, y))
                .map_or(5, |i| BATTERY_HIT_START + i as i32);
        }
        0
    }
    fn transparent_hover(&mut self) {
        let config = self.cfg();
        if config.theme != 12 {
            unsafe {
                let _ = KillTimer(Some(self.root), 3);
            }
            return;
        }
        if self.press.is_some() || self.overlay.dragging {
            return;
        }
        let mut cursor = POINT::default();
        if unsafe { GetCursorPos(&mut cursor) }.is_err() {
            return;
        }
        let mut changed = false;
        for i in 0..self.views.len() {
            let v = &self.views[i];
            let bounds = window_rect(v.hwnd);
            let hit = if v.visible
                && cursor.x >= bounds.left
                && cursor.x < bounds.right
                && cursor.y >= bounds.top
                && cursor.y < bounds.bottom
                && native::pointer_reaches(v.hwnd, cursor)
            {
                self.hit(i, cursor.x - bounds.left, cursor.y - bounds.top)
            } else {
                0
            };
            if hit != v.hover {
                let v = &mut self.views[i];
                v.hover = hit;
                v.hover_since = Instant::now();
                changed = true;
                // Submit immediately: the hover surface also becomes a native
                // hit target over previously alpha-zero spaces.
                self.paint_view(i);
            }
        }
        if changed {
            self.sync_title_animation();
            self.update_overlay();
        }
    }
    fn sync_title_animation(&mut self) {
        let active = self
            .views
            .iter()
            .any(|v| v.visible && v.hover == 4 && v.title_overflows);
        if active != self.title_animating {
            self.title_animating = active;
            unsafe {
                if active {
                    SetTimer(Some(self.root), 2, 33, None);
                } else {
                    let _ = KillTimer(Some(self.root), 2);
                }
            }
        }
    }
    fn hide_overlay(&mut self) {
        unsafe {
            let _ = ShowWindow(self.overlay.hwnd, SW_HIDE);
        }
        self.overlay.kind = OverlayKind::None;
        if std::mem::take(&mut self.overlay.dragging) {
            unsafe {
                let _ = ReleaseCapture();
            }
        }
    }
    fn show_overlay(&mut self, index: usize, kind: OverlayKind, anchor: Option<Rect>) {
        unsafe {
            let v = &self.views[index];
            let scale = v.scale;
            let (width, height) = if kind == OverlayKind::Seek {
                (
                    unit(f64::from(SEEK_WIDTH), scale).min(v.display.bounds.width()),
                    unit(f64::from(SEEK_HEIGHT), scale),
                )
            } else if let OverlayKind::Text(text) = &kind {
                (
                    (paint::measure_plain(text, 12., scale) + unit(24., scale))
                        .min(v.display.bounds.width()),
                    unit(34., scale),
                )
            } else {
                return;
            };
            let owner = window_rect(v.hwnd);
            let anchor_x = anchor.map_or(v.boxes.media.left, |rect| {
                rect.left + (rect.width() - width) / 2
            });
            let x = (owner.left + anchor_x).clamp(
                v.display.bounds.left,
                (v.display.bounds.right - width).max(v.display.bounds.left),
            );
            let mut y = owner.top - height - unit(6., scale);
            if y < v.display.bounds.top {
                y = owner.bottom + unit(6., scale);
            }
            if self.overlay.kind != kind
                || self.overlay.target != v.hwnd
                || self.overlay.source != self.state.media.source
                || self.overlay.title != self.state.media.title
            {
                self.overlay.pending_seek = None;
                self.overlay.preview = self.state.media.position_now();
                self.overlay.source = self.state.media.source.clone();
                self.overlay.title = self.state.media.title.clone();
            }
            self.overlay.kind = kind;
            self.overlay.target = v.hwnd;
            self.overlay.width = width;
            self.overlay.height = height;
            self.overlay.scale = scale;
            let _ = SetLayeredWindowAttributes(self.overlay.hwnd, COLORREF(0), 255, LWA_ALPHA);
            let region = CreateRoundRectRgn(
                0,
                0,
                width + 1,
                height + 1,
                unit(10., scale),
                unit(10., scale),
            );
            if SetWindowRgn(self.overlay.hwnd, Some(region), false) == 0 {
                let _ = DeleteObject(region.into());
            }
            let _ = SetWindowPos(
                self.overlay.hwnd,
                Some(HWND_TOPMOST),
                x,
                y,
                width,
                height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            let _ = InvalidateRect(Some(self.overlay.hwnd), None, false);
        }
    }
    fn update_overlay(&mut self) {
        let media = &self.state.media;
        if self.overlay.kind == OverlayKind::Seek
            && (!media.seek
                || self.overlay.source != media.source
                || self.overlay.title != media.title)
        {
            self.hide_overlay();
        }
        if self.overlay.pending_seek.is_some_and(|sent| {
            sent.elapsed() >= Duration::from_millis(900)
                || self.state.media.position_now().abs_diff(self.overlay.preview) < 750
        }) {
            self.overlay.pending_seek = None;
        }
        if self.press.is_some()
            || (self.overlay.kind != OverlayKind::None
                && !self
                    .views
                    .iter()
                    .any(|v| v.hwnd == self.overlay.target && v.visible))
        {
            self.hide_overlay();
            return;
        }
        if self.overlay.dragging {
            native::popup_front(self.overlay.hwnd);
            return;
        }
        let mut cursor = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut cursor);
        }
        let over_popup = if self.overlay.kind == OverlayKind::Seek {
            let r = window_rect(self.overlay.hwnd);
            cursor.x >= r.left && cursor.x < r.right && cursor.y >= r.top && cursor.y < r.bottom
        } else {
            false
        };
        if over_popup {
            native::popup_front(self.overlay.hwnd);
            unsafe {
                let _ = InvalidateRect(Some(self.overlay.hwnd), None, false);
            }
            return;
        }
        // Keep the seek popup open while crossing the small gap from the media.
        if self.overlay.kind == OverlayKind::Seek {
            if let Some(v) = self
                .views
                .iter()
                .find(|v| v.hwnd == self.overlay.target && v.visible)
            {
                let owner = window_rect(v.hwnd);
                let popup = window_rect(self.overlay.hwnd);
                let media = Rect {
                    left: owner.left + v.boxes.cover.left.min(v.boxes.media.left),
                    right: owner.left + v.boxes.cover.right.max(v.boxes.media.right),
                    top: owner.top + v.boxes.cover.top.min(v.boxes.media.top),
                    bottom: owner.top + v.boxes.cover.bottom.max(v.boxes.media.bottom),
                };
                let gap = if popup.bottom <= media.top {
                    Rect {
                        left: popup.left.min(media.left),
                        right: popup.right.max(media.right),
                        top: popup.bottom,
                        bottom: media.top,
                    }
                } else {
                    Rect {
                        left: popup.left.min(media.left),
                        right: popup.right.max(media.right),
                        top: media.bottom,
                        bottom: popup.top,
                    }
                };
                if gap.contains(cursor.x, cursor.y) {
                    native::popup_front(self.overlay.hwnd);
                    return;
                }
            }
        }
        let hovered = self
            .views
            .iter()
            .enumerate()
            .find(|(_, v)| {
                let r = window_rect(v.hwnd);
                v.visible
                    && cursor.x >= r.left
                    && cursor.x < r.right
                    && cursor.y >= r.top
                    && cursor.y < r.bottom
                    && (self.cfg().theme != 12 || native::pointer_reaches(v.hwnd, cursor))
            })
            .map(|(i, _)| i);
        if let Some(i) = hovered {
            let v = &self.views[i];
            let box_ = window_rect(v.hwnd);
            let hit = self.hit(i, cursor.x - box_.left, cursor.y - box_.top);
            if !self.cfg().floating && self.expanded && hit == 4 && self.state.media.seek {
                self.show_overlay(i, OverlayKind::Seek, None);
                return;
            }
            if self.views[i].hover_since.elapsed() > Duration::from_millis(400) {
                let boxes = &v.boxes;
                let tooltip = match hit {
                    1 => Some(("Anterior".into(), boxes.previous)),
                    2 => Some((
                        if self.state.media.playing { "Pausar" } else { "Reproduzir" }.into(),
                        boxes.play,
                    )),
                    3 => Some(("Próxima".into(), boxes.next)),
                    DRAG_GRIP => Some(("Arraste para mover o MiniBar".into(), boxes.drag_grip)),
                    SIZE_TOGGLE => Some((
                        if self.expanded { "Recolher controles" } else { "Expandir controles" }.into(),
                        boxes.size_toggle,
                    )),
                    5 => Some((
                        if self.state.battery_error {
                            "Não foi possível consultar a bateria dos dispositivos."
                        } else {
                            "Nenhum dispositivo Bluetooth ou USB compatível com leitura de bateria foi detectado."
                        }
                        .into(),
                        boxes.battery,
                    )),
                    id if id >= BATTERY_HIT_START => {
                        let device = (id - BATTERY_HIT_START) as usize;
                        let config = self.cfg();
                        let count = self.state.batteries.len().min(4);
                        self.state.batteries.get(device).map(|battery| {
                            let level = battery.percent.map_or_else(
                                || "Bateria indisponível".to_owned(),
                                |percent| format!("{percent}%"),
                            );
                            let cell = v.battery_cell(device, count, config.floating && config.vertical);
                            (format!("{} · {level}", battery.name), cell)
                        })
                    }
                    _ => None,
                };
                if let Some((text, anchor)) = tooltip {
                    self.show_overlay(i, OverlayKind::Text(text), Some(anchor));
                    return;
                }
            }
        }
        self.hide_overlay();
    }
    fn paint_overlay(&self) {
        let o = &self.overlay;
        let t = theme::choose(self.cfg().theme, self.state.media.artwork.as_deref());
        paint::buffered(o.hwnd, o.width, o.height, o.scale, |c| {
            c.fill(
                Rect {
                    left: 0,
                    top: 0,
                    right: o.width,
                    bottom: o.height,
                },
                t.surface,
            );
            c.round(
                Rect {
                    left: 0,
                    top: 0,
                    right: o.width,
                    bottom: o.height,
                },
                t.surface,
                t.border,
                unit(10., o.scale),
            );
            match &o.kind {
                OverlayKind::Text(text) => c.text(
                    Rect {
                        left: unit(10., o.scale),
                        top: 0,
                        right: o.width - unit(10., o.scale),
                        bottom: o.height,
                    },
                    text,
                    12.,
                    t.text,
                    false,
                    false,
                    false,
                ),
                OverlayKind::Seek => {
                    let (left, right) = o.seek_edges();
                    let value = if o.dragging || o.pending_seek.is_some() {
                        o.preview
                    } else {
                        self.state.media.position_now()
                    };
                    self.paint_timeline(
                        c, &t, Rect { left, right, top: 0, bottom: o.height },
                        value, o.dragging, false,
                    );
                }
                OverlayKind::None => {}
            }
        });
    }
    fn paint_timeline(
        &self,
        c: &paint::Canvas,
        t: &theme::Theme,
        area: Rect,
        value: i64,
        dragging: bool,
        inline: bool,
    ) {
        let scale = c.scale;
        let center = area.top + unit(if inline { 11. } else { 42. }, scale);
        let rail_height = unit(if dragging { 8. } else { 6. }, scale);
        let rail = Rect {
            top: center - rail_height / 2,
            bottom: center - rail_height / 2 + rail_height,
            ..area
        };
        let duration = self.state.media.duration.max(1);
        let value = value.clamp(0, duration);
        let thumb = area.left + (area.width() as f64 * value as f64 / duration as f64).round() as i32;
        let track = theme::mix(t.surface, t.text, 0.24);
        c.smooth_pill(rail, track);
        if thumb > area.left {
            c.smooth_pill(Rect { right: thumb, ..rail }, t.accent);
        }
        let radius = unit(if dragging { 8. } else { 6. }, scale);
        let marker = Rect {
            left: thumb - radius,
            right: thumb + radius,
            top: center - radius,
            bottom: center + radius,
        };
        c.smooth_pill(marker, if dragging { t.accent } else { t.text });
        if dragging {
            let inset = unit(2., scale);
            c.smooth_pill(
                Rect {
                    left: marker.left + inset,
                    right: marker.right - inset,
                    top: marker.top + inset,
                    bottom: marker.bottom - inset,
                },
                t.text,
            );
        }
        let top = area.top + unit(if inline { 22. } else { 8. }, scale);
        let label = Rect { top, bottom: top + unit(20., scale), ..area };
        c.text(label, &crate::model::time(value), 11., t.text, true, false, false);
        let total = crate::model::time(duration);
        c.text(
            Rect {
                left: label.right - paint::measure_plain(&total, 11., scale) - unit(2., scale),
                ..label
            },
            &total, 11., t.detail, false, false, false,
        );
    }

    fn timeline_position(&self, x: i32, left: i32, right: i32) -> i64 {
        let fraction = ((x - left) as f64 / (right - left).max(1) as f64).clamp(0., 1.);
        (fraction * self.state.media.duration as f64).round() as i64
    }

    fn seek_preview(&mut self, x: i32) {
        let (left, right) = self.overlay.seek_edges();
        self.overlay.preview = self.timeline_position(x, left, right);
        unsafe {
            let _ = InvalidateRect(Some(self.overlay.hwnd), None, false);
        }
    }
    fn click(&mut self, hit: i32) {
        if hit == SIZE_TOGGLE {
            self.expanded = !self.expanded;
            self.refresh_layout();
            return;
        }
        let media = &self.state.media;
        let command = match hit {
            1 if media.previous => Some(Command::Previous),
            2 if media.toggle => {
                if media.playing {
                    self.manual_pause = Some((media.key(), Instant::now()));
                } else {
                    self.manual_pause = None;
                }
                Some(Command::Toggle)
            }
            3 if media.next => Some(Command::Next),
            4 if !media.source.is_empty() => Some(Command::Open {
                source: media.source.clone(),
                title: media.title.clone(),
                context: format!("{}\u{1f}{}", media.artist, media.album),
                advertisement: crate::model::is_advertisement(&media.title, &media.artist),
            }),
            _ => None,
        };
        if let Some(command) = command {
            let _ = self.commands.try_send(command);
        }
    }
    fn message(&mut self, hwnd: HWND, msg: u32, _wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        unsafe {
            if msg == self.taskbar_created {
                self.tray(NIM_ADD);
                self.last_display_scan = Instant::now() - Duration::from_secs(2);
                return Some(LRESULT(0));
            }
            if msg == TRAY {
                if lp.0 as u32 == WM_RBUTTONUP
                    || lp.0 as u32 == WM_LBUTTONUP
                    || lp.0 as u32 == WM_CONTEXTMENU
                {
                    self.menu();
                }
                return Some(LRESULT(0));
            }
            if msg == WM_CLOSE {
                self.close();
                return Some(LRESULT(0));
            }
            if msg == WM_TIMER && hwnd == self.root {
                if _wp.0 == 3 {
                    self.transparent_hover();
                    return Some(LRESULT(0));
                }
                if _wp.0 == 2 {
                    for v in &self.views {
                        if v.visible && v.hover == 4 && v.title_overflows {
                            let _ = InvalidateRect(Some(v.hwnd), None, false);
                        }
                    }
                    return Some(LRESULT(0));
                }
                self.tick();
                return Some(LRESULT(0));
            }
            if msg == WM_DISPLAYCHANGE {
                self.last_display_scan = Instant::now() - Duration::from_secs(2);
                return Some(LRESULT(0));
            }
            if msg == WM_SETTINGCHANGE
                || msg == WM_THEMECHANGED
                || msg == WM_DWMCOLORIZATIONCOLORCHANGED
            {
                if theme::refresh_windows(true) && self.cfg().theme == 11 {
                    for v in &self.views {
                        let _ = InvalidateRect(Some(v.hwnd), None, false);
                    }
                    let _ = InvalidateRect(Some(self.overlay.hwnd), None, false);
                }
                if let Ok(instance) = GetModuleHandleW(None) {
                    if let Ok(icon) = LoadIconW(
                        Some(instance.into()),
                        PCWSTR(if native::light_taskbar() {
                            3usize
                        } else {
                            2usize
                        } as *const u16),
                    ) {
                        self.tray_icon = icon;
                        self.tray(NIM_MODIFY);
                    }
                }
            }
            if hwnd == self.overlay.hwnd {
                match msg {
                    WM_PAINT => {
                        self.paint_overlay();
                        return Some(LRESULT(0));
                    }
                    WM_MOUSEMOVE => {
                        let (x, y) = point(lp);
                        let hand = self.overlay.dragging || self.overlay.seek_hit(x, y);
                        if let Ok(cursor) = LoadCursorW(None, if hand { IDC_HAND } else { IDC_ARROW }) {
                            SetCursor(Some(cursor));
                        }
                        if self.overlay.dragging {
                            self.seek_preview(x);
                        }
                        return Some(LRESULT(0));
                    }
                    WM_LBUTTONDOWN if self.overlay.seek_hit(point(lp).0, point(lp).1) => {
                        self.overlay.pending_seek = None;
                        self.overlay.dragging = true;
                        SetCapture(hwnd);
                        self.seek_preview(point(lp).0);
                        return Some(LRESULT(0));
                    }
                    WM_LBUTTONUP if self.overlay.dragging => {
                        self.seek_preview(point(lp).0);
                        self.overlay.dragging = false;
                        let _ = ReleaseCapture();
                        if self
                            .commands
                            .try_send(Command::Seek {
                                source: self.overlay.source.clone(),
                                title: self.overlay.title.clone(),
                                ms: self.overlay.preview,
                            })
                            .is_ok()
                        {
                            self.overlay.pending_seek = Some(Instant::now());
                        }
                        return Some(LRESULT(0));
                    }
                    WM_CAPTURECHANGED => {
                        self.overlay.dragging = false;
                        let _ = InvalidateRect(Some(hwnd), None, false);
                        return Some(LRESULT(0));
                    }
                    _ => {}
                }
                return None;
            }
            let index = self.views.iter().position(|v| v.hwnd == hwnd)?;
            match msg {
                WM_PAINT => {
                    self.paint_view(index);
                    Some(LRESULT(0))
                }
                WM_RBUTTONUP | WM_CONTEXTMENU => {
                    self.menu();
                    Some(LRESULT(0))
                }
                WM_MOUSEMOVE => {
                    let (x, y) = point(lp);
                    let hit = self.hit(index, x, y);
                    if self.views[index].hover != hit {
                        self.views[index].hover = hit;
                        self.views[index].hover_since = Instant::now();
                        let _ = InvalidateRect(Some(hwnd), None, false);
                        self.sync_title_animation();
                    }
                    let enabled = match hit {
                        1 => self.state.media.previous,
                        2 => self.state.media.toggle,
                        3 => self.state.media.next,
                        4 => !self.state.media.source.is_empty(),
                        SIZE_TOGGLE | INLINE_SEEK => true,
                        _ => false,
                    };
                    let moving = self.press.as_ref().is_some_and(|press| {
                        press.hwnd == hwnd && press.hit == DRAG_GRIP
                    });
                    let cursor_type = if hit == DRAG_GRIP || moving {
                        IDC_SIZEALL
                    } else if enabled || self.press.as_ref().is_some_and(|press| press.hit == INLINE_SEEK) {
                        IDC_HAND
                    } else {
                        IDC_ARROW
                    };
                    if let Ok(cursor) = LoadCursorW(None, cursor_type) {
                        SetCursor(Some(cursor));
                    }
                    if self.press.as_ref().is_some_and(|press| press.hwnd == hwnd && press.hit == INLINE_SEEK) {
                        let area = self.views[index].boxes.seek;
                        let value = self.timeline_position(x, area.left, area.right);
                        if let Some(seek) = &mut self.inline_seek {
                            seek.preview = value;
                            let _ = InvalidateRect(Some(hwnd), None, false);
                        }
                        return Some(LRESULT(0));
                    }
                    let mut cursor = POINT::default();
                    let _ = GetCursorPos(&mut cursor);
                    let floating = self.cfg().floating;
                    if let Some(press) = &mut self.press {
                        if press.hwnd == hwnd {
                            let dx = cursor.x - press.start.x;
                            let dy = cursor.y - press.start.y;
                            if dx.abs() > 5 || dy.abs() > 5 {
                                press.dragged = true;
                            }
                            if press.dragged && floating && matches!(press.hit, 0 | 4 | DRAG_GRIP) {
                                self.hide_overlay();
                                let press = self.press.as_ref().unwrap();
                                let _ = SetWindowPos(
                                    hwnd,
                                    None,
                                    press.origin.x + dx,
                                    press.origin.y + dy,
                                    0,
                                    0,
                                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                                );
                            }
                        }
                    }
                    self.update_overlay();
                    Some(LRESULT(0))
                }
                WM_LBUTTONDOWN => {
                    let mut p = POINT::default();
                    let _ = GetCursorPos(&mut p);
                    let box_ = window_rect(hwnd);
                    let (x, y) = point(lp);
                    let hit = self.hit(index, x, y);
                    if hit == INLINE_SEEK {
                        let area = self.views[index].boxes.seek;
                        self.inline_seek = Some(InlineSeek {
                            source: self.state.media.source.clone(),
                            key: self.state.media.key(),
                            preview: self.timeline_position(x, area.left, area.right),
                            sent: None,
                        });
                        self.hide_overlay();
                    }
                    self.press = Some(Press {
                        hwnd,
                        hit,
                        start: p,
                        origin: POINT {
                            x: box_.left,
                            y: box_.top,
                        },
                        dragged: false,
                    });
                    SetCapture(hwnd);
                    let _ = InvalidateRect(Some(hwnd), None, false);
                    Some(LRESULT(0))
                }
                WM_LBUTTONUP => {
                    let press = self.press.take();
                    let _ = ReleaseCapture();
                    if let Some(press) = press {
                        if press.hit == INLINE_SEEK {
                            let area = self.views[index].boxes.seek;
                            let value = self.timeline_position(point(lp).0, area.left, area.right);
                            if let Some(mut seek) = self.inline_seek.take() {
                                if area.width() > 0
                                    && self.state.media.seek
                                    && seek.key == self.state.media.key()
                                    && seek.source == self.state.media.source
                                    && self.commands.try_send(Command::Seek {
                                        source: seek.source.clone(),
                                        title: self.state.media.title.clone(),
                                        ms: value,
                                    }).is_ok()
                                {
                                    seek.preview = value;
                                    seek.sent = Some(Instant::now());
                                    self.inline_seek = Some(seek);
                                }
                            }
                        } else if press.dragged && self.cfg().floating {
                            let r = window_rect(hwnd);
                            let mut cfg = self.cfg();
                            cfg.x = Some(r.left);
                            cfg.y = Some(r.top);
                            let _ = cfg.save();
                            *self.config.lock().unwrap_or_else(|e| e.into_inner()) = cfg;
                        } else if !press.dragged && press.hit == self.hit(index, point(lp).0, point(lp).1) {
                            self.click(press.hit);
                        }
                    }
                    let _ = InvalidateRect(Some(hwnd), None, false);
                    Some(LRESULT(0))
                }
                WM_CAPTURECHANGED => {
                    if self.press.as_ref().is_some_and(|press| press.hit == INLINE_SEEK) {
                        self.inline_seek = None;
                    }
                    self.press = None;
                    let _ = InvalidateRect(Some(hwnd), None, false);
                    Some(LRESULT(0))
                }
                WM_DPICHANGED => {
                    self.tick();
                    Some(LRESULT(0))
                }
                _ => None,
            }
        }
    }
    fn menu(&mut self) {
        unsafe {
            self.hide_overlay();
            let config = self.cfg();
            let Ok(root) = CreatePopupMenu() else {
                return;
            };
            let Ok(position) = CreatePopupMenu() else {
                let _ = DestroyMenu(root);
                return;
            };
            let Ok(show) = CreatePopupMenu() else {
                let _ = DestroyMenu(root);
                return;
            };
            let Ok(themes) = CreatePopupMenu() else {
                let _ = DestroyMenu(root);
                return;
            };
            fn add(menu: HMENU, id: usize, label: &str, checked: bool, enabled: bool) {
                unsafe {
                    let label = winrt::wide(label);
                    let _ = AppendMenuW(
                        menu,
                        MF_STRING
                            | if checked { MF_CHECKED } else { MF_UNCHECKED }
                            | if enabled { MF_ENABLED } else { MF_GRAYED },
                        id,
                        PCWSTR(label.as_ptr()),
                    );
                }
            }
            add(
                position,
                101,
                "Fixar à esquerda",
                !config.floating && !config.dock_right,
                true,
            );
            add(
                position,
                102,
                "Fixar à direita",
                !config.floating && config.dock_right,
                true,
            );
            add(
                position,
                103,
                "Solto na tela (arrastar)",
                config.floating,
                true,
            );
            add(
                position,
                104,
                "Layout vertical (solto)",
                config.vertical,
                config.floating,
            );
            add(
                position,
                105,
                "Atrás das janelas (solto)",
                config.behind,
                config.floating,
            );
            add(
                position,
                106,
                "Jogar para trás (fixo)",
                config.dock_behind,
                !config.floating,
            );
            add(
                show,
                201,
                "Controles de mídia",
                config.media_visible,
                config.battery_visible,
            );
            add(
                show,
                202,
                "Bateria dos dispositivos",
                config.battery_visible,
                config.media_visible,
            );
            add(
                show,
                203,
                "Ocultar em tela cheia (fixo)",
                config.hide_in_full_screen,
                !config.floating,
            );
            add(
                show,
                204,
                "Exibir letra da faixa",
                config.show_track_lyrics,
                true,
            );
            add(
                show,
                205,
                "Uniformizar tamanho nos monitores",
                config.uniform_monitor_size,
                !config.floating,
            );
            for (i, t) in theme::THEMES.iter().enumerate() {
                add(themes, 300 + i, t.name, config.theme == i, true);
            }
            let _ = AppendMenuW(root, MF_POPUP, position.0 as usize, w!("Posição"));
            let _ = AppendMenuW(root, MF_POPUP, show.0 as usize, w!("Exibir"));
            let _ = AppendMenuW(root, MF_POPUP, themes.0 as usize, w!("Tema"));
            if let Ok(size) = CreatePopupMenu() {
                add(size, 501, "Compacto", config.compact, true);
                add(size, 502, "Grande", !config.compact, true);
                if AppendMenuW(root, MF_POPUP, size.0 as usize, w!("Tamanho")).is_err() {
                    let _ = DestroyMenu(size);
                }
            }
            let _ = AppendMenuW(root, MF_SEPARATOR, 0, None);
            add(
                root,
                401,
                "Iniciar com o Windows",
                native::startup_registered(),
                true,
            );
            add(root, 999, "Encerrar MiniBar", false, true);
            let mut point = POINT::default();
            let _ = GetCursorPos(&mut point);
            let previous_foreground = GetForegroundWindow();
            let _ = SetForegroundWindow(self.root);
            let id = TrackPopupMenuEx(
                root,
                (TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY).0,
                point.x,
                point.y,
                self.root,
                None,
            )
            .0 as u32;
            let _ = PostMessageW(Some(self.root), WM_NULL, WPARAM(0), LPARAM(0));
            let _ = DestroyMenu(root);
            if id != 0
                && GetForegroundWindow() == self.root
                && !previous_foreground.0.is_null()
                && previous_foreground != self.root
            {
                let _ = SetForegroundWindow(previous_foreground);
            }
            if id == 0 {
                return;
            }
            if id == 999 {
                self.close();
                return;
            }
            if id == 401 {
                if native::set_startup(!native::startup_registered()).is_err() {
                    MessageBoxW(
                        Some(self.root),
                        w!("Não foi possível alterar a inicialização desta cópia."),
                        w!("MiniBar"),
                        MB_ICONINFORMATION,
                    );
                }
                return;
            }
            let mut c = config;
            match id {
                101 => {
                    c.floating = false;
                    c.dock_right = false;
                }
                102 => {
                    c.floating = false;
                    c.dock_right = true;
                }
                103 => {
                    c.floating = true;
                    let r = window_rect(self.root);
                    c.x = Some(r.left);
                    c.y = Some(r.top);
                }
                104 => c.vertical = !c.vertical,
                105 => c.behind = !c.behind,
                106 => c.dock_behind = !c.dock_behind,
                201 => c.media_visible = !c.media_visible,
                202 => c.battery_visible = !c.battery_visible,
                203 => c.hide_in_full_screen = !c.hide_in_full_screen,
                205 => c.uniform_monitor_size = !c.uniform_monitor_size,
                204 => c.show_track_lyrics = !c.show_track_lyrics,
                501 => c.compact = true,
                502 => c.compact = false,
                300..=312 => c.theme = (id - 300) as usize,
                _ => {}
            }
            self.apply_config(c);
        }
    }

    fn apply_config(&mut self, config: Config) {
        let _ = config.save();
        *self.config.lock().unwrap_or_else(|e| e.into_inner()) = config;
        self.refresh_layout();
    }

    fn refresh_layout(&mut self) {
        self.hide_overlay();
        self.last_display_scan = Instant::now() - Duration::from_secs(2);
        self.tick();
        for view in &self.views {
            unsafe {
                let _ = InvalidateRect(Some(view.hwnd), None, false);
            }
        }
    }
    fn close(&mut self) {
        if !self.running {
            return;
        }
        self.running = false;
        self.stop.store(true, Ordering::Relaxed);
        self.hide_overlay();
        self.tray(NIM_DELETE);
        unsafe {
            let _ = KillTimer(Some(self.root), 1);
            let _ = KillTimer(Some(self.root), 3);
            for v in &self.views {
                let _ = DestroyWindow(v.hwnd);
            }
            let _ = DestroyWindow(self.overlay.hwnd);
            PostQuitMessage(0);
        }
    }
}
