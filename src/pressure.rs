//! Memory reading + pressure gauge (ports Get-Usage / Get-Pressure).
use crate::settings::Settings;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pressure {
    Low,
    Medium,
    High,
}

impl Pressure {
    pub fn as_str(&self) -> &'static str {
        match self {
            Pressure::Low => "Low",
            Pressure::Medium => "Medium",
            Pressure::High => "High",
        }
    }
}

/// RAM % used (ports Get-Usage via Win32_OperatingSystem).
pub fn get_usage() -> u8 {
    unsafe {
        use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        let mut st = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        if GlobalMemoryStatusEx(&mut st).is_ok() {
            return st.dwMemoryLoad as u8;
        }
    }
    0
}

/// % Committed Bytes In Use, approximated from pagefile counters
/// (commit charge = total pagefile - available pagefile).
/// Falls back to 0.0 on error (e.g. localized Windows) — caller then
/// relies on RAM% only, per spec.
pub fn get_commit_pct() -> f64 {
    unsafe {
        use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        let mut st = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        if GlobalMemoryStatusEx(&mut st).is_ok() && st.ullTotalPageFile > 0 {
            let used = st.ullTotalPageFile.saturating_sub(st.ullAvailPageFile);
            return 100.0 * used as f64 / st.ullTotalPageFile as f64;
        }
    }
    0.0
}

/// Memory\Pages Output/sec via PDH (English counter name, so it works on
/// localized Windows too). Query handle is opened once and kept for the
/// process lifetime; any failure degrades to 0.0 (gauge falls back to
/// RAM% + commit%, per spec).
fn get_pages_output_per_sec() -> f64 {
    use std::sync::{Mutex, OnceLock};
    use windows::Win32::System::Performance::*;
    use windows::core::{HSTRING, PCWSTR};

    struct Pdh {
        query: isize,
        counter: isize,
    }
    // Handles are only touched on the timer thread, behind a Mutex.
    unsafe impl Send for Pdh {}
    static PDH: OnceLock<Mutex<Option<Pdh>>> = OnceLock::new();

    let lock = PDH.get_or_init(|| Mutex::new(None));
    let mut guard = match lock.lock() {
        Ok(g) => g,
        Err(_) => return 0.0,
    };
    unsafe {
        if guard.is_none() {
            let mut q = PDH_HQUERY::default();
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut q) != 0 {
                return 0.0;
            }
            let mut c = PDH_HCOUNTER::default();
            let path: HSTRING = "\\Memory\\Pages Output/sec".into();
            if PdhAddEnglishCounterW(q, &path, 0, &mut c) != 0 {
                let _ = PdhCloseQuery(q);
                return 0.0;
            }
            let _ = PdhCollectQueryData(q); // baseline sample
            *guard = Some(Pdh {
                query: q.0 as isize,
                counter: c.0 as isize,
            });
            return 0.0; // a rate needs two samples; next tick has one
        }
        let st = guard.as_ref().unwrap();
        let q = PDH_HQUERY(st.query as *mut _);
        let c = PDH_HCOUNTER(st.counter as *mut _);
        if PdhCollectQueryData(q) != 0 {
            return 0.0;
        }
        let mut val = PDH_FMT_COUNTERVALUE::default();
        if PdhGetFormattedCounterValue(c, PDH_FMT_DOUBLE, None, &mut val) != 0 {
            return 0.0;
        }
        if val.CStatus != 0 {
            return 0.0;
        }
        val.Anonymous.doubleValue.max(0.0)
    }
}

/// Mac-style memory pressure (ports Get-Pressure). Never uses Pages Input/sec.
pub fn get_pressure(s: &mut Settings, usage: u8) -> Pressure {
    let commit = get_commit_pct();
    let pages = get_pages_output_per_sec();
    s.pg_hist.push(pages);
    if s.pg_hist.len() > 3 {
        s.pg_hist.remove(0);
    }
    let avg: f64 = if s.pg_hist.is_empty() {
        0.0
    } else {
        s.pg_hist.iter().sum::<f64>() / s.pg_hist.len() as f64
    };

    if commit >= 95.0 || (usage >= 90 && avg > 200.0) {
        Pressure::High
    } else if usage >= s.threshold || commit >= 85.0 || avg > 200.0 {
        Pressure::Medium
    } else {
        Pressure::Low
    }
}
