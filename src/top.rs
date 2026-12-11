//! Top memory apps (ports Get-TopApps).
use std::collections::HashMap;

pub struct TopApp {
    pub name: String,
    pub mb: u64,
}

/// Group by process name, sum WorkingSet, sort desc, take n.
pub fn get_top_apps(n: usize) -> Vec<TopApp> {
    let mut sys = match sysinfo::System::new() {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let mut map: HashMap<String, u64> = HashMap::new();
    for proc_ in sys.processes().values() {
        let name = proc_.name().to_string_lossy().to_string();
        *map.entry(name).or_insert(0) += proc_.memory();
    }
    let mut v: Vec<TopApp> = map
        .into_iter()
        .map(|(name, bytes)| TopApp {
            name,
            mb: bytes / 1024 / 1024,
        })
        .collect();
    v.sort_by_key(|a| std::cmp::Reverse(a.mb));
    v.truncate(n);
    v
}

pub fn format_top(apps: &[TopApp]) -> String {
    apps
        .iter()
        .map(|a| format!("{}: {} MB", a.name, a.mb))
        .collect::<Vec<_>>()
        .join(", ")
}
