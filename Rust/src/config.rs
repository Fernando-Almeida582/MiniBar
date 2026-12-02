use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct Config {
    pub floating: bool,
    pub vertical: bool,
    pub compact: bool,
    pub timeline_follows_theme: bool,
    pub behind: bool,
    pub dock_behind: bool,
    pub window_behavior_version: u32,
    pub media_visible: bool,
    pub battery_visible: bool,
    pub dock_right: bool,
    pub show_track_lyrics: bool,
    pub hide_in_full_screen: bool,
    pub uniform_monitor_size: bool,
    pub theme: usize,
    pub x: Option<i32>,
    pub y: Option<i32>,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            floating: false,
            vertical: false,
            compact: false,
            timeline_follows_theme: false,
            behind: false,
            dock_behind: false,
            window_behavior_version: 1,
            media_visible: true,
            battery_visible: true,
            dock_right: false,
            show_track_lyrics: false,
            hide_in_full_screen: true,
            uniform_monitor_size: true,
            theme: 0,
            x: None,
            y: None,
        }
    }
}
pub fn data_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("MeuPlayer")
}
impl Config {
    pub fn load() -> Self {
        let path = data_dir().join("preferencias.json");
        let mut value = fs::metadata(&path)
            .ok()
            .filter(|m| m.len() <= 4096)
            .and_then(|_| fs::read(&path).ok())
            .and_then(|b| serde_json::from_slice::<Self>(&b).ok())
            .unwrap_or_default();
        value.theme = value.theme.min(crate::theme::THEMES.len() - 1);
        if !value.media_visible && !value.battery_visible {
            value.media_visible = true;
        }
        value
    }
    pub fn save(&self) -> std::io::Result<()> {
        let dir = data_dir();
        fs::create_dir_all(&dir)?;
        let tmp = dir.join("preferencias-rust.tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        #[cfg(windows)]
        unsafe {
            use windows::{
                Win32::Storage::FileSystem::{
                    MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
                },
                core::PCWSTR,
            };
            let a: Vec<u16> = tmp.to_string_lossy().encode_utf16().chain([0]).collect();
            let b: Vec<u16> = dir
                .join("preferencias.json")
                .to_string_lossy()
                .encode_utf16()
                .chain([0])
                .collect();
            MoveFileExW(
                PCWSTR(a.as_ptr()),
                PCWSTR(b.as_ptr()),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
            .map_err(std::io::Error::other)?;
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_legacy() {
        let c: Config = serde_json::from_str(
            r#"{"Floating":true,"DockRight":true,"HideInFullScreen":false,"Theme":4,"X":-600}"#,
        )
        .unwrap();
        assert!(c.floating && c.dock_right);
        assert!(!c.hide_in_full_screen);
        assert_eq!(c.x, Some(-600));
        assert!(c.battery_visible);
        assert!(!c.compact);
        assert!(!c.timeline_follows_theme);
    }
    #[test]
    fn defaults_safe() {
        let c = Config::default();
        assert!(c.hide_in_full_screen && c.media_visible && c.battery_visible);
        assert!(!c.floating);
    }
    #[test]
    fn preserves_dotnet_monitor_setting() {
        let c: Config = serde_json::from_str(r#"{"UniformMonitorSize":false}"#).unwrap();
        assert!(!c.uniform_monitor_size);
        assert_eq!(
            serde_json::to_value(&c).unwrap()["UniformMonitorSize"],
            false
        );
        assert!(Config::default().uniform_monitor_size);
    }
}
