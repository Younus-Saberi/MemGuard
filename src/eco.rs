//! Efficiency-mode engine (ports Restore-Foreground / Invoke-Efficiency / Clear-Efficiency).
use crate::log;
use crate::native;
use crate::settings::{is_skipped, Settings};

const ECO_MIN_WS: u64 = 150 * 1024 * 1024; // 150 MB

/// Always runs every tick in EVERY mode: an app you switch back to returns
/// to normal immediately, even in click-only mode.
pub fn restore_foreground(s: &mut Settings) {
    let fg = native::foreground_pid();
    if fg == 0 {
        return;
    }
    s.last_fg.insert(fg, std::time::Instant::now());
    if let Some(name) = s.throttled.remove(&fg) {
        let _ = native::set_eco(fg, false);
        log::write_log(&format!("Efficiency mode OFF (you returned to): {}", name));
    }
}

pub fn invoke_efficiency(s: &mut Settings, force: bool) {
    let now = std::time::Instant::now();
    let fg = native::foreground_pid();
    let self_pid = std::process::id();
    let mut newly: Vec<String> = Vec::new();
    let mut restored: Vec<String> = Vec::new();

    if let Some(name) = s.throttled.remove(&fg) {
        let _ = native::set_eco(fg, false);
        restored.push(name);
    }
    if fg != 0 {
        s.last_fg.insert(fg, now);
    }

    let mut sys = match sysinfo::System::new() {
        Ok(s) => s,
        Err(_) => {
            log::write_log("Efficiency pass skipped: process list unavailable");
            return;
        }
    };
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let mut alive = std::collections::HashSet::new();

    for (pid, proc_) in sys.processes() {
        let pid_u32 = pid.as_u32();
        alive.insert(pid_u32);
        if pid_u32 == fg || pid_u32 == self_pid {
            continue;
        }
        let name_os = proc_.name().to_string_lossy().to_string();
        let stem = name_os
            .strip_suffix(".exe")
            .unwrap_or(&name_os)
            .to_string();
        if is_skipped(&stem) {
            continue;
        }
        // GUI apps only (main window present).
        if !native::has_main_window(pid_u32) {
            continue;
        }
        if s.throttled.contains_key(&pid_u32) {
            continue;
        }
        let first_seen = !s.last_fg.contains_key(&pid_u32);
        if first_seen {
            s.last_fg.insert(pid_u32, now);
            if !force {
                continue;
            }
        }
        let idle_ok = force
            || s
                .last_fg
                .get(&pid_u32)
                .map(|t| now.duration_since(*t).as_secs() >= s.idle_min * 60)
                .unwrap_or(false);
        if idle_ok
            && proc_.memory() >= ECO_MIN_WS
            && native::set_eco(pid_u32, true)
        {
            let mb = proc_.memory() / 1024 / 1024;
            s.throttled.insert(pid_u32, stem.clone());
            newly.push(format!("{} ({} MB)", stem, mb));
        }
    }

    s.prune_dead(&alive);

    if !newly.is_empty() {
        log::send_note("Efficiency mode ON", &newly.join(", "), s.notify);
    } else if force {
        log::send_note(
            "Efficiency mode",
            "No eligible background apps (need 150 MB+, not browsers/tools)",
            s.notify,
        );
    }
    if !restored.is_empty() {
        log::write_log(&format!(
            "Efficiency mode OFF (you returned to): {}",
            restored.join(", ")
        ));
    }
}

pub fn clear_efficiency(s: &mut Settings) {
    if s.throttled.is_empty() {
        return;
    }
    let names: Vec<String> = s.throttled.values().cloned().collect();
    for pid in s.throttled.keys().cloned().collect::<Vec<_>>() {
        let _ = native::set_eco(pid, false);
    }
    s.throttled.clear();
    log::write_log(&format!("Efficiency mode OFF for all: {}", names.join(", ")));
}
