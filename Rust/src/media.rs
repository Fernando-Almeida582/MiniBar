use crate::{
    model::{Artwork, Command, Media, Snapshot, Timeline, WINDOWS_UNIX_EPOCH_MS},
    theme, winrt,
};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::Receiver,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use windows::{
    Media::Control::*,
    Storage::Streams::DataReader,
    Win32::{
        Graphics::Imaging::*,
        System::{
            Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
            WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
        },
        UI::Shell::SHCreateMemStream,
    },
    core::Result,
};

pub fn spawn(
    shared: Arc<Mutex<Snapshot>>,
    rx: Receiver<Command>,
    stop: Arc<AtomicBool>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        unsafe {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
        }
        let mut manager = None;
        let mut next = Instant::now();
        let mut key = String::new();
        let mut artwork = None;
        let fixture = if std::env::args().any(|a| a == "--smoke-test" || a == "--memory-profile") {
            std::env::var_os("MINIBAR_SMOKE_ARTWORK")
                .and_then(|path| std::fs::read(path).ok())
                .filter(|bytes| bytes.len() <= 2_000_000)
                .and_then(|bytes| decode(&bytes).ok())
                .map(Arc::new)
        } else {
            None
        };
        while !stop.load(Ordering::Relaxed) {
            while let Ok(command) = rx.try_recv() {
                if let Command::Open {
                    source,
                    title,
                    context,
                    advertisement,
                } = command
                {
                    let _ = crate::source::open(&source, &title, &context, advertisement, &stop);
                    continue;
                }
                if let Some(m) = &manager {
                    let _ = execute(m, command, &stop);
                    next = Instant::now();
                }
            }
            if Instant::now() >= next {
                next = Instant::now() + Duration::from_millis(750);
                if manager.is_none() {
                    manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
                        .and_then(|o| winrt::wait(o, &stop, Duration::from_secs(3)))
                        .ok();
                }
                if let Some(m) = &manager {
                    let previous = shared
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .media
                        .clone();
                    match poll(m, &stop, &previous, &mut key, &mut artwork) {
                        Ok(media) => {
                            let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
                            let changed = (
                                &s.media.source,
                                &s.media.title,
                                &s.media.artist,
                                &s.media.album,
                                s.media.playing,
                                s.media.previous,
                                s.media.next,
                                s.media.toggle,
                            ) != (
                                &media.source,
                                &media.title,
                                &media.artist,
                                &media.album,
                                media.playing,
                                media.previous,
                                media.next,
                                media.toggle,
                            ) || (
                                s.media.position,
                                s.media.duration,
                                s.media.seek,
                                s.media.min_seek,
                                s.media.max_seek,
                            ) != (
                                media.position,
                                media.duration,
                                media.seek,
                                media.min_seek,
                                media.max_seek,
                            ) || match (&s.media.artwork, &media.artwork) {
                                (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
                                (None, None) => false,
                                _ => true,
                            };
                            s.media = media;
                            if changed {
                                s.revision = s.revision.wrapping_add(1);
                            }
                        }
                        Err(_) => {
                            manager = None;
                            let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
                            s.media = Media::default();
                            s.media.title = "Mídia indisponível".into();
                            s.revision = s.revision.wrapping_add(1);
                        }
                    }
                }
            }
            if let Some(image) = &fixture {
                let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
                if !s
                    .media
                    .artwork
                    .as_ref()
                    .is_some_and(|a| Arc::ptr_eq(a, image))
                {
                    s.media.artwork = Some(image.clone());
                    s.revision = s.revision.wrapping_add(1);
                }
            }
            thread::sleep(Duration::from_millis(40));
        }
        drop(manager);
        unsafe {
            RoUninitialize();
        }
    })
}
fn poll(
    manager: &GlobalSystemMediaTransportControlsSessionManager,
    stop: &AtomicBool,
    previous: &Media,
    key: &mut String,
    art: &mut Option<Arc<Artwork>>,
) -> Result<Media> {
    let session = match manager.GetCurrentSession() {
        Ok(v) => v,
        Err(_) => {
            key.clear();
            *art = None;
            return Ok(Media::default());
        }
    };
    let meta = winrt::wait(
        session.TryGetMediaPropertiesAsync()?,
        stop,
        Duration::from_secs(3),
    )?;
    let info = session.GetPlaybackInfo()?;
    let controls = info.Controls()?;
    let status = info.PlaybackStatus()?;
    let playing = status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
    let mut media = Media {
        source: session.SourceAppUserModelId()?.to_string(),
        title: meta.Title()?.to_string(),
        artist: meta.Artist()?.to_string(),
        album: meta.AlbumTitle()?.to_string(),
        playing,
        previous: controls.IsPreviousEnabled()?,
        next: controls.IsNextEnabled()?,
        toggle: controls.IsPlayPauseToggleEnabled()?
            || (if playing {
                controls.IsPauseEnabled()?
            } else {
                controls.IsPlayEnabled()?
            }),
        rate: if playing {
            info.PlaybackRate().and_then(|v| v.Value()).unwrap_or(1.)
        } else {
            0.
        },
        ..Media::default()
    };
    if !media.rate.is_finite() {
        media.rate = 0.;
    }
    if media.title.is_empty() {
        media.title = "Mídia ativa".into();
    }
    if media.artist.is_empty() {
        media.artist = "Sessão do Windows".into();
    }
    let timeline = read_timeline(&session).ok();
    let sampled = Instant::now();
    let utc_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
        + WINDOWS_UNIX_EPOCH_MS;
    media.sync_timeline(previous, timeline, sampled, utc_ms);
    media.seek =
        media.max_seek > media.min_seek && controls.IsPlaybackPositionEnabled().unwrap_or(false);
    let current = format!("{}\u{1f}{}", media.source, media.key());
    if *key != current {
        *key = current;
        *art = None;
        if let Ok(reference) = meta.Thumbnail() {
            if let Ok(stream) =
                winrt::wait(reference.OpenReadAsync()?, stop, Duration::from_secs(2))
            {
                if let Ok(size) = stream.Size() {
                    if size > 0 && size <= 2_000_000 {
                        let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
                        if winrt::wait(reader.LoadAsync(size as u32)?, stop, Duration::from_secs(2))
                            .is_ok()
                        {
                            let mut bytes = vec![0; size as usize];
                            if reader.ReadBytes(&mut bytes).is_ok() {
                                *art = decode(&bytes).ok().map(Arc::new);
                            }
                        }
                    }
                }
            }
        }
    }
    media.artwork = art.clone();
    Ok(media)
}
fn read_timeline(session: &GlobalSystemMediaTransportControlsSession) -> Result<Timeline> {
    let t = session.GetTimelineProperties()?;
    let start = t.StartTime()?.Duration / 10_000;
    let duration = (t.EndTime()?.Duration / 10_000 - start).max(0);
    let min_seek = (t.MinSeekTime()?.Duration / 10_000 - start).clamp(0, duration);
    let max_seek = (t.MaxSeekTime()?.Duration / 10_000 - start).clamp(0, duration);
    Ok(Timeline {
        start,
        duration,
        position: (t.Position()?.Duration / 10_000 - start).clamp(0, duration),
        min_seek,
        max_seek: if max_seek > min_seek {
            max_seek
        } else {
            duration
        },
        updated: t
            .LastUpdatedTime()
            .map_or(0, |updated| updated.UniversalTime / 10_000),
    })
}
pub fn decode(bytes: &[u8]) -> Result<Artwork> {
    unsafe {
        let stream =
            SHCreateMemStream(Some(bytes)).ok_or_else(windows::core::Error::from_thread)?;
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let decoder = factory.CreateDecoderFromStream(
            &stream,
            std::ptr::null(),
            WICDecodeMetadataCacheOnLoad,
        )?;
        let frame = decoder.GetFrame(0)?;
        let (mut w, mut h) = (0, 0);
        frame.GetSize(&mut w, &mut h)?;
        if w == 0 || h == 0 || w > 8192 || h > 8192 || w as u64 * h as u64 > 16_777_216 {
            return Err(windows::core::Error::from_hresult(windows::core::HRESULT(
                0x80070057u32 as i32,
            )));
        }
        let scale = (96. / w.max(h) as f64).min(1.);
        w = (w as f64 * scale).max(1.) as u32;
        h = (h as f64 * scale).max(1.) as u32;
        let scaler = factory.CreateBitmapScaler()?;
        scaler.Initialize(&frame, w, h, WICBitmapInterpolationModeFant)?;
        let converter = factory.CreateFormatConverter()?;
        converter.Initialize(
            &scaler,
            &GUID_WICPixelFormat32bppBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.,
            WICBitmapPaletteTypeCustom,
        )?;
        let mut pixels = vec![0; (w * h * 4) as usize];
        converter.CopyPixels(std::ptr::null(), w * 4, &mut pixels)?;
        Ok(Artwork {
            width: w,
            height: h,
            accent: theme::artwork_accent(&pixels),
            pixels,
        })
    }
}
fn execute(
    manager: &GlobalSystemMediaTransportControlsSessionManager,
    command: Command,
    stop: &AtomicBool,
) -> Result<()> {
    let s = manager.GetCurrentSession()?;
    let timeout = Duration::from_secs(3);
    match command {
        Command::Previous => {
            winrt::wait(s.TrySkipPreviousAsync()?, stop, timeout)?;
        }
        Command::Next => {
            winrt::wait(s.TrySkipNextAsync()?, stop, timeout)?;
        }
        Command::Toggle => {
            let p = s.GetPlaybackInfo()?;
            if p.Controls()?.IsPlayPauseToggleEnabled()? {
                winrt::wait(s.TryTogglePlayPauseAsync()?, stop, timeout)?;
            } else if p.PlaybackStatus()?
                == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing
            {
                winrt::wait(s.TryPauseAsync()?, stop, timeout)?;
            } else {
                winrt::wait(s.TryPlayAsync()?, stop, timeout)?;
            }
        }
        Command::Seek { source, title, ms } => {
            if s.SourceAppUserModelId()?.to_string() != source {
                return Ok(());
            }
            let metadata = winrt::wait(s.TryGetMediaPropertiesAsync()?, stop, timeout)?;
            if metadata.Title()?.to_string() != title {
                return Ok(());
            }
            let t = s.GetTimelineProperties()?;
            let start = t.StartTime()?.Duration;
            let duration = t.EndTime()?.Duration.saturating_sub(start).max(0) / 10000;
            if s.GetPlaybackInfo()?
                .Controls()?
                .IsPlaybackPositionEnabled()?
            {
                winrt::wait(
                    s.TryChangePlaybackPositionAsync(
                        start.saturating_add(ms.clamp(0, duration).saturating_mul(10000)),
                    )?,
                    stop,
                    timeout,
                )?;
            }
        }
        Command::Open { .. } => {}
    }
    Ok(())
}
