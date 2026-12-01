use crate::{layout, native};
use windows::{
    Win32::{Foundation::*, System::LibraryLoader::GetModuleHandleW, UI::WindowsAndMessaging::*},
    core::{PCWSTR, w},
};

unsafe extern "system" fn test_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

#[test]
fn native_resources_popup_zorder_and_restore() {
    unsafe {
        let instance = GetModuleHandleW(None).unwrap();
        for id in 1..=3 {
            let icon = LoadIconW(Some(instance.into()), PCWSTR(id as *const u16)).unwrap();
            assert!(!icon.0.is_null());
        }
        let class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            hInstance: instance.into(),
            lpfnWndProc: Some(test_proc),
            lpszClassName: w!("MiniBar.Rust.NativeTest"),
            ..Default::default()
        };
        assert_ne!(RegisterClassExW(&class), 0);
        struct Cleanup {
            windows: Vec<HWND>,
            instance: HINSTANCE,
        }
        impl Drop for Cleanup {
            fn drop(&mut self) {
                unsafe {
                    for hwnd in &self.windows {
                        let _ = DestroyWindow(*hwnd);
                    }
                    let _ = UnregisterClassW(w!("MiniBar.Rust.NativeTest"), Some(self.instance));
                }
            }
        }
        let mut cleanup = Cleanup {
            windows: Vec::new(),
            instance: instance.into(),
        };
        for i in 0..2 {
            let hwnd = CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                w!("MiniBar.Rust.NativeTest"),
                w!("MiniBar Rust validation"),
                WS_POPUP | WS_VISIBLE,
                -10000,
                -10000 + i * 100,
                240,
                40,
                None,
                None,
                Some(instance.into()),
                None,
            )
            .unwrap();
            cleanup.windows.push(hwnd);
        }
        let owner = cleanup.windows[0];
        let popup = cleanup.windows[1];
        let foreground = GetForegroundWindow();
        let blank = POINT { x: -9780, y: -9965 };
        assert!(
            native::pointer_reaches(owner, blank),
            "transparent space must remain eligible for hover"
        );
        SetWindowPos(
            popup,
            Some(HWND_TOPMOST),
            -10000,
            -10000,
            240,
            40,
            SWP_NOACTIVATE,
        )
        .unwrap();
        assert!(
            !native::pointer_reaches(owner, blank),
            "covered widget must not react through the covering window"
        );
        SetWindowPos(
            popup,
            Some(HWND_NOTOPMOST),
            -10000,
            -9900,
            240,
            40,
            SWP_NOACTIVATE,
        )
        .unwrap();
        let style = GetWindowLongW(owner, GWL_EXSTYLE);
        SetWindowLongW(owner, GWL_EXSTYLE, style | WS_EX_LAYERED.0 as i32);
        assert!(
            crate::paint::player_buffered(owner, 240, 40, 1., true, |c| {
                c.fill(
                    layout::Rect {
                        left: 12,
                        top: 10,
                        right: 40,
                        bottom: 30,
                    },
                    0xFF50A0F0,
                );
                crate::typography::draw(
                    c.dc,
                    layout::Rect {
                        left: 45,
                        top: 4,
                        right: 220,
                        bottom: 36,
                    },
                    "Segoe UI — título comprido para validar reticências e acentos",
                    12.,
                    1.,
                    crate::paint::rgb(0xFFFFFFFF),
                    true,
                    false,
                )
                .expect("DirectWrite glyph renderer including ellipsis");
            }),
            "per-pixel composition must succeed"
        );
        for _ in 0..3 {
            SetWindowPos(
                owner,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            )
            .unwrap();
            native::popup_front(popup);
            assert_ne!(
                GetWindowLongW(popup, GWL_EXSTYLE) & WS_EX_TOPMOST.0 as i32,
                0
            );
            let mut above = false;
            let mut current = owner;
            for _ in 0..512 {
                let Ok(next) = GetWindow(current, GW_HWNDPREV) else {
                    break;
                };
                if next.0.is_null() {
                    break;
                }
                if next == popup {
                    above = true;
                    break;
                }
                current = next;
            }
            assert!(above, "popup must remain above owner");
        }
        let _ = ShowWindow(owner, SW_SHOWMINNOACTIVE);
        assert!(IsIconic(owner).as_bool());
        let display = native::Display {
            handle: 0,
            primary: false,
            bounds: layout::Rect {
                left: -10000,
                top: -10000,
                right: -8000,
                bottom: -8000,
            },
            work: layout::Rect {
                left: -10000,
                top: -10000,
                right: -8000,
                bottom: -8048,
            },
        };
        native::place(owner, &display, 240, 40, 1., None, false, false);
        assert!(!IsIconic(owner).as_bool());
        assert_eq!(
            GetForegroundWindow(),
            foreground,
            "native UI must not steal focus"
        );
    }
}

#[test]
fn directwrite_marquee_preserves_the_media_clip() {
    use windows::Win32::Graphics::Gdi::*;
    unsafe {
        let dc = CreateCompatibleDC(None);
        assert!(!dc.0.is_null());
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: 120,
                biHeight: -40,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
        let old = SelectObject(dc, bitmap.into());
        std::ptr::write_bytes(bits, 0, 120 * 40 * 4);
        IntersectClipRect(dc, 20, 0, 100, 40);
        let result = crate::typography::draw(
            dc,
            layout::Rect {
                left: -50,
                top: 0,
                right: 500,
                bottom: 40,
            },
            "Texto comprido que rola sem atingir os controles do player",
            11.,
            1.,
            crate::paint::rgb(0xFFFFFFFF),
            true,
            false,
        );
        let _ = GdiFlush();
        let pixels = std::slice::from_raw_parts(bits.cast::<u8>(), 120 * 40 * 4);
        let mut inside = 0;
        let mut outside = 0;
        for y in 0..40 {
            for x in 0..120 {
                if pixels[(y * 120 + x) * 4..(y * 120 + x) * 4 + 3]
                    .iter()
                    .any(|v| *v != 0)
                {
                    if (20..100).contains(&x) {
                        inside += 1;
                    } else {
                        outside += 1;
                    }
                }
            }
        }
        SelectObject(dc, old);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(dc);
        result.unwrap();
        assert!(inside > 0, "marquee glyphs must remain visible");
        assert_eq!(outside, 0, "text must not draw over neighboring controls");
    }
}
