use crate::winrt;
use std::{
    collections::VecDeque,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::*,
        System::{
            Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
            Threading::*,
        },
        UI::{Accessibility::*, Shell::ShellExecuteW, WindowsAndMessaging::*},
    },
    core::{BOOL, Interface, PCWSTR, Result, w},
};

#[derive(Clone)]
struct Window {
    hwnd: HWND,
}
fn process_name(source: &str) -> Option<String> {
    let l = source.to_lowercase();
    for (key, name) in [
        ("brave", "brave"),
        ("chrome", "chrome"),
        ("msedge", "msedge"),
        ("microsoft.microsoftedge", "msedge"),
        ("firefox", "firefox"),
        ("opera", "opera"),
        ("vivaldi", "vivaldi"),
        ("spotify", "spotify"),
        ("chromium", "chromium"),
    ] {
        if l.contains(key) {
            return Some(format!("{name}.exe"));
        }
    }
    l.ends_with(".exe")
        .then(|| l.rsplit(['\\', '/']).next().unwrap_or(&l).to_owned())
}
pub fn normalize(s: &str) -> String {
    let mut s = s.to_lowercase();
    for suffix in [
        " - youtube music",
        " - youtube",
        " - spotify",
        " | hbo max",
        " - hbo max",
        " | max",
        " - max",
    ] {
        if let Some(i) = s.rfind(suffix) {
            s.truncate(i);
        }
    }
    s.chars().filter(|c| c.is_alphanumeric()).collect()
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Service {
    Youtube,
    Hbo,
    Netflix,
    Disney,
    Prime,
    AppleTv,
    Paramount,
    Globoplay,
    Crunchyroll,
    Twitch,
    Vimeo,
    Plex,
    Spotify,
    Deezer,
    Soundcloud,
}
fn service(text: &str) -> Option<Service> {
    let lower = text.to_lowercase();
    for (kind, aliases) in [
        (Service::Netflix, &["netflix"] as &[&str]),
        (Service::Disney, &["disney+", "disneyplus", "disney plus"]),
        (
            Service::Prime,
            &["primevideo", "prime video", "amazon video"],
        ),
        (Service::AppleTv, &["apple tv", "tv.apple.com"]),
        (
            Service::Paramount,
            &["paramount+", "paramountplus", "paramount plus"],
        ),
        (Service::Globoplay, &["globoplay"]),
        (Service::Crunchyroll, &["crunchyroll"]),
        (Service::Twitch, &["twitch"]),
        (Service::Vimeo, &["vimeo"]),
        (Service::Plex, &["plex.tv", "plex -", " - plex"]),
        (Service::Spotify, &["spotify"]),
        (Service::Deezer, &["deezer"]),
        (Service::Soundcloud, &["soundcloud"]),
    ] {
        if aliases.iter().any(|alias| lower.contains(alias)) {
            return Some(kind);
        }
    }
    if lower
        .split(|c: char| !c.is_alphanumeric())
        .any(|s| s == "hbo")
        || lower.contains("max.com")
        || lower.contains("hbomax")
        || lower
            .replace(" - ", "|")
            .split(['|', ',', '\u{1f}'])
            .any(|s| s.trim() == "max")
        || lower.trim() == "max"
        || lower.starts_with("max - ")
        || lower.ends_with(" - max")
    {
        Some(Service::Hbo)
    } else if lower.contains("youtube") {
        Some(Service::Youtube)
    } else {
        None
    }
}
fn tab_score(wanted: &str, label: &str, details: &str, hint: Option<Service>, ad: bool) -> i32 {
    let lower = format!("{label} {details}").to_lowercase();
    let audible = !["muted", "silenciado"].iter().any(|s| lower.contains(s))
        && ["áudio", "audio", "reproduzindo", "playing"]
            .iter()
            .any(|s| lower.contains(s));
    let name = normalize(label);
    if !ad && !wanted.is_empty() && name == wanted {
        return 100 + if audible { 5 } else { 0 };
    }
    if !ad && wanted.len() > 5 && name.contains(wanted) {
        return 90 + if audible { 5 } else { 0 };
    }
    let tab_service = service(&format!("{label} {details}"));
    if let Some(hint) = hint {
        if tab_service == Some(hint) {
            return if audible { 85 } else { 70 };
        }
        if tab_service.is_some() {
            return 0;
        }
    }
    if audible {
        return if tab_service.is_some() { 75 } else { 60 };
    }
    if ad && tab_service == Some(Service::Youtube) {
        20
    } else {
        0
    }
}
pub fn present_maximized(hwnd: HWND, stop: &AtomicBool) {
    if stop.load(Ordering::Relaxed) {
        return;
    }
    unsafe {
        if !IsWindow(Some(hwnd)).as_bool() {
            return;
        }
        let _ = ShowWindowAsync(hwnd, SW_SHOWMAXIMIZED);
        let deadline = Instant::now() + Duration::from_millis(600);
        while (IsIconic(hwnd).as_bool() || !IsZoomed(hwnd).as_bool())
            && !stop.load(Ordering::Relaxed)
            && Instant::now() < deadline
        {
            std::thread::sleep(Duration::from_millis(15));
        }
        if stop.load(Ordering::Relaxed) {
            return;
        }
        let _ = BringWindowToTop(hwnd);
        if !SetForegroundWindow(hwnd).as_bool() {
            let current = GetCurrentThreadId();
            let foreground = GetWindowThreadProcessId(GetForegroundWindow(), None);
            if foreground != 0
                && foreground != current
                && AttachThreadInput(current, foreground, true).as_bool()
            {
                let _ = BringWindowToTop(hwnd);
                let _ = SetForegroundWindow(hwnd);
                let _ = AttachThreadInput(current, foreground, false);
            }
        }
    }
}
fn window_caption(hwnd: HWND) -> String {
    let mut text = [0u16; 2048];
    let count = unsafe { GetWindowTextW(hwnd, &mut text) };
    String::from_utf16_lossy(&text[..count.max(0) as usize])
}
fn windows(source: &str) -> Vec<Window> {
    struct Search {
        exe: Option<String>,
        source: String,
        windows: Vec<Window>,
    }
    unsafe extern "system" fn callback(hwnd: HWND, param: LPARAM) -> BOOL {
        unsafe {
            let s = &mut *(param.0 as *mut Search);
            if !IsWindowVisible(hwnd).as_bool()
                || GetWindow(hwnd, GW_OWNER).unwrap_or_default().0 != std::ptr::null_mut()
            {
                return TRUE;
            }
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                return TRUE;
            };
            let mut buf = vec![0u16; 32768];
            let mut len = buf.len() as u32;
            let name = if QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                windows::core::PWSTR(buf.as_mut_ptr()),
                &mut len,
            )
            .is_ok()
            {
                String::from_utf16_lossy(&buf[..len as usize])
                    .rsplit('\\')
                    .next()
                    .unwrap_or("")
                    .to_lowercase()
            } else {
                String::new()
            };
            let mut matches = s.exe.as_ref().is_some_and(|v| v == &name);
            if !matches {
                unsafe extern "system" {
                    fn GetApplicationUserModelId(
                        handle: *mut core::ffi::c_void,
                        length: *mut u32,
                        id: *mut u16,
                    ) -> i32;
                }
                let mut id = [0u16; 512];
                let mut size = 512;
                if GetApplicationUserModelId(handle.0, &mut size, id.as_mut_ptr()) == 0 {
                    matches = String::from_utf16_lossy(&id[..size.saturating_sub(1) as usize])
                        == s.source;
                }
            }
            let _ = CloseHandle(handle);
            if matches {
                s.windows.push(Window { hwnd });
            }
            TRUE
        }
    }
    let mut search = Search {
        exe: process_name(source),
        source: source.into(),
        windows: Vec::new(),
    };
    unsafe {
        let _ = EnumWindows(Some(callback), LPARAM(&mut search as *mut _ as isize));
    }
    search.windows
}
pub fn automation() -> Result<IUIAutomation> {
    unsafe {
        let u: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
        if let Ok(options) = u.cast::<IUIAutomation2>() {
            let _ = options.SetConnectionTimeout(300);
            let _ = options.SetTransactionTimeout(300);
        }
        Ok(u)
    }
}
pub fn open(
    source: &str,
    title: &str,
    context: &str,
    advertisement: bool,
    stop: &AtomicBool,
) -> Result<()> {
    unsafe {
        let mut candidates = windows(source);
        let browser = [
            "brave", "chrome", "edge", "firefox", "opera", "vivaldi", "chromium",
        ]
        .iter()
        .any(|v| source.to_lowercase().contains(v));
        let mut selected = None;
        let hint = service(&format!("{source}\u{1f}{title}\u{1f}{context}"));
        let wanted = normalize(title);
        candidates.sort_by_key(|w| {
            std::cmp::Reverse(tab_score(
                &wanted,
                &window_caption(w.hwnd),
                "",
                hint,
                advertisement,
            ))
        });
        if browser {
            if candidates.first().is_some_and(|w| {
                IsIconic(w.hwnd).as_bool()
                    && (candidates.len() == 1
                        || tab_score(&wanted, &window_caption(w.hwnd), "", hint, advertisement)
                            >= 70)
            }) {
                present_maximized(candidates[0].hwnd, stop);
            }
            if let Ok(u) = automation() {
                if let Ok(walker) = u.ControlViewWalker() {
                    let deadline = Instant::now() + Duration::from_millis(2200);
                    let wanted = normalize(title);
                    let mut tabs = Vec::new();
                    for window in &candidates {
                        let Ok(root) = u.ElementFromHandle(window.hwnd) else {
                            continue;
                        };
                        let mut queue = VecDeque::from([root]);
                        let mut visited = 0;
                        while let Some(element) = queue.pop_front() {
                            visited += 1;
                            if visited > 700
                                || Instant::now() > deadline
                                || stop.load(Ordering::Relaxed)
                            {
                                break;
                            }
                            let kind = element
                                .CurrentControlType()
                                .unwrap_or(UIA_CONTROLTYPE_ID(0));
                            if kind == UIA_DocumentControlTypeId {
                                continue;
                            }
                            if kind == UIA_TabItemControlTypeId {
                                let label = element
                                    .CurrentName()
                                    .map(|s| s.to_string())
                                    .unwrap_or_default();
                                let details = format!(
                                    "{} {} {}",
                                    element
                                        .CurrentHelpText()
                                        .map(|v| v.to_string())
                                        .unwrap_or_default(),
                                    element
                                        .CurrentItemStatus()
                                        .map(|v| v.to_string())
                                        .unwrap_or_default(),
                                    element.GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(UIA_LegacyIAccessiblePatternId)
                                        .and_then(|p|p.CurrentDescription()).map(|v|v.to_string()).unwrap_or_default()
                                );
                                let score =
                                    tab_score(&wanted, &label, &details, hint, advertisement);
                                if score > 0 {
                                    tabs.push((score, window.hwnd, element));
                                }
                                continue;
                            }
                            let mut child = walker.GetFirstChildElement(&element).ok();
                            while let Some(c) = child {
                                if queue.len() > 700 || Instant::now() > deadline {
                                    break;
                                }
                                child = walker.GetNextSiblingElement(&c).ok();
                                queue.push_back(c);
                            }
                        }
                    }
                    tabs.sort_by(|a, b| b.0.cmp(&a.0));
                    if !tabs.is_empty()
                        && (tabs[0].0 >= 90 || tabs.get(1).is_none_or(|x| x.0 < tabs[0].0))
                    {
                        selected = Some(tabs.remove(0));
                    }
                }
            }
        }
        if stop.load(Ordering::Relaxed) {
            return Ok(());
        }
        if let Some((_, hwnd, tab)) = selected {
            present_maximized(hwnd, stop);
            if stop.load(Ordering::Relaxed) {
                return Ok(());
            }
            let selected = tab
                .GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(
                    UIA_SelectionItemPatternId,
                )
                .and_then(|pattern| pattern.Select())
                .is_ok();
            if !selected {
                if let Ok(pattern) = tab
                    .GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(
                        UIA_LegacyIAccessiblePatternId,
                    )
                {
                    let _ = pattern.DoDefaultAction();
                }
            }
            present_maximized(hwnd, stop);
            return Ok(());
        }
        if let Some(window) = candidates.first() {
            present_maximized(window.hwnd, stop);
            return Ok(());
        }
        let path = winrt::wide(&format!("shell:AppsFolder\\{source}"));
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(path.as_ptr()),
            None,
            None,
            SW_SHOWMAXIMIZED,
        );
        Ok(())
    }
}
// Called only on a background MTA; no automation walk occurs on the UI thread.
pub fn taskbar_intervals(taskbar: HWND, stop: &AtomicBool) -> Result<Vec<(i32, i32)>> {
    unsafe {
        let u = automation()?;
        let root = u.ElementFromHandle(taskbar)?;
        let cache = u.CreateCacheRequest()?;
        cache.SetAutomationElementMode(AutomationElementMode_None)?;
        for property in [
            UIA_ControlTypePropertyId,
            UIA_ProcessIdPropertyId,
            UIA_IsOffscreenPropertyId,
            UIA_BoundingRectanglePropertyId,
        ] {
            cache.AddProperty(property)?;
        }
        let elements =
            root.FindAllBuildCache(TreeScope_Descendants, &u.ControlViewCondition()?, &cache)?;
        let count = elements.Length()?;
        if count > 900 {
            return Err(windows::core::Error::from_hresult(windows::core::HRESULT(
                0x8000000Bu32 as i32,
            )));
        }
        let deadline = Instant::now() + Duration::from_millis(1600);
        let mut out = Vec::new();
        for i in 0..count {
            if stop.load(Ordering::Relaxed) || Instant::now() > deadline {
                return Err(windows::core::Error::from_hresult(windows::core::HRESULT(
                    0x80004004u32 as i32,
                )));
            }
            let e = elements.GetElement(i)?;
            let kind = e.CachedControlType().unwrap_or(UIA_CONTROLTYPE_ID(0));
            if e.CachedProcessId().unwrap_or(0) != std::process::id() as i32
                && [
                    UIA_ButtonControlTypeId,
                    UIA_MenuItemControlTypeId,
                    UIA_TextControlTypeId,
                ]
                .contains(&kind)
                && !e.CachedIsOffscreen().unwrap_or(TRUE).as_bool()
            {
                if let Ok(r) = e.CachedBoundingRectangle() {
                    if r.right > r.left {
                        out.push((r.left, r.right));
                    }
                }
            }
        }
        Ok(out)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tabs() {
        assert_eq!(
            normalize("Riders of the Dawn - YouTube Music"),
            "ridersofthedawn"
        );
        assert_eq!(normalize("Última faixa - YouTube"), "últimafaixa");
    }
    #[test]
    fn sources() {
        assert_eq!(
            process_name("SpotifyAB.SpotifyMusic_123!Spotify"),
            Some("spotify.exe".into())
        );
        assert_eq!(process_name("brave.exe"), Some("brave.exe".into()));
    }
    #[test]
    fn hbo_metadata_selects_max_instead_of_unrelated_youtube() {
        let hint = service("Brave\u{1f}Episódio 3\u{1f}HBO Max");
        assert_eq!(
            tab_score(&normalize("Episódio 3"), "Max", "", hint, false),
            70
        );
        assert_eq!(
            tab_score(
                &normalize("Episódio 3"),
                "Música - YouTube",
                "Reproduzindo áudio",
                hint,
                false
            ),
            0
        );
        assert!(
            tab_score(
                &normalize("Episódio 3"),
                "Assistir Episódio 3 | Max",
                "",
                hint,
                false
            ) >= 90
        );
        assert!(
            tab_score(
                &normalize("The Conjuring"),
                "Uso da memória em The Conjuring • HBO Max: 188 MB",
                "",
                hint,
                false
            ) >= 90
        );
    }
    #[test]
    fn audible_max_is_recognized_without_brand_in_metadata() {
        assert_eq!(
            tab_score("episodio3", "HBO Max", "Reproduzindo áudio", None, false),
            75
        );
        assert_eq!(
            tab_score("episodio3", "Vídeo antigo - YouTube", "", None, false),
            0
        );
        assert!(service("Fishbone - YouTube") == Some(Service::Youtube));
        assert!(service("Assistir | Max - Brave") == Some(Service::Hbo));
    }
    #[test]
    fn youtube_ad_fallback_is_preserved() {
        assert_eq!(
            tab_score(
                "anuncio",
                "Vídeo - YouTube",
                "Reproduzindo áudio",
                None,
                true
            ),
            75
        );
        assert_eq!(tab_score("anuncio", "Vídeo - YouTube", "", None, true), 20);
        assert_eq!(
            tab_score("faixa", "Vídeo - YouTube", "Áudio silenciado", None, false),
            0
        );
    }
    #[test]
    fn streaming_platforms_are_scoped_to_their_service() {
        for (label, kind) in [
            ("Netflix", Service::Netflix),
            ("Disney+", Service::Disney),
            ("Prime Video", Service::Prime),
            ("Apple TV+", Service::AppleTv),
            ("Paramount+", Service::Paramount),
            ("Globoplay", Service::Globoplay),
            ("Crunchyroll", Service::Crunchyroll),
            ("Twitch", Service::Twitch),
            ("Vimeo", Service::Vimeo),
            ("Spotify", Service::Spotify),
            ("Deezer", Service::Deezer),
            ("SoundCloud", Service::Soundcloud),
        ] {
            assert!(service(label) == Some(kind), "{label}");
            assert_eq!(
                tab_score("episodio", label, "", Some(kind), false),
                70,
                "{label}"
            );
            assert_eq!(
                tab_score(
                    "episodio",
                    "Vídeo - YouTube",
                    "Playing audio",
                    Some(kind),
                    false
                ),
                0,
                "{label}"
            );
        }
    }
    #[test]
    fn unknown_sites_keep_generic_title_and_audio_matching() {
        assert_eq!(
            tab_score("meufilme", "Meu filme | Outro site", "", None, false),
            90
        );
        assert_eq!(
            tab_score(
                "episodio",
                "Site desconhecido",
                "Playing audio",
                None,
                false
            ),
            60
        );
        assert_eq!(
            tab_score(
                "episodio",
                "Episódio",
                "https://www.disneyplus.com/",
                Some(Service::Disney),
                false
            ),
            70
        );
    }
}
