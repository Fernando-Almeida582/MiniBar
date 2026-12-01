use crate::{
    layout::{Rect, Slot},
    winrt,
};
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::{Registry::*, Threading::*},
        UI::WindowsAndMessaging::*,
    },
    core::{BOOL, w},
};
#[derive(Clone, Debug)]
pub struct Display {
    pub handle: isize,
    pub bounds: Rect,
    pub work: Rect,
    pub primary: bool,
}
pub type SpaceCache = Arc<Mutex<HashMap<isize, Vec<(i32, i32)>>>>;
pub fn rect(r: RECT) -> Rect {
    Rect {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    }
}
pub fn displays() -> Vec<Display> {
    unsafe {
        unsafe extern "system" fn callback(
            monitor: HMONITOR,
            _: HDC,
            _: *mut RECT,
            param: LPARAM,
        ) -> BOOL {
            unsafe {
                let out = &mut *(param.0 as *mut Vec<Display>);
                let mut info = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if GetMonitorInfoW(monitor, &mut info).as_bool() {
                    out.push(Display {
                        handle: monitor.0 as isize,
                        bounds: rect(info.rcMonitor),
                        work: rect(info.rcWork),
                        primary: info.dwFlags & 1 != 0,
                    });
                }
                TRUE
            }
        }
        let mut out: Vec<Display> = Vec::new();
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(callback),
            LPARAM(&mut out as *mut _ as isize),
        );
        out.sort_by_key(|d| !d.primary);
        out
    }
}
pub fn taskbar(display: &Display) -> HWND {
    unsafe {
        if display.primary {
            return FindWindowW(w!("Shell_TrayWnd"), None).unwrap_or_default();
        }
        let mut after = HWND::default();
        loop {
            let Ok(next) = FindWindowExW(None, Some(after), w!("Shell_SecondaryTrayWnd"), None)
            else {
                return HWND::default();
            };
            if next.0.is_null() {
                return next;
            }
            if MonitorFromWindow(next, MONITOR_DEFAULTTONEAREST).0 as isize == display.handle {
                return next;
            }
            after = next;
        }
    }
}
pub fn fullscreen(own: HWND, display: &Display) -> bool {
    unsafe {
        let foreground = GetForegroundWindow();
        if foreground.0.is_null()
            || foreground == own
            || foreground == GetShellWindow()
            || !IsWindowVisible(foreground).as_bool()
            || IsIconic(foreground).as_bool()
        {
            return false;
        }
        let mut cloaked = 0u32;
        if DwmGetWindowAttribute(
            foreground,
            DWMWA_CLOAKED,
            (&mut cloaked as *mut u32).cast(),
            4,
        )
        .is_ok()
            && cloaked != 0
        {
            return false;
        }
        let mut r = RECT::default();
        let raw = GetWindowRect(foreground, &mut r).is_ok()
            && crate::layout::covers(rect(r), display.bounds);
        let visible = DwmGetWindowAttribute(
            foreground,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&mut r as *mut RECT).cast(),
            std::mem::size_of::<RECT>() as u32,
        )
        .is_ok()
            && crate::layout::covers(rect(r), display.bounds);
        (raw || visible) && !shell_surface(foreground)
    }
}
pub fn shell_surface(hwnd: HWND) -> bool {
    unsafe {
        let mut class = [0u16; 128];
        let n = GetClassNameW(hwnd, &mut class);
        let class = String::from_utf16_lossy(&class[..n.max(0) as usize]);
        if [
            "Progman",
            "WorkerW",
            "Shell_TrayWnd",
            "Shell_SecondaryTrayWnd",
            "DV2ControlHost",
            "ImmersiveLauncher",
        ]
        .contains(&class.as_str())
        {
            return true;
        }
        start_surface(hwnd)
    }
}
pub fn start_surface(hwnd: HWND) -> bool {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let mut path = [0u16; 1024];
        let mut size = path.len() as u32;
        let ok = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(path.as_mut_ptr()),
            &mut size,
        )
        .is_ok();
        let _ = CloseHandle(process);
        if !ok {
            return false;
        }
        let name = String::from_utf16_lossy(&path[..size as usize])
            .rsplit('\\')
            .next()
            .unwrap_or("")
            .to_lowercase();
        [
            "startmenuexperiencehost.exe",
            "shellexperiencehost.exe",
            "shellhost.exe",
            "searchhost.exe",
            "searchapp.exe",
            "searchui.exe",
        ]
        .contains(&name.as_str())
    }
}
pub fn place(
    hwnd: HWND,
    display: &Display,
    width: i32,
    height: i32,
    scale: f64,
    slot: Option<Slot>,
    right: bool,
    behind: bool,
) {
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        let margin = (8. * scale) as i32;
        let bounds = display.bounds;
        let work = display.work;
        let x = slot.map(|s| s.x).unwrap_or_else(|| {
            if right {
                work.right - width - margin
            } else {
                work.left + margin
            }
        });
        let in_bar = work.bottom < bounds.bottom && slot.is_some();
        let mut y = if in_bar {
            work.bottom + (bounds.bottom - work.bottom - height) / 2
        } else {
            work.bottom - height - margin
        };
        let foreground = GetForegroundWindow();
        if behind
            || (start_surface(foreground)
                && MonitorFromWindow(foreground, MONITOR_DEFAULTTONEAREST).0 as isize
                    == display.handle)
        {
            y = work.bottom - height - (4. * scale) as i32;
        }
        let after = if behind { HWND_NOTOPMOST } else { HWND_TOPMOST };
        let _ = SetWindowPos(
            hwnd,
            Some(after),
            x,
            y,
            width,
            height,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        if behind
            && !foreground.0.is_null()
            && foreground != hwnd
            && !shell_surface(foreground)
            && GetWindowLongW(foreground, GWL_EXSTYLE) & WS_EX_TOPMOST.0 as i32 == 0
        {
            let _ = SetWindowPos(
                hwnd,
                Some(foreground),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }
}
pub fn popup_front(hwnd: HWND) {
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE,
        );
    }
}
// Alpha-zero pixels do not receive mouse messages. Check the native stacking
// order before a geometry-based hover, so covered widgets never react through
// another window. No hooks or synthetic mouse events are used.
pub fn pointer_reaches(hwnd: HWND, point: POINT) -> bool {
    unsafe {
        if WindowFromPoint(point) == hwnd {
            return true;
        }
        let Ok(mut current) = GetTopWindow(None) else {
            return false;
        };
        for _ in 0..512 {
            if current == hwnd {
                return true;
            }
            if IsWindowVisible(current).as_bool() && !IsIconic(current).as_bool() {
                let mut rect = RECT::default();
                if GetWindowRect(current, &mut rect).is_ok()
                    && point.x >= rect.left
                    && point.x < rect.right
                    && point.y >= rect.top
                    && point.y < rect.bottom
                {
                    let mut cloaked = 0u32;
                    let _ = DwmGetWindowAttribute(
                        current,
                        DWMWA_CLOAKED,
                        (&mut cloaked as *mut u32).cast(),
                        std::mem::size_of::<u32>() as u32,
                    );
                    if cloaked == 0 {
                        return false;
                    }
                }
            }
            let Ok(next) = GetWindow(current, GW_HWNDNEXT) else {
                return false;
            };
            if next.0.is_null() {
                return false;
            }
            current = next;
        }
        false
    }
}
pub fn scan_spaces(cache: SpaceCache, stop: Arc<AtomicBool>) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        unsafe {
            let _ = windows::Win32::System::WinRT::RoInitialize(
                windows::Win32::System::WinRT::RO_INIT_MULTITHREADED,
            );
        }
        let mut next = Instant::now();
        while !stop.load(Ordering::Relaxed) {
            if Instant::now() >= next {
                next = Instant::now() + Duration::from_secs(3);
                let mut present = Vec::new();
                for display in displays() {
                    let bar = taskbar(&display);
                    if bar.0.is_null() {
                        continue;
                    }
                    present.push(display.handle);
                    if let Ok(intervals) = crate::source::taskbar_intervals(bar, &stop) {
                        if !intervals.is_empty() {
                            cache
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .insert(display.handle, intervals);
                        }
                    }
                }
                cache
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .retain(|key, _| present.contains(key));
            }
            thread::sleep(Duration::from_millis(100));
        }
        unsafe {
            windows::Win32::System::WinRT::RoUninitialize();
        }
    })
}
pub fn startup_registered() -> bool {
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
            Some(0),
            KEY_READ,
            &mut key,
        )
        .is_err()
        {
            return false;
        }
        let mut size = 0;
        let exists = RegQueryValueExW(key, w!("MiniBar"), None, None, None, Some(&mut size))
            .is_ok()
            || RegQueryValueExW(key, w!("MeuPlayer"), None, None, None, Some(&mut size)).is_ok();
        let _ = RegCloseKey(key);
        exists
    }
}
pub fn set_startup(enable: bool) -> windows::core::Result<()> {
    unsafe {
        let mut key = HKEY::default();
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
            Some(0),
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut key,
            None,
        )
        .ok()?;
        let result = if enable {
            let path = std::env::current_exe().map_err(|_| windows::core::Error::from_thread())?;
            let command = winrt::wide(&format!("\"{}\"", path.display()));
            let bytes =
                std::slice::from_raw_parts(command.as_ptr().cast::<u8>(), command.len() * 2);
            RegSetValueExW(key, w!("MiniBar"), Some(0), REG_SZ, Some(bytes)).ok()
        } else {
            let _ = RegDeleteValueW(key, w!("MiniBar"));
            Ok(())
        };
        let _ = RegDeleteValueW(key, w!("MeuPlayer"));
        let _ = RegCloseKey(key);
        result
    }
}
pub fn light_taskbar() -> bool {
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            Some(0),
            KEY_READ,
            &mut key,
        )
        .is_err()
        {
            return false;
        }
        let mut value = 0u32;
        let mut size = 4;
        let _ = RegQueryValueExW(
            key,
            w!("SystemUsesLightTheme"),
            None,
            None,
            Some((&mut value as *mut u32).cast()),
            Some(&mut size),
        );
        let _ = RegCloseKey(key);
        value == 1
    }
}
pub fn taskbar_colors() -> (bool, Option<u32>) {
    fn read(path: windows::core::PCWSTR, name: windows::core::PCWSTR) -> Option<u32> {
        unsafe {
            let mut value = 0u32;
            let mut size = 4;
            let status = RegGetValueW(
                HKEY_CURRENT_USER,
                path,
                name,
                RRF_RT_REG_DWORD,
                None,
                Some((&mut value as *mut u32).cast()),
                Some(&mut size),
            );
            (status == ERROR_SUCCESS && size == 4).then_some(value)
        }
    }
    let path = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    let light = light_taskbar();
    let colored = read(path, w!("ColorPrevalence")) == Some(1);
    let accent_path = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Accent");
    let color = if colored && !light {
        read(accent_path, w!("StartColorMenu"))
            .or_else(|| read(accent_path, w!("AccentColorMenu")))
            .map(|abgr| 0xFF000000 | ((abgr & 255) << 16) | (abgr & 0xFF00) | ((abgr >> 16) & 255))
    } else {
        None
    };
    (light, color)
}
