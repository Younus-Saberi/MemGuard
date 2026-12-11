//! %TEMP% cleanup older than 7 days (click-only, ports the temp menu item).
use std::time::{Duration, SystemTime};

pub fn clean_temp_older_than_7d() -> usize {
    let tmp = std::env::var_os("TEMP")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let cutoff = SystemTime::now() - Duration::from_secs(7 * 24 * 3600);
    let mut removed = 0usize;
    let mut stack = vec![tmp];
    while let Some(dir) = stack.pop() {
        let entries = match std::fs::read_dir(&dir) {
            Ok(e) => e,
            Err(_) => continue,
        };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let old = e
                .metadata()
                .and_then(|m| m.modified())
                .map(|t| t < cutoff)
                .unwrap_or(false);
            if old && std::fs::remove_file(&p).is_ok() {
                removed += 1;
            }
        }
    }
    removed
}
