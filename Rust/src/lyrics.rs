use crate::{config, model::Media};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs};

#[derive(Clone, Debug, Default)]
pub struct Lyrics(pub Vec<(i64, String)>);
impl Lyrics {
    pub fn parse(text: &str) -> Self {
        if text.len() > 512 * 1024 {
            return Self::default();
        }
        let mut offset = 0i64;
        let mut lines = Vec::new();
        for row in text.lines().map(str::trim) {
            if let Some(v) = row
                .strip_prefix("[offset:")
                .and_then(|v| v.strip_suffix(']'))
            {
                if let Ok(n) = v.trim().parse::<i32>() {
                    offset = n as i64;
                }
                continue;
            }
            let mut rest = row;
            let mut times = Vec::new();
            while let Some(after) = rest.strip_prefix('[') {
                let Some(end) = after.find(']') else {
                    break;
                };
                let stamp = &after[..end];
                let Some((mins, second)) = stamp.split_once(':') else {
                    break;
                };
                if mins.is_empty() || mins.len() > 5 || !mins.bytes().all(|c| c.is_ascii_digit()) {
                    break;
                }
                let (secs, fraction) = second.split_once(['.', ':']).unwrap_or((second, ""));
                if secs.len() != 2
                    || !secs.bytes().all(|c| c.is_ascii_digit())
                    || fraction.len() > 3
                    || !fraction.bytes().all(|c| c.is_ascii_digit())
                {
                    break;
                }
                let Ok(s) = secs.parse::<i64>() else {
                    break;
                };
                if s > 59 {
                    break;
                }
                let m = mins.parse::<i64>().unwrap_or(0);
                let f =
                    fraction.parse::<i64>().unwrap_or(0) * 10i64.pow((3 - fraction.len()) as u32);
                times.push(m * 60000 + s * 1000 + f);
                rest = &after[end + 1..];
            }
            if times.len() + lines.len() > 10000 {
                return Self::default();
            }
            for time in times {
                lines.push((time, rest.trim().to_string()));
            }
        }
        let mut grouped: BTreeMap<i64, Vec<String>> = BTreeMap::new();
        for (time, line) in lines {
            let entry = grouped
                .entry(time.saturating_sub(offset).max(0))
                .or_default();
            if !entry.contains(&line) {
                entry.push(line);
            }
        }
        Self(
            grouped
                .into_iter()
                .map(|(t, v)| (t, v.join(" / ")))
                .collect(),
        )
    }
    pub fn at(&self, position: i64) -> Option<&str> {
        let i = self.0.partition_point(|(t, _)| *t <= position);
        if i == 0 {
            None
        } else {
            let s = self.0[i - 1].1.as_str();
            (!s.is_empty()).then_some(s)
        }
    }
    pub fn load_local(media: &Media) -> Option<Self> {
        let hash = format!("{:X}", Sha256::digest(media.key().as_bytes()));
        let path = config::data_dir()
            .join("Letras")
            .join(format!("{hash}.lrc"));
        if fs::metadata(&path).ok()?.len() > 512 * 1024 {
            return None;
        }
        let bytes = fs::read(path).ok()?;
        let text = if bytes.starts_with(&[255, 254]) {
            String::from_utf16_lossy(
                &bytes[2..]
                    .chunks_exact(2)
                    .map(|b| u16::from_le_bytes([b[0], b[1]]))
                    .collect::<Vec<_>>(),
            )
        } else {
            String::from_utf8_lossy(&bytes)
                .trim_start_matches('\u{feff}')
                .to_owned()
        };
        let l = Self::parse(&text);
        (!l.0.is_empty()).then_some(l)
    }
}
pub fn encode(value: &str) -> String {
    let mut s = String::new();
    for b in value.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            s.push(b as char)
        } else {
            s.push_str(&format!("%{b:02X}"));
        }
    }
    s
}
pub fn query(media: &Media) -> String {
    let artist = media
        .artist
        .trim()
        .strip_suffix(" - Topic")
        .unwrap_or(media.artist.trim());
    let mut q = format!(
        "/api/get?track_name={}&artist_name={}",
        encode(&media.title),
        encode(artist)
    );
    if !media.album.trim().is_empty() {
        q.push_str(&format!("&album_name={}", encode(&media.album)));
    }
    if media.duration > 0 && media.duration <= 86400000 {
        q.push_str(&format!("&duration={}", (media.duration + 500) / 1000));
    }
    q
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn multiple() {
        let l = Lyrics::parse("[00:01.25]a\n[00:03.100][00:02.5]b\n[00:09]fim");
        assert_eq!(l.0.len(), 4);
        assert_eq!(l.0[0].0, 1250);
        assert_eq!(l.at(2600), Some("b"));
        assert_eq!(l.at(0), None);
    }
    #[test]
    fn offsets() {
        let l = Lyrics::parse("[offset:250]\n[00:00.1]a\n[00:01]b");
        assert_eq!(l.0[0].0, 0);
        assert_eq!(l.at(750), Some("b"));
    }
    #[test]
    fn duplicates() {
        let l = Lyrics::parse("[00:01]a\n[00:01]a\n[00:01]b");
        assert_eq!(l.0.len(), 1);
        assert_eq!(l.at(1000), Some("a / b"));
    }
    #[test]
    fn invalid() {
        assert!(
            Lyrics::parse("[00:99]x\nprefix[00:01]x\nplain")
                .0
                .is_empty()
        );
    }
    #[test]
    fn bounded() {
        assert!(Lyrics::parse(&"x".repeat(512 * 1024 + 1)).0.is_empty());
    }
    #[test]
    fn encoding() {
        assert_eq!(encode("a & ç"), "a%20%26%20%C3%A7");
    }
}
