//! Shared mutable settings + runtime state (ports `$script:` globals).
use std::collections::{HashMap, HashSet};

/// Process names never put into Efficiency mode / never trimmed.
/// Case-insensitive compare. Same list as `$EcoSkip` in MemGuard.ps1.
pub const ECO_SKIP: &[&str] = &[
    "explorer", "dwm", "powershell", "pwsh", "WindowsTerminal", "cmd", "conhost",
    "claude", "Code", "devenv", "idea64", "Teams", "ms-teams", "Zoom", "Spotify",
    "slack", "webex", "vlc", "chrome", "msedge", "firefox", "SearchHost",
    "StartMenuExperienceHost", "ShellExperienceHost", "TextInputHost", "LockApp",
];

pub fn is_skipped(name: &str) -> bool {
    ECO_SKIP.iter().any(|s| s.eq_ignore_ascii_case(name))
}

pub struct Settings {
    pub threshold: u8,      // RAM % that triggers auto-trim / Medium
    pub active: bool,       // false = click-only (default)
    pub auto_free: bool,
    pub eco_on: bool,
    pub idle_min: u64,      // minutes without focus before Eco
    pub cooldown_s: u64,
    pub notify: bool,
    pub last_trim: Option<std::time::Instant>,
    pub warned: bool,
    pub tick: u64,
    pub last_fg: HashMap<u32, std::time::Instant>,
    pub throttled: HashMap<u32, String>, // pid -> process name
    pub pg_hist: Vec<f64>,  // Pages Output/sec rolling (max 3)
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            threshold: 85,
            active: false,
            auto_free: true,
            eco_on: true,
            idle_min: 15,
            cooldown_s: 120,
            notify: true,
            last_trim: None,
            warned: false,
            tick: 0,
            last_fg: HashMap::new(),
            throttled: HashMap::new(),
            pg_hist: Vec::new(),
        }
    }
}

impl Settings {
    pub fn cooldown_elapsed(&self) -> bool {
        match self.last_trim {
            None => true,
            Some(t) => t.elapsed().as_secs() > self.cooldown_s,
        }
    }

    /// Prune dead PIDs (process exited) from tracking maps.
    pub fn prune_dead(&mut self, alive: &HashSet<u32>) {
        self.throttled.retain(|pid, _| alive.contains(pid));
        self.last_fg.retain(|pid, _| alive.contains(pid));
    }
}
