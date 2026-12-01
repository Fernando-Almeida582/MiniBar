use crate::{
    battery,
    config::Config,
    lyrics::{Lyrics, query},
    model::Snapshot,
    winrt,
};
use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Networking::WinHttp::*,
        System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
    },
    core::{PCWSTR, Result, w},
};

#[derive(Default)]
pub struct LyricState {
    pub key: String,
    pub lyrics: Lyrics,
}
pub fn spawn_batteries(
    snapshot: Arc<Mutex<Snapshot>>,
    config: Arc<Mutex<Config>>,
    stop: Arc<AtomicBool>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        unsafe {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
        }
        let mut next = Instant::now();
        while !stop.load(Ordering::Relaxed) {
            if Instant::now() >= next
                && config
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .battery_visible
            {
                next = Instant::now() + Duration::from_secs(15);
                let reading = battery::read(&stop);
                let mut s = snapshot.lock().unwrap_or_else(|e| e.into_inner());
                match reading {
                    Ok(b) => {
                        let changed = s.battery_error || s.batteries != b;
                        s.batteries = b;
                        s.battery_error = false;
                        if changed {
                            s.revision = s.revision.wrapping_add(1);
                        }
                    }
                    Err(_) => {
                        if !s.battery_error {
                            s.revision = s.revision.wrapping_add(1);
                        }
                        s.battery_error = true;
                    }
                }
            }
            thread::sleep(Duration::from_millis(100));
        }
        unsafe {
            RoUninitialize();
        }
    })
}
pub fn spawn_lyrics(
    snapshot: Arc<Mutex<Snapshot>>,
    config: Arc<Mutex<Config>>,
    state: Arc<Mutex<LyricState>>,
    stop: Arc<AtomicBool>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut requested = String::new();
        let mut cache: VecDeque<(String, Lyrics)> = VecDeque::new();
        while !stop.load(Ordering::Relaxed) {
            let enabled = config
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .show_track_lyrics;
            let media = snapshot
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .media
                .clone();
            let key = media.key();
            if !enabled || media.source.is_empty() {
                requested.clear();
                let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
                s.key.clear();
                s.lyrics = Lyrics::default();
            } else if key != requested
                && media.duration > 0
                && !media.artist.is_empty()
                && !crate::model::is_advertisement(&media.title, &media.artist)
            {
                requested = key.clone();
                {
                    let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
                    s.key = key.clone();
                    s.lyrics = Lyrics::default();
                }
                let lyrics = if let Some((_, lyrics)) = cache.iter().find(|(k, _)| k == &key) {
                    lyrics.clone()
                } else {
                    let result = Lyrics::load_local(&media)
                        .unwrap_or_else(|| fetch(&query(&media), &stop).unwrap_or_default());
                    if cache.len() >= 8 {
                        cache.pop_front();
                    }
                    cache.push_back((key.clone(), result.clone()));
                    result
                };
                let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
                s.key = key;
                s.lyrics = lyrics;
            }
            thread::sleep(Duration::from_millis(150));
        }
    })
}
struct Http(*mut core::ffi::c_void);
impl Drop for Http {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}
fn http(value: *mut core::ffi::c_void) -> Result<Http> {
    if value.is_null() {
        Err(windows::core::Error::from_thread())
    } else {
        Ok(Http(value))
    }
}
fn fetch(path: &str, stop: &AtomicBool) -> Result<Lyrics> {
    unsafe {
        let session = http(WinHttpOpen(
            w!("MiniBar/2.0.0 (+https://github.com/Fernando-Almeida582/MiniBar)"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            None,
            None,
            0,
        ))?;
        WinHttpSetTimeouts(session.0, 2500, 2500, 2500, 2500)?;
        let connect = http(WinHttpConnect(session.0, w!("lrclib.net"), 443, 0))?;
        let path = winrt::wide(path);
        let request = http(WinHttpOpenRequest(
            connect.0,
            w!("GET"),
            PCWSTR(path.as_ptr()),
            None,
            None,
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        let flags: u32 =
            WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_AUTHENTICATION;
        WinHttpSetOption(
            Some(request.0),
            WINHTTP_OPTION_DISABLE_FEATURE,
            Some(&flags.to_ne_bytes()),
        )?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut())?;
        let (mut status, mut size, mut index) = (0u32, 4u32, 0u32);
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            None,
            Some((&mut status as *mut u32).cast()),
            &mut size,
            &mut index,
        )?;
        if status != 200 {
            return Ok(Lyrics::default());
        }
        let mut bytes = Vec::new();
        let mut chunk = [0u8; 4096];
        let start = Instant::now();
        loop {
            if stop.load(Ordering::Relaxed) || start.elapsed() > Duration::from_secs(10) {
                return Ok(Lyrics::default());
            }
            let mut n = 0;
            WinHttpReadData(
                request.0,
                chunk.as_mut_ptr().cast(),
                chunk.len() as u32,
                &mut n,
            )?;
            if n == 0 {
                break;
            }
            if bytes.len() + n as usize > 1024 * 1024 {
                return Ok(Lyrics::default());
            }
            bytes.extend_from_slice(&chunk[..n as usize]);
        }
        let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_default();
        Ok(value
            .get("syncedLyrics")
            .and_then(|v| v.as_str())
            .map(Lyrics::parse)
            .unwrap_or_default())
    }
}
