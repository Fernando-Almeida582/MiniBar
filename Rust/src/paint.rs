use crate::{layout::Rect, model::Artwork};
use windows::{
    Win32::{Foundation::*, Graphics::Gdi::*},
    core::w,
};
pub struct Canvas {
    pub dc: HDC,
    pub scale: f64,
    pub alpha: bool,
}
pub fn rgb(color: u32) -> COLORREF {
    COLORREF(((color >> 16) & 255) | (color & 0xff00) | ((color & 255) << 16))
}
impl Canvas {
    pub fn scrolling_text(&self, rect: Rect, text: &str, size: f64, color: u32, elapsed: f64) {
        let width = measure(text, size, self.scale);
        let overflow = (width - rect.width()).max(0);
        if overflow == 0 {
            self.text(rect, text, size, color, true, false, false);
            return;
        }
        let travel = overflow as f64 / (30. * self.scale);
        let phase = elapsed % (2. * travel + 3.);
        let distance = if phase < 1.5 {
            0.
        } else if phase < 1.5 + travel {
            (phase - 1.5) * 30. * self.scale
        } else if phase < 3. + travel {
            overflow as f64
        } else {
            overflow as f64 - (phase - 3. - travel) * 30. * self.scale
        };
        unsafe {
            let saved = SaveDC(self.dc);
            if saved == 0 {
                self.text(rect, text, size, color, true, false, false);
                return;
            }
            IntersectClipRect(self.dc, rect.left, rect.top, rect.right, rect.bottom);
            let left = rect.left - distance.round() as i32;
            self.text(
                Rect {
                    left,
                    right: left + width + 4,
                    ..rect
                },
                text,
                size,
                color,
                true,
                false,
                false,
            );
            let _ = RestoreDC(self.dc, saved);
        }
    }
    pub fn fill(&self, r: Rect, color: u32) {
        unsafe {
            let b = CreateSolidBrush(rgb(color));
            let _ = FillRect(
                self.dc,
                &RECT {
                    left: r.left,
                    top: r.top,
                    right: r.right,
                    bottom: r.bottom,
                },
                b,
            );
            let _ = DeleteObject(b.into());
        }
    }
    pub fn round(&self, r: Rect, color: u32, border: u32, radius: i32) {
        unsafe {
            let b = CreateSolidBrush(rgb(color));
            let p = CreatePen(PS_SOLID, 1, rgb(border));
            let old_b = SelectObject(self.dc, b.into());
            let old_p = SelectObject(self.dc, p.into());
            let _ = RoundRect(self.dc, r.left, r.top, r.right, r.bottom, radius, radius);
            SelectObject(self.dc, old_b);
            SelectObject(self.dc, old_p);
            let _ = DeleteObject(b.into());
            let _ = DeleteObject(p.into());
        }
    }
    pub fn text(
        &self,
        r: Rect,
        text: &str,
        size: f64,
        color: u32,
        bold: bool,
        center: bool,
        glyph: bool,
    ) {
        if !glyph
            && crate::typography::draw(self.dc, r, text, size, self.scale, rgb(color), bold, center)
                .is_ok()
        {
            return;
        }
        unsafe {
            let family = if glyph {
                w!("Segoe MDL2 Assets")
            } else {
                w!("Segoe UI")
            };
            let font = CreateFontW(
                -(size * self.scale).round() as i32,
                0,
                0,
                0,
                if bold { 600 } else { 400 },
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                if self.alpha {
                    ANTIALIASED_QUALITY
                } else {
                    CLEARTYPE_QUALITY
                },
                0,
                family,
            );
            let previous = SelectObject(self.dc, font.into());
            SetBkMode(self.dc, TRANSPARENT);
            SetTextColor(self.dc, rgb(color));
            let mut text: Vec<u16> = text.encode_utf16().collect();
            let mut rect = RECT {
                left: r.left,
                top: r.top,
                right: r.right,
                bottom: r.bottom,
            };
            let _ = DrawTextW(
                self.dc,
                &mut text,
                &mut rect,
                DT_SINGLELINE
                    | DT_VCENTER
                    | DT_END_ELLIPSIS
                    | DT_NOPREFIX
                    | if center { DT_CENTER } else { DT_LEFT },
            );
            SelectObject(self.dc, previous);
            let _ = DeleteObject(font.into());
        }
    }
    pub fn artwork(&self, r: Rect, a: &Artwork) {
        let pixels = crate::artwork::cover_pixels(a, r.width() as u32, r.height() as u32);
        if pixels.is_empty() {
            return;
        }
        self.blend_pixels(r, &pixels);
    }

    pub fn smooth_pill(&self, r: Rect, color: u32) {
        let (width, height) = (r.width(), r.height());
        if width == 0 || height == 0 {
            return;
        }

        let radius = f64::from(width.min(height)) / 2.;
        let half_width = f64::from(width) / 2.;
        let half_height = f64::from(height) / 2.;
        let [blue, green, red, _] = color.to_le_bytes();
        let mut pixels = Vec::with_capacity(width as usize * height as usize * 4);
        for y in 0..height {
            let dy = ((f64::from(y) + 0.5 - half_height).abs() - (half_height - radius)).max(0.);
            for x in 0..width {
                let dx = ((f64::from(x) + 0.5 - half_width).abs() - (half_width - radius)).max(0.);
                let coverage = (radius + 0.5 - dx.hypot(dy)).clamp(0., 1.);
                let premultiply = |channel| (f64::from(channel) * coverage).round() as u8;
                pixels.extend_from_slice(&[
                    premultiply(blue),
                    premultiply(green),
                    premultiply(red),
                    premultiply(u8::MAX),
                ]);
            }
        }
        self.blend_pixels(r, &pixels);
    }

    fn blend_pixels(&self, r: Rect, pixels: &[u8]) {
        unsafe {
            let mut info = BITMAPINFO::default();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = r.width();
            info.bmiHeader.biHeight = -r.height();
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            info.bmiHeader.biCompression = BI_RGB.0;
            let dc = CreateCompatibleDC(Some(self.dc));
            if dc.0.is_null() {
                return;
            }
            let mut bits = std::ptr::null_mut();
            if let Ok(bitmap) =
                CreateDIBSection(Some(self.dc), &info, DIB_RGB_COLORS, &mut bits, None, 0)
            {
                if !bits.is_null() {
                    std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits.cast(), pixels.len());
                    let old = SelectObject(dc, bitmap.into());
                    let blend = BLENDFUNCTION {
                        BlendOp: AC_SRC_OVER as u8,
                        BlendFlags: 0,
                        SourceConstantAlpha: 255,
                        AlphaFormat: AC_SRC_ALPHA as u8,
                    };
                    let _ = GdiAlphaBlend(
                        self.dc,
                        r.left,
                        r.top,
                        r.width(),
                        r.height(),
                        dc,
                        0,
                        0,
                        r.width(),
                        r.height(),
                        blend,
                    );
                    SelectObject(dc, old);
                }
                let _ = DeleteObject(bitmap.into());
            }
            let _ = DeleteDC(dc);
        }
    }
}
pub fn measure(text: &str, size: f64, scale: f64) -> i32 {
    measure_size(text, size, scale).0
}
pub fn measure_size(text: &str, size: f64, scale: f64) -> (i32, i32) {
    if let Ok(value) = crate::typography::measure(text, size, scale) {
        return value;
    }
    unsafe {
        let dc = GetDC(None);
        let font = CreateFontW(
            -(size * scale).round() as i32,
            0,
            0,
            0,
            600,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            0,
            w!("Segoe UI"),
        );
        let old = SelectObject(dc, font.into());
        let mut rect = RECT::default();
        let mut value: Vec<u16> = text.encode_utf16().collect();
        DrawTextW(
            dc,
            &mut value,
            &mut rect,
            DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX,
        );
        SelectObject(dc, old);
        let _ = DeleteObject(font.into());
        ReleaseDC(None, dc);
        (rect.right - rect.left, rect.bottom - rect.top)
    }
}
pub fn buffered(hwnd: HWND, width: i32, height: i32, scale: f64, draw: impl FnOnce(&Canvas)) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let target = BeginPaint(hwnd, &mut ps);
        if target.0.is_null() {
            return;
        }
        let dc = CreateCompatibleDC(Some(target));
        let bitmap = CreateCompatibleBitmap(target, width.max(1), height.max(1));
        let old = SelectObject(dc, bitmap.into());
        draw(&Canvas {
            dc,
            scale,
            alpha: false,
        });
        let _ = BitBlt(target, 0, 0, width, height, Some(dc), 0, 0, SRCCOPY);
        SelectObject(dc, old);
        capture_preview(hwnd, dc, bitmap, width, height);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(dc);
        let _ = EndPaint(hwnd, &ps);
    }
}
// Two neutral passes recover grayscale GDI coverage without fading the content.
// The result is premultiplied BGRA for the native per-pixel compositor.
fn alpha_pixel(black: &[u8], white: &[u8]) -> [u8; 4] {
    let remaining = (0..3)
        .map(|i| white[i].saturating_sub(black[i]))
        .max()
        .unwrap_or(255);
    let alpha = 255 - remaining;
    [
        black[0].min(alpha),
        black[1].min(alpha),
        black[2].min(alpha),
        alpha,
    ]
}
pub fn player_buffered(
    hwnd: HWND,
    width: i32,
    height: i32,
    scale: f64,
    transparent: bool,
    draw: impl Fn(&Canvas),
) -> bool {
    if !transparent {
        buffered(hwnd, width, height, scale, draw);
        return true;
    }
    if width <= 0 || height <= 0 || width > 16384 || height > 8192 {
        return false;
    }
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let target = BeginPaint(hwnd, &mut ps);
        if target.0.is_null() {
            return false;
        }
        struct Surface {
            dc: HDC,
            bitmap: HBITMAP,
            old: HGDIOBJ,
            bits: *mut u8,
        }
        impl Drop for Surface {
            fn drop(&mut self) {
                unsafe {
                    SelectObject(self.dc, self.old);
                    let _ = DeleteObject(self.bitmap.into());
                    let _ = DeleteDC(self.dc);
                }
            }
        }
        fn create(target: HDC, width: i32, height: i32) -> Option<Surface> {
            unsafe {
                let dc = CreateCompatibleDC(Some(target));
                if dc.0.is_null() {
                    return None;
                }
                let info = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: width,
                        biHeight: -height,
                        biPlanes: 1,
                        biBitCount: 32,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                let mut bits = std::ptr::null_mut();
                match CreateDIBSection(Some(target), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
                    Ok(bitmap) if !bits.is_null() => {
                        let old = SelectObject(dc, bitmap.into());
                        Some(Surface {
                            dc,
                            bitmap,
                            old,
                            bits: bits.cast(),
                        })
                    }
                    _ => {
                        let _ = DeleteDC(dc);
                        None
                    }
                }
            }
        }
        let render = || -> Option<()> {
            let black = create(target, width, height)?;
            let white = create(target, width, height)?;
            let bounds = Rect {
                left: 0,
                top: 0,
                right: width,
                bottom: height,
            };
            for (surface, color) in [(&black, 0xFF000000), (&white, 0xFFFFFFFF)] {
                let canvas = Canvas {
                    dc: surface.dc,
                    scale,
                    alpha: true,
                };
                canvas.fill(bounds, color);
                draw(&canvas);
            }
            let _ = GdiFlush();
            let len = width as usize * height as usize * 4;
            let pixels = std::slice::from_raw_parts_mut(black.bits, len);
            let white_pixels = std::slice::from_raw_parts(white.bits, len);
            for (b, w) in pixels.chunks_exact_mut(4).zip(white_pixels.chunks_exact(4)) {
                let value = alpha_pixel(b, w);
                b.copy_from_slice(&value);
            }
            let size = SIZE {
                cx: width,
                cy: height,
            };
            let origin = POINT::default();
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            use windows::Win32::UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow};
            UpdateLayeredWindow(
                hwnd,
                None,
                None,
                Some(&size),
                Some(black.dc),
                Some(&origin),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
            .ok()?;
            if let Some(dir) = std::env::var_os("MINIBAR_PREVIEW_DIR") {
                let dir = std::path::PathBuf::from(dir);
                let _ = std::fs::create_dir_all(&dir);
                let stem = format!("alpha-{:x}", hwnd.0 as usize);
                let stats = serde_json::json!({"width":width,"height":height,
                    "transparent_pixels":pixels.chunks_exact(4).filter(|p|p[3]==0).count(),
                    "opaque_pixels":pixels.chunks_exact(4).filter(|p|p[3]==255).count(),
                    "compositor_updated":true});
                let _ = std::fs::write(dir.join(format!("{stem}.bgra")), &*pixels);
                let _ = std::fs::write(dir.join(format!("{stem}.json")), stats.to_string());
            }
            // Only the app's own pixels are exported when diagnostics are enabled.
            SelectObject(black.dc, black.old);
            capture_preview(hwnd, black.dc, black.bitmap, width, height);
            Some(())
        };
        let result = render().is_some();
        let _ = EndPaint(hwnd, &ps);
        result
    }
}
#[cfg(test)]
mod alpha_tests {
    use super::alpha_pixel;
    #[test]
    fn transparent_background_and_opaque_content() {
        assert_eq!(
            alpha_pixel(&[0, 0, 0, 0], &[255, 255, 255, 0]),
            [0, 0, 0, 0]
        );
        assert_eq!(
            alpha_pixel(&[40, 100, 200, 0], &[40, 100, 200, 0]),
            [40, 100, 200, 255]
        );
        assert_eq!(
            alpha_pixel(&[128, 128, 128, 0], &[255, 255, 255, 0]),
            [128, 128, 128, 128]
        );
        assert_eq!(
            alpha_pixel(&[0, 0, 0, 0], &[127, 127, 127, 0]),
            [0, 0, 0, 128]
        );
    }
}
fn capture_preview(hwnd: HWND, dc: HDC, bitmap: HBITMAP, width: i32, height: i32) {
    static PATH: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();
    let Some(dir) =
        PATH.get_or_init(|| std::env::var_os("MINIBAR_PREVIEW_DIR").map(std::path::PathBuf::from))
    else {
        return;
    };
    if width <= 0 || height <= 0 || width > 8192 || height > 4096 {
        return;
    }
    let mut info = BITMAPINFO::default();
    info.bmiHeader.biSize = 40;
    info.bmiHeader.biWidth = width;
    info.bmiHeader.biHeight = -height;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    if unsafe {
        GetDIBits(
            dc,
            bitmap,
            0,
            height as u32,
            Some(pixels.as_mut_ptr().cast()),
            &mut info,
            DIB_RGB_COLORS,
        )
    } != height
    {
        return;
    }
    let mut bytes = Vec::with_capacity(54 + pixels.len());
    bytes.extend_from_slice(b"BM");
    bytes.extend_from_slice(&((54 + pixels.len()) as u32).to_le_bytes());
    bytes.extend_from_slice(&[0u8; 4]);
    bytes.extend_from_slice(&54u32.to_le_bytes());
    let header = unsafe {
        std::slice::from_raw_parts(
            (&info.bmiHeader as *const BITMAPINFOHEADER).cast::<u8>(),
            40,
        )
    };
    bytes.extend_from_slice(header);
    bytes.extend_from_slice(&pixels);
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(dir.join(format!("view-{:x}.bmp", hwnd.0 as usize)), bytes);
}
pub fn measure_plain(text: &str, size: f64, scale: f64) -> i32 {
    crate::typography::measure_weight(text, size, scale, false)
        .map(|v| v.0)
        .unwrap_or_else(|_| measure(text, size, scale))
}
