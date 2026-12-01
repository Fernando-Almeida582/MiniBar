use crate::model::Artwork;
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    pub name: &'static str,
    pub surface: u32,
    pub border: u32,
    pub text: u32,
    pub detail: u32,
    pub accent: u32,
}
pub const THEMES: [Theme; 13] = [
    Theme {
        name: "Padrão (transparente)",
        surface: 0xB0121820,
        border: 0x405C6C80,
        text: 0xFFFFFFFF,
        detail: 0xFFD8E0EA,
        accent: 0xFF8BB8E8,
    },
    Theme {
        name: "Escuro",
        surface: 0xF01B222C,
        border: 0x665C6C80,
        text: 0xFFF1F5FA,
        detail: 0xFFC8D6E6,
        accent: 0xFF7AB1E8,
    },
    Theme {
        name: "Claro",
        surface: 0xFFF2F5F9,
        border: 0xFFB5C2D0,
        text: 0xFF132033,
        detail: 0xFF3A4B62,
        accent: 0xFF3268A8,
    },
    Theme {
        name: "Neon",
        surface: 0xFA101122,
        border: 0xFF7056F6,
        text: 0xFFEDFFFC,
        detail: 0xFF80F9E1,
        accent: 0xFF9A83FF,
    },
    Theme {
        name: "Pôr do sol",
        surface: 0xFA371D27,
        border: 0xFFB25F50,
        text: 0xFFFFF3E8,
        detail: 0xFFFFBB98,
        accent: 0xFFFF925C,
    },
    Theme {
        name: "Oceano",
        surface: 0xFA0D293D,
        border: 0xFF317196,
        text: 0xFFE8FAFF,
        detail: 0xFFAFDDF2,
        accent: 0xFF6DCCFF,
    },
    Theme {
        name: "Floresta",
        surface: 0xFA172D22,
        border: 0xFF547B51,
        text: 0xFFF0F9E9,
        detail: 0xFFBFDEB4,
        accent: 0xFF83CC7A,
    },
    Theme {
        name: "Púrpura",
        surface: 0xFA2D1F40,
        border: 0xFF8165A7,
        text: 0xFFF9EFFF,
        detail: 0xFFE0C8F7,
        accent: 0xFFC195FD,
    },
    Theme {
        name: "Rubi",
        surface: 0xFA3B1927,
        border: 0xFFB35572,
        text: 0xFFFFF1F6,
        detail: 0xFFFFC2D2,
        accent: 0xFFF27F9E,
    },
    Theme {
        name: "Alto contraste",
        surface: 0xFF000000,
        border: 0xFFFFFFFF,
        text: 0xFFFFFFFF,
        detail: 0xFFFFFFFF,
        accent: 0xFFFFFF00,
    },
    Theme {
        name: "Adaptativo",
        surface: 0xFF111318,
        border: 0xFF343943,
        text: 0xFFF9FAFC,
        detail: 0xFFE5E8ED,
        accent: 0xFF8BB8E8,
    },
    Theme {
        name: "Adaptável ao Windows",
        surface: 0xFF202020,
        border: 0xFF383838,
        text: 0xFFF5F5F5,
        detail: 0xFFCBCBCB,
        accent: 0xFF8BB8E8,
    },
    Theme {
        name: "Totalmente transparente (sem bordas)",
        surface: 0x00121820,
        border: 0,
        text: 0xFFFFFFFF,
        detail: 0xFFE3E7EC,
        accent: 0xFF8BB8E8,
    },
];
fn windows_palette(light: bool, accent: Option<u32>) -> Theme {
    let mut t = THEMES[11];
    t.surface = accent.unwrap_or(if light { 0xFFF3F3F3 } else { 0xFF202020 });
    let r = (t.surface >> 16) & 255;
    let g = (t.surface >> 8) & 255;
    let b = t.surface & 255;
    let bright = 299 * r + 587 * g + 114 * b > 150_000;
    t.text = if bright { 0xFF171717 } else { 0xFFF5F5F5 };
    t.detail = mix(t.surface, t.text, 0.78);
    t.border = mix(t.surface, t.text, 0.16);
    t.accent = mix(t.surface, t.text, 0.65);
    t
}
type WindowsCache = (std::time::Instant, Theme);
fn windows_cache() -> &'static std::sync::Mutex<WindowsCache> {
    static CACHE: std::sync::OnceLock<std::sync::Mutex<WindowsCache>> = std::sync::OnceLock::new();
    CACHE.get_or_init(|| {
        let (light, accent) = crate::native::taskbar_colors();
        std::sync::Mutex::new((std::time::Instant::now(), windows_palette(light, accent)))
    })
}
pub fn refresh_windows(force: bool) -> bool {
    let mut cache = windows_cache().lock().unwrap_or_else(|e| e.into_inner());
    if !force && cache.0.elapsed() < std::time::Duration::from_secs(2) {
        return false;
    }
    let (light, accent) = crate::native::taskbar_colors();
    let next = windows_palette(light, accent);
    let changed = next != cache.1;
    *cache = (std::time::Instant::now(), next);
    changed
}
pub fn mix(a: u32, b: u32, t: f64) -> u32 {
    let mut out = 0xff000000;
    for shift in [0, 8, 16] {
        let x = ((a >> shift) & 255) as f64;
        let y = ((b >> shift) & 255) as f64;
        out |= (((x * (1. - t) + y * t).round() as u32).min(255)) << shift;
    }
    out
}
pub fn choose(index: usize, art: Option<&Artwork>) -> Theme {
    if index == 11 {
        return windows_cache().lock().unwrap_or_else(|e| e.into_inner()).1;
    }
    let mut t = THEMES[index.min(THEMES.len() - 1)];
    if index == 10 {
        if let Some(a) = art {
            t.surface = mix(0xff111318, a.accent, 0.24);
            t.border = mix(0xff343943, a.accent, 0.45);
            t.detail = mix(0xffe5e8ed, a.accent, 0.18);
            t.accent = mix(a.accent, 0xffffffff, 0.42);
        }
    }
    t
}
pub fn artwork_accent(pixels: &[u8]) -> u32 {
    let mut groups = [(0f64, 0f64, 0f64, 0f64); 512];
    let mut best = 0;
    for p in pixels.chunks_exact(4) {
        if p[3] < 96 {
            continue;
        }
        let (b, g, r) = (p[0], p[1], p[2]);
        let weight = 0.12 + (r.max(g).max(b) - r.min(g).min(b)) as f64 / 255. * 1.8;
        let i = ((r as usize >> 5) << 6) | ((g as usize >> 5) << 3) | (b as usize >> 5);
        let x = &mut groups[i];
        x.0 += weight;
        x.1 += r as f64 * weight;
        x.2 += g as f64 * weight;
        x.3 += b as f64 * weight;
        if groups[i].0 > groups[best].0 {
            best = i;
        }
    }
    let x = groups[best];
    if x.0 == 0. {
        return 0xff8bb8e8;
    }
    0xff000000
        | ((x.1 / x.0).round() as u32) << 16
        | ((x.2 / x.0).round() as u32) << 8
        | (x.3 / x.0).round() as u32
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn endpoints() {
        assert_eq!(mix(0xff000000, 0xffffffff, 0.), 0xff000000);
        assert_eq!(mix(0xff000000, 0xffffffff, 1.), 0xffffffff);
    }
    #[test]
    fn palette() {
        assert_eq!(THEMES.len(), 13);
        assert_eq!(artwork_accent(&[0, 0, 255, 255]), 0xffff0000);
    }
    #[test]
    fn windows_colors_and_contrast() {
        assert_eq!(windows_palette(false, None).surface, 0xFF202020);
        assert_eq!(windows_palette(true, None).surface, 0xFFF3F3F3);
        assert_eq!(windows_palette(true, None).text, 0xFF171717);
        assert_eq!(windows_palette(false, Some(0xFF005A9E)).text, 0xFFF5F5F5);
        assert_eq!(windows_palette(false, Some(0xFFFFDD88)).text, 0xFF171717);
    }
}
