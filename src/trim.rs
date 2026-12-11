//! Working-set trim (ports Invoke-Trim / Invoke-TrimNotify).
use crate::log;
use crate::native;
use crate::pressure;
use crate::settings::{is_skipped, Settings};
use std::collections::HashSet;

/// Trim working sets of all eligible processes. Returns "before% -> after%".
pub fn invoke_trim() -> String {
    let fg = native::foreground_pid();
    let self_pid = std::process::id();
    let before = pressure::get_usage();

    let mut sys = match sysinfo::System::new() {
        Ok(s) => s,
        Err(_) => return format!("{}% -> ?%", before),
    };
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    for (pid, proc_) in sys.processes() {
        let pid_u32 = pid.as_u32();
        if pid_u32 == fg || pid_u32 == self_pid || pid_u32 <= 4 {
            continue;
        }
        let name = proc_.name().to_string_lossy();
        // Strip ".exe" for comparison with the PS skip list.
        let stem = name.strip_suffix(".exe").unwrap_or(&name);
        if is_skipped(stem) {
            continue;
        }
        let _ = native::empty_working_set(pid_u32);
    }
    let after = pressure::get_usage();
    format!("{}% -> {}%", before, after)
}

pub fn invoke_trim_notify(s: &mut Settings, why: &str) {
    let r = invoke_trim();
    s.last_trim = Some(std::time::Instant::now());
    log::send_note(
        "MemGuard freed memory",
        &format!("{}. RAM use {}", why, r),
        s.notify,
    );
}

/// Collect alive PIDs (for pruning tracking maps).
#[allow(dead_code)]
pub fn alive_pids() -> HashSet<u32> {
    let mut sys = match sysinfo::System::new() {
        Ok(s) => s,
        Err(_) => return HashSet::new(),
    };
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, false);
    sys.processes().keys().map(|p| p.as_u32()).collect()
}
