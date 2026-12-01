use crate::layout::Rect;
use std::{cell::RefCell, ffi::c_void};
use windows::{
    Win32::{
        Foundation::COLORREF,
        Graphics::{DirectWrite::*, Gdi::*},
    },
    core::{BOOL, IUnknown, IUnknownImpl, Interface, Ref, Result, implement, w},
};

#[implement(IDWriteTextRenderer)]
struct Renderer {
    target: IDWriteBitmapRenderTarget,
    params: IDWriteRenderingParams,
    color: COLORREF,
    scale: f32,
}
impl IDWritePixelSnapping_Impl for Renderer_Impl {
    fn IsPixelSnappingDisabled(&self, _: *const c_void) -> Result<BOOL> {
        Ok(false.into())
    }
    fn GetCurrentTransform(&self, _: *const c_void, matrix: *mut DWRITE_MATRIX) -> Result<()> {
        if matrix.is_null() {
            return Err(windows::core::Error::from_hresult(windows::core::HRESULT(
                0x80004003u32 as i32,
            )));
        }
        unsafe {
            *matrix = DWRITE_MATRIX {
                m11: 1.,
                m12: 0.,
                m21: 0.,
                m22: 1.,
                dx: 0.,
                dy: 0.,
            };
        }
        Ok(())
    }
    fn GetPixelsPerDip(&self, _: *const c_void) -> Result<f32> {
        Ok(self.scale)
    }
}
impl IDWriteTextRenderer_Impl for Renderer_Impl {
    fn DrawGlyphRun(
        &self,
        _: *const c_void,
        x: f32,
        y: f32,
        mode: DWRITE_MEASURING_MODE,
        run: *const DWRITE_GLYPH_RUN,
        _: *const DWRITE_GLYPH_RUN_DESCRIPTION,
        _: Ref<IUnknown>,
    ) -> Result<()> {
        unsafe {
            self.target
                .DrawGlyphRun(x, y, mode, run, &self.params, self.color, None)
        }
    }
    fn DrawUnderline(
        &self,
        _: *const c_void,
        _: f32,
        _: f32,
        _: *const DWRITE_UNDERLINE,
        _: Ref<IUnknown>,
    ) -> Result<()> {
        Ok(())
    }
    fn DrawStrikethrough(
        &self,
        _: *const c_void,
        _: f32,
        _: f32,
        _: *const DWRITE_STRIKETHROUGH,
        _: Ref<IUnknown>,
    ) -> Result<()> {
        Ok(())
    }
    fn DrawInlineObject(
        &self,
        context: *const c_void,
        x: f32,
        y: f32,
        object: Ref<IDWriteInlineObject>,
        side: BOOL,
        rtl: BOOL,
        effect: Ref<IUnknown>,
    ) -> Result<()> {
        if let Some(object) = object.as_ref() {
            unsafe {
                object.Draw(
                    Some(context),
                    &self.to_interface::<IDWriteTextRenderer>(),
                    x,
                    y,
                    side.as_bool(),
                    rtl.as_bool(),
                    effect.as_ref(),
                )
            }
        } else {
            Ok(())
        }
    }
}

struct State {
    factory: IDWriteFactory,
    params: IDWriteRenderingParams,
    formats: Vec<((u64, bool, bool), IDWriteTextFormat)>,
    targets: Vec<((u32, u32), IDWriteBitmapRenderTarget)>,
}
impl State {
    fn new() -> Result<Self> {
        unsafe {
            let factory = DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED)?;
            let params = factory.CreateRenderingParams()?;
            Ok(Self {
                factory,
                params,
                formats: Vec::new(),
                targets: Vec::new(),
            })
        }
    }
    fn format(&mut self, size: f64, bold: bool, center: bool) -> Result<IDWriteTextFormat> {
        let key = (size.to_bits(), bold, center);
        if let Some((_, f)) = self.formats.iter().find(|(k, _)| *k == key) {
            return Ok(f.clone());
        }
        unsafe {
            let f = self.factory.CreateTextFormat(
                w!("Segoe UI"),
                None::<&IDWriteFontCollection>,
                if bold {
                    DWRITE_FONT_WEIGHT_SEMI_BOLD
                } else {
                    DWRITE_FONT_WEIGHT_NORMAL
                },
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size as f32,
                w!("pt-BR"),
            )?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            f.SetTextAlignment(if center {
                DWRITE_TEXT_ALIGNMENT_CENTER
            } else {
                DWRITE_TEXT_ALIGNMENT_LEADING
            })?;
            f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            let sign = self.factory.CreateEllipsisTrimmingSign(&f)?;
            f.SetTrimming(
                &DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    ..Default::default()
                },
                &sign,
            )?;
            if self.formats.len() >= 16 {
                self.formats.clear();
            }
            self.formats.push((key, f.clone()));
            Ok(f)
        }
    }
    fn target(&mut self, dc: HDC, w: u32, h: u32) -> Result<IDWriteBitmapRenderTarget> {
        if let Some((_, t)) = self.targets.iter().find(|(k, _)| *k == (w, h)) {
            return Ok(t.clone());
        }
        unsafe {
            let t = self
                .factory
                .GetGdiInterop()?
                .CreateBitmapRenderTarget(Some(dc), w, h)?;
            t.cast::<IDWriteBitmapRenderTarget1>()?
                .SetTextAntialiasMode(DWRITE_TEXT_ANTIALIAS_MODE_GRAYSCALE)?;
            let used: u64 = self
                .targets
                .iter()
                .map(|((w, h), _)| *w as u64 * *h as u64 * 4)
                .sum();
            if self.targets.len() >= 12 || used + w as u64 * h as u64 * 4 > 1_048_576 {
                self.targets.clear();
            }
            if w as u64 * h as u64 * 4 <= 1_048_576 {
                self.targets.push(((w, h), t.clone()));
            }
            Ok(t)
        }
    }
}
thread_local! {static STATE: RefCell<Option<State>> = const {RefCell::new(None)};}
fn with_state<T>(f: impl FnOnce(&mut State) -> Result<T>) -> Result<T> {
    STATE.with(|slot| {
        let mut state = slot.borrow_mut();
        if state.is_none() {
            *state = Some(State::new()?);
        }
        f(state.as_mut().unwrap())
    })
}
pub fn draw(
    dc: HDC,
    rect: Rect,
    text: &str,
    size: f64,
    scale: f64,
    color: COLORREF,
    bold: bool,
    center: bool,
) -> Result<()> {
    if rect.width() == 0 || rect.height() == 0 || text.is_empty() {
        return Ok(());
    }
    with_state(|state| unsafe {
        let format = state.format(size, bold, center)?;
        let text: Vec<u16> = text.encode_utf16().collect();
        let layout = state.factory.CreateTextLayout(
            &text,
            &format,
            rect.width() as f32 / scale as f32,
            rect.height() as f32 / scale as f32,
        )?;
        let target = state.target(dc, rect.width() as u32, rect.height() as u32)?;
        target.SetPixelsPerDip(scale as f32)?;
        let memory = target.GetMemoryDC();
        let mut clip = windows::Win32::Foundation::RECT::default();
        let _ = GetClipBox(dc, &mut clip);
        let left = rect.left.max(clip.left);
        let top = rect.top.max(clip.top);
        let right = rect.right.min(clip.right);
        let bottom = rect.bottom.min(clip.bottom);
        if right <= left || bottom <= top {
            return Ok(());
        }
        // Marquee text can start outside the bitmap. Copy only its visible
        // background; the destination HDC clips the final blit to that area.
        BitBlt(
            memory,
            left - rect.left,
            top - rect.top,
            right - left,
            bottom - top,
            Some(dc),
            left,
            top,
            SRCCOPY,
        )?;
        let renderer: IDWriteTextRenderer = Renderer {
            target,
            params: state.params.clone(),
            color,
            scale: scale as f32,
        }
        .into();
        layout.Draw(None, &renderer, 0., 0.)?;
        BitBlt(
            dc,
            rect.left,
            rect.top,
            rect.width(),
            rect.height(),
            Some(memory),
            0,
            0,
            SRCCOPY,
        )
    })
}
pub fn measure(text: &str, size: f64, scale: f64) -> Result<(i32, i32)> {
    measure_weight(text, size, scale, true)
}
pub(crate) fn measure_weight(text: &str, size: f64, scale: f64, bold: bool) -> Result<(i32, i32)> {
    with_state(|state| unsafe {
        let format = state.format(size, bold, false)?;
        let text: Vec<u16> = text.encode_utf16().collect();
        let layout = state
            .factory
            .CreateTextLayout(&text, &format, 32768., 256.)?;
        let mut metrics = DWRITE_TEXT_METRICS::default();
        layout.GetMetrics(&mut metrics)?;
        Ok((
            (metrics.widthIncludingTrailingWhitespace as f64 * scale).ceil() as i32,
            (metrics.height as f64 * scale).ceil() as i32,
        ))
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn matches_wpf_segoe_ui_reference_metrics() {
        // FormattedText, Segoe UI, pt-BR, 96 DPI on the reference Windows install:
        // widths 94.4500, 60.6967 and 18.9633 DIP respectively.
        for (text, size, bold, width) in [
            ("Basement Dwellers", 11., true, 95),
            ("BARELY ALIVE", 10., false, 61),
            ("30%", 10., false, 19),
        ] {
            let actual = measure_weight(text, size, 1., bold).unwrap();
            assert!((actual.0 - width).abs() <= 1, "{text}: {actual:?}");
            assert!(actual.1 >= 12 && actual.1 <= 16);
        }
    }
}
