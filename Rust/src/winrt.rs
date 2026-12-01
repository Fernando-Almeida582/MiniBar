use std::{
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};
use windows::core::{Error, HRESULT, Result, RuntimeType};
use windows_future::{AsyncStatus, IAsyncOperation};
pub fn wait<T: RuntimeType + 'static>(
    operation: IAsyncOperation<T>,
    stop: &AtomicBool,
    timeout: Duration,
) -> Result<T> {
    let start = Instant::now();
    while operation.Status()? == AsyncStatus::Started {
        if stop.load(Ordering::Relaxed) || start.elapsed() > timeout {
            let _ = operation.Cancel();
            return Err(Error::from_hresult(HRESULT(0x800704c7u32 as i32)));
        }
        thread::sleep(Duration::from_millis(15));
    }
    operation.GetResults()
}
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
