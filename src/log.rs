//! Activity log + notifications (ports Write-Log / Send-Note).
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

pub fn log_path() -> PathBuf {
    let base = dirs::document_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("MemGuard").join("memguard.log")
}

pub fn write_log(msg: &str) {
    let path = log_path();
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    // Self-trim when larger than 512 KB: keep last 500 lines.
    if let Ok(meta) = fs::metadata(&path) {
        if meta.len() > 512 * 1024 {
            if let Ok(content) = fs::read_to_string(&path) {
                let lines: Vec<&str> = content.lines().collect();
                let keep = lines.iter().rev().take(500).rev();
                let joined: Vec<&str> = keep.cloned().collect();
                let _ = fs::write(&path, joined.join("\n"));
            }
        }
    }
    let ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "{}  {}", ts, msg);
    }
}

pub fn send_note(title: &str, text: &str, notify_enabled: bool) {
    write_log(&format!("{} - {}", title, text));
    if notify_enabled {
        let _ = notify_rust::Notification::new()
            .summary(title)
            .body(text)
            .show();
    }
}
