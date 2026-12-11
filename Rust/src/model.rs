use std::{sync::Arc, time::Instant};

pub const WINDOWS_UNIX_EPOCH_MS: i64 = 11_644_473_600_000;

#[derive(Clone, Copy, Debug)]
pub struct Timeline {
    pub start: i64,
    pub position: i64,
    pub duration: i64,
    pub min_seek: i64,
    pub max_seek: i64,
    pub updated: i64,
}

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
    pub position: i64,
    pub duration: i64,
    pub min_seek: i64,
    pub max_seek: i64,
    pub rate: f64,
    pub sampled: Instant,
    pub timeline: Option<Timeline>,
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
            position: 0,
            duration: 0,
            min_seek: 0,
            max_seek: 0,
            rate: 0.,
            sampled: Instant::now(),
            timeline: None,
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
        self.position_at(Instant::now())
    }
    fn position_at(&self, now: Instant) -> i64 {
        let elapsed = if self.playing {
            now.saturating_duration_since(self.sampled).as_secs_f64() * 1000. * self.rate
        } else {
            0.
        };
        (self.position.saturating_add(elapsed as i64)).clamp(0, self.duration.max(0))
    }
    pub fn sync_timeline(
        &mut self,
        previous: &Self,
        reported: Option<Timeline>,
        sampled: Instant,
        utc_ms: i64,
    ) {
        let same_track = self.source == previous.source
            && self.title == previous.title
            && self.artist == previous.artist
            && self.album == previous.album;
        let last = previous.timeline.filter(|_| same_track);
        let reported = reported.filter(|sample| {
            sample.duration > 0
                && !last.is_some_and(|old| {
                    sample.updated > WINDOWS_UNIX_EPOCH_MS
                        && sample.updated < old.updated
                        && old.updated <= utc_ms
                })
        });
        let Some(timeline) = reported.or(last) else {
            return;
        };
        self.timeline = Some(timeline);
        self.duration = timeline.duration;
        self.min_seek = timeline.min_seek;
        self.max_seek = timeline.max_seek;
        self.sampled = sampled;
        // WinRT can return the same position and timestamp for many polls.
        // Keep projecting forward, including across a pause or rate change.
        let repeats_anchor = last.is_some_and(|old| {
            (old.start, old.position, old.updated)
                == (timeline.start, timeline.position, timeline.updated)
        });
        if repeats_anchor {
            self.position = previous.position_at(sampled).clamp(0, self.duration);
        } else {
            let age = if self.playing
                && timeline.updated > WINDOWS_UNIX_EPOCH_MS
                && last.is_none_or(|old| old.updated != timeline.updated)
            {
                utc_ms.saturating_sub(timeline.updated).max(0)
            } else {
                0
            };
            self.position = timeline
                .position
                .saturating_add((age as f64 * self.rate) as i64)
                .clamp(0, self.duration);
        }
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
    use crate::lyrics::Lyrics;
    use std::time::Duration;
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
    fn stale_or_missing_timeline_keeps_lyrics_moving_forward() {
        let lyrics = Lyrics::parse("[00:04]primeiro\n[00:06]segundo\n[00:08]terceiro");
        let start = Instant::now();
        let utc = WINDOWS_UNIX_EPOCH_MS + 100_000;
        let original = Timeline {
            start: 0,
            position: 1_000,
            duration: 60_000,
            min_seek: 0,
            max_seek: 60_000,
            updated: utc,
        };
        let playing = Media {
            playing: true,
            rate: 1.,
            ..Media::default()
        };
        let mut previous = Media::default();
        for (ms, timeline, line) in [
            (4_000, Some(original), "primeiro"),
            (5_000, Some(original), "segundo"),
            (
                6_000,
                Some(Timeline {
                    updated: utc - 100,
                    position: 0,
                    ..original
                }),
                "segundo",
            ),
            (7_000, None, "terceiro"),
        ] {
            let time = start + Duration::from_millis(ms);
            let mut current = playing.clone();
            current.sync_timeline(&previous, timeline, time, utc + ms as i64);
            assert_eq!(lyrics.at(current.position_at(time)), Some(line));
            previous = current;
        }
    }
    #[test]
    fn playback_clock_honors_pause_resume_seek_and_track_change() {
        let start = Instant::now();
        let utc = WINDOWS_UNIX_EPOCH_MS + 100_000;
        let sample = Timeline {
            start: 0,
            position: 10_000,
            duration: 60_000,
            min_seek: 0,
            max_seek: 60_000,
            updated: utc,
        };
        let mut playing = Media {
            playing: true,
            rate: 1.,
            ..Media::default()
        };
        playing.sync_timeline(&Media::default(), Some(sample), start, utc);
        let mut paused = Media::default();
        paused.sync_timeline(
            &playing,
            Some(sample),
            start + Duration::from_secs(1),
            utc + 1_000,
        );
        assert_eq!(paused.position_at(start + Duration::from_secs(5)), 11_000);

        playing.sync_timeline(
            &paused,
            Some(sample),
            start + Duration::from_secs(5),
            utc + 5_000,
        );
        assert_eq!(playing.position_at(start + Duration::from_secs(6)), 12_000);

        let mut seek = playing.clone();
        let received = start + Duration::from_secs(6);
        let seek_sample = Timeline {
            position: 2_000,
            updated: utc + 6_000,
            ..sample
        };
        seek.sync_timeline(&playing, Some(seek_sample), received, utc + 6_000);
        assert_eq!(seek.position_at(received), 2_000);

        let mut next = Media {
            title: "Próxima faixa".into(),
            ..Media::default()
        };
        next.sync_timeline(&seek, None, received, utc + 6_000);
        assert_eq!(next.position_at(received), 0);
        assert!(next.timeline.is_none());
    }
    #[test]
    fn keyboard_name() {
        assert_eq!(device_glyph("Ba-KEY309 3.0-1"), '\u{e765}');
    }
}
