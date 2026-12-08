use std::time::Instant;
use windows_sys::Win32::{
    Foundation::*,
    System::{ProcessStatus::*, Threading::*},
};
#[derive(Clone, Debug)]
pub struct Sample {
    pub time: Instant,
    pub cpu_time: f64,
    pub cpu_percent: f64,
    pub working_set: u64,
    pub private: u64,
    pub handles: u32,
    pub gdi: u32,
    pub user: u32,
    pub windows: String,
}
pub fn sample(previous: Option<&Sample>) -> Sample {
    unsafe {
        let p = GetCurrentProcess();
        let mut times: [FILETIME; 4] = std::mem::zeroed();
        GetProcessTimes(
            p,
            &mut times[0],
            &mut times[1],
            &mut times[2],
            &mut times[3],
        );
        let value = |t: FILETIME| ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64;
        let cpu_time = (value(times[2]) + value(times[3])) as f64 / 10_000_000.;
        let time = Instant::now();
        let cpu_percent = previous
            .map(|old| {
                ((cpu_time - old.cpu_time) / time.duration_since(old.time).as_secs_f64() * 100.)
                    .max(0.)
            })
            .unwrap_or(0.);
        let mut memory: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
        memory.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        GetProcessMemoryInfo(
            p,
            &mut memory as *mut _ as *mut PROCESS_MEMORY_COUNTERS,
            memory.cb,
        );
        let mut handles = 0;
        GetProcessHandleCount(p, &mut handles);
        Sample {
            time,
            cpu_time,
            cpu_percent,
            working_set: memory.WorkingSetSize as u64,
            private: memory.PrivateUsage as u64,
            handles,
            gdi: GetGuiResources(p, GR_GDIOBJECTS),
            user: GetGuiResources(p, GR_USEROBJECTS),
            windows: windows_version(),
        }
    }
}
fn windows_version() -> String {
    #[repr(C)]
    struct Version {
        size: u32,
        major: u32,
        minor: u32,
        build: u32,
        platform: u32,
        service: [u16; 128],
    }
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn RtlGetVersion(v: *mut Version) -> i32;
    }
    let mut v = Version {
        size: std::mem::size_of::<Version>() as u32,
        major: 0,
        minor: 0,
        build: 0,
        platform: 0,
        service: [0; 128],
    };
    if unsafe { RtlGetVersion(&mut v) } == 0 {
        format!(
            "Windows {} ({}.{}), build {}",
            if v.build >= 22000 { "11" } else { "10" },
            v.major,
            v.minor,
            v.build
        )
    } else {
        "Windows — версия недоступна".into()
    }
}
