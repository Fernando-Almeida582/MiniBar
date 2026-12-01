use std::time::Instant;
use windows::Win32::{
    Foundation::FILETIME,
    System::{ProcessStatus::*, Threading::*},
};

pub fn sample(started: Instant, windows: usize) -> serde_json::Value {
    unsafe {
        let mut counters = PROCESS_MEMORY_COUNTERS_EX2::default();
        counters.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
        let valid = GetProcessMemoryInfo(
            GetCurrentProcess(),
            (&mut counters as *mut PROCESS_MEMORY_COUNTERS_EX2).cast(),
            counters.cb,
        )
        .is_ok();
        let (mut creation, mut exit, mut kernel, mut user) = (
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
        );
        let cpu_valid = GetProcessTimes(
            GetCurrentProcess(),
            &mut creation,
            &mut exit,
            &mut kernel,
            &mut user,
        )
        .is_ok();
        let ticks = |t: FILETIME| ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64;
        serde_json::json!({
            "seconds": started.elapsed().as_secs_f64(), "windows":windows,
            "workingSet":valid.then_some(counters.WorkingSetSize),
            "privateBytes":valid.then_some(counters.PrivateUsage),
            "privateWorkingSet":valid.then_some(counters.PrivateWorkingSetSize),
            "cpuMilliseconds":cpu_valid.then_some((ticks(kernel)+ticks(user)) as f64 / 10000.)
        })
    }
}
