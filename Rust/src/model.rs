use std::{
    sync::Arc,
    time::{Duration, Instant},
};

#[derive(Clone, Default, Debug)]
pub struct Artwork {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    pub accent: u32,
}
#[derive(Clone, Debug)]
pub struct Media {
    pub source: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub playing: bool,
    pub previous: bool,
    pub next: bool,
    pub toggle: bool,
    pub seek: bool,
    pub start: i64,
    pub position: i64,
    pub duration: i64,
    pub min_seek: i64,
    pub max_seek: i64,
    pub rate: f64,
    pub sampled: Instant,
    pub artwork: Option<Arc<Artwork>>,
}
impl Default for Media {
    fn default() -> Self {
        Self {
            source: String::new(),
            title: "Sem mídia ativa".into(),
            artist: "MiniBar".into(),
            album: String::new(),
            playing: false,
            previous: false,
            next: false,
            toggle: false,
            seek: false,
            start: 0,
            position: 0,
            duration: 0,
            min_seek: 0,
            max_seek: 0,
            rate: 0.,
            sampled: Instant::now(),
            artwork: None,
        }
    }
}
impl Media {
    pub fn key(&self) -> String {
        format!(
            "{}\u{1f}{}\u{1f}{}",
            self.title.trim(),
            self.artist.trim(),
            self.album.trim()
        )
    }
    pub fn position_now(&self) -> i64 {
        let elapsed = if self.playing {
            self.sampled
                .elapsed()
                .min(Duration::from_secs(3))
                .as_millis() as f64
                * self.rate
        } else {
            0.
        };
        (self.position.saturating_add(elapsed as i64)).clamp(0, self.duration.max(0))
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Battery {
    pub name: String,
    pub percent: Option<u8>,
    pub glyph: char,
}
impl Battery {
    pub fn label(&self) -> String {
        self.percent
            .map(|v| format!("{v}%"))
            .unwrap_or_else(|| "—".into())
    }
}
#[derive(Clone, Default)]
pub struct Snapshot {
    pub media: Media,
    pub batteries: Vec<Battery>,
    pub battery_error: bool,
    pub revision: u64,
}
#[derive(Clone, Debug)]
pub enum Command {
    Previous,
    Toggle,
    Next,
    Seek {
        source: String,
        title: String,
        ms: i64,
    },
    Open {
        source: String,
        title: String,
        context: String,
        advertisement: bool,
    },
}
pub fn is_advertisement(title: &str, artist: &str) -> bool {
    let s = format!("{title} {artist}").to_lowercase();
    [
        "advertisement",
        "anúncio",
        "anuncio",
        "publicidade",
        "sponsored",
    ]
    .iter()
    .any(|v| s.contains(v))
}
pub fn time(ms: i64) -> String {
    let secs = ms.max(0) / 1000;
    if secs >= 3600 {
        format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
    } else {
        format!("{}:{:02}", secs / 60, secs % 60)
    }
}
pub fn normalize_battery(raw: u32, min: i32, max: i32) -> Option<u8> {
    if min < 0 || max <= min || raw < min as u32 || raw > max as u32 {
        return None;
    }
    Some(
        ((raw as f64 - min as f64) * 100. / (max as f64 - min as f64))
            .round()
            .clamp(0., 100.) as u8,
    )
}
pub fn device_glyph(name: &str) -> char {
    let n = name.to_lowercase();
    if ["mouse", "rato"].iter().any(|s| n.contains(s)) {
        '\u{e962}'
    } else if ["key", "teclado"].iter().any(|s| n.contains(s)) {
        '\u{e765}'
    } else if ["controller", "xbox", "gamepad"]
        .iter()
        .any(|s| n.contains(s))
    {
        '\u{e7fc}'
    } else if ["head", "fone", "bud", "ear", "qcy", "wh-"]
        .iter()
        .any(|s| n.contains(s))
    {
        '\u{e7f6}'
    } else {
        '\u{e702}'
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn battery_bounds() {
        assert_eq!(normalize_battery(128, 0, 255), Some(50));
        assert_eq!(normalize_battery(256, 0, 255), None);
        assert_eq!(normalize_battery(1, 1, 1), None);
        assert_eq!(normalize_battery(100, 0, 100), Some(100));
    }
    #[test]
    fn timestamps() {
        assert_eq!(time(3661000), "1:01:01");
        assert_eq!(time(-10), "0:00");
    }
    #[test]
    fn no_fake_playback() {
        let m = Media::default();
        assert_eq!(m.position_now(), 0);
        assert!(!m.playing);
    }
    #[test]
    fn keyboard_name() {
        assert_eq!(device_glyph("Ba-KEY309 3.0-1"), '\u{e765}');
    }
}
