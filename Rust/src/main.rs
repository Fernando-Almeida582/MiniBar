#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod artwork;
mod battery;
mod config;
mod diagnostics;
mod extras;
mod layout;
mod lyrics;
mod media;
mod model;
mod native;
#[cfg(test)]
mod native_tests;
mod paint;
mod source;
mod theme;
mod typography;
mod ui;
mod winrt;
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};
fn main() {
    if let Err(error) = run() {
        if std::env::args().any(|a| a == "--smoke-test" || a == "--memory-profile") {
            eprintln!("{error}");
            std::process::exit(1);
        }
        unsafe {
            let message = winrt::wide(&format!("Não foi possível iniciar o MiniBar.\n{error}"));
            windows::Win32::UI::WindowsAndMessaging::MessageBoxW(
                None,
                windows::core::PCWSTR(message.as_ptr()),
                windows::core::w!("MiniBar"),
                windows::Win32::UI::WindowsAndMessaging::MB_ICONERROR,
            );
        }
    }
}
fn run() -> windows::core::Result<()> {
    use windows::{
        Win32::{Foundation::*, System::Threading::*, UI::WindowsAndMessaging::*},
        core::w,
    };
    let smoke = std::env::args().any(|a| a == "--smoke-test" || a == "--memory-profile");
    let mutex = unsafe {
        CreateMutexW(
            None,
            true,
            if smoke {
                w!("Local\\MiniBar.Rust.Smoke")
            } else {
                w!("Local\\MeuPlayer.2026")
            },
        )?
    };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        unsafe {
            MessageBoxW(
                None,
                w!(
                    "O MiniBar ou o Meu Player já está aberto. Encerre a versão anterior pela bandeja antes de abrir esta cópia."
                ),
                w!("MiniBar"),
                MB_ICONINFORMATION,
            );
            let _ = CloseHandle(mutex);
        }
        return Ok(());
    }
    let config = Arc::new(Mutex::new(if smoke {
        let mut value = config::Config::default();
        if let Some(index) = std::env::var("MINIBAR_SMOKE_THEME")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .filter(|i| *i < theme::THEMES.len())
        {
            value.theme = index;
        }
        value
    } else {
        config::Config::load()
    }));
    let snapshot = Arc::new(Mutex::new(model::Snapshot::default()));
    let stop = Arc::new(AtomicBool::new(false));
    let lyrics = Arc::new(Mutex::new(extras::LyricState::default()));
    let spaces = native::SpaceCache::default();
    let (tx, rx) = mpsc::sync_channel(32);
    let workers = [
        media::spawn(snapshot.clone(), rx, stop.clone()),
        extras::spawn_batteries(snapshot.clone(), config.clone(), stop.clone()),
        extras::spawn_lyrics(
            snapshot.clone(),
            config.clone(),
            lyrics.clone(),
            stop.clone(),
        ),
        native::scan_spaces(spaces.clone(), stop.clone()),
    ];
    let result = ui::run(config, snapshot, lyrics, spaces, tx, stop.clone());
    stop.store(true, Ordering::Relaxed);
    let start = Instant::now();
    for worker in workers {
        while !worker.is_finished() && start.elapsed() < Duration::from_secs(2) {
            std::thread::sleep(Duration::from_millis(20));
        }
        if worker.is_finished() {
            let _ = worker.join();
        }
    }
    unsafe {
        let _ = CloseHandle(mutex);
    }
    result
}
