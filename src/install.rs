//! Full-Rust per-user installer (replaces install-script.ps1 / uninstall-script.ps1).
//!
//! - `MemGuard.exe --install`   : copy self to Documents\MemGuard\, shortcuts, prompt to start.
//! - `MemGuard.exe --uninstall` : kill others, remove shortcuts + Documents\MemGuard.
use std::path::PathBuf;

pub fn install_dir() -> PathBuf {
    let base = dirs::document_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("MemGuard")
}

pub fn installed_exe() -> PathBuf {
    install_dir().join("MemGuard.exe")
}

fn local_desktop() -> PathBuf {
    PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default()).join("Desktop")
}

fn shown_desktop() -> PathBuf {
    dirs::desktop_dir().unwrap_or_else(local_desktop)
}

fn programs_dir() -> PathBuf {
    let appdata = std::env::var("APPDATA").unwrap_or_default();
    PathBuf::from(appdata)
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs")
}

fn startup_dir() -> PathBuf {
    programs_dir().join("Startup")
}

pub fn startup_lnk() -> PathBuf {
    startup_dir().join("MemGuard.lnk")
}

/// Refuse to run from inside the zip (mirrors the PS guard).
pub fn running_from_zip() -> bool {
    if let Ok(exe) = std::env::current_exe() {
        let s = exe.to_string_lossy();
        return s.contains(".zip\\") || s.contains("\\Temp\\Temp");
    }
    false
}

fn make_shortcut(folder: &std::path::Path, target: &std::path::Path, workdir: &std::path::Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let path = folder.join("MemGuard.lnk");
    let mut sl = mslnk::ShellLink::new(target).map_err(|e| format!("lnk: {:?}", e))?;
    sl.set_working_dir(Some(workdir.to_string_lossy().to_string()));
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
    sl.set_icon_location(Some(format!("{}\\System32\\perfmon.exe,0", windir)));
    sl.set_name(Some("MemGuard - RAM monitor".into()));
    sl.create_lnk(&path)
        .map_err(|e| format!("create_lnk: {:?}", e))?;
    Ok(path)
}

/// Delete our own Mark-of-the-Web (`Zone.Identifier` stream) so SmartScreen
/// calms down. Best-effort: only works on NTFS and only if a mark exists.
fn clear_own_mark_of_web() {
    use windows::Win32::Storage::FileSystem::DeleteFileW;
    use windows::core::HSTRING;
    if let Ok(me) = std::env::current_exe() {
        let stream: HSTRING = format!("{}:Zone.Identifier", me.display()).into();
        unsafe {
            let _ = DeleteFileW(&stream);
        }
    }
}

pub fn do_install() -> i32 {
    use crate::ui;
    if running_from_zip() {
        ui::tell(
            "Please EXTRACT the zip first (right-click > Extract All), then run MemGuard.exe --install from the extracted folder.",
            "MemGuard",
        );
        return 1;
    }
    clear_own_mark_of_web();
    let me = match std::env::current_exe() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("Cannot locate own exe: {}", e);
            return 1;
        }
    };
    let dir = install_dir();
    if let Err(e) = std::fs::create_dir_all(&dir) {
        eprintln!("Cannot create {}: {}", dir.display(), e);
        return 1;
    }
    let dest = installed_exe();
    // If already running from the install dir, skip self-copy.
    if me != dest {
        match std::fs::copy(&me, &dest) {
            Ok(_) => println!("Installed to : {}", dir.display()),
            Err(e) => {
                eprintln!("Copy failed: {}", e);
                return 1;
            }
        }
    } else {
        println!("Installed to : {}", dir.display());
    }

    let mut made: Vec<PathBuf> = Vec::new();
    let ld = local_desktop();
    let sd = shown_desktop();
    for d in [ld, sd].into_iter().collect::<std::collections::HashSet<_>>() {
        match make_shortcut(&d, &dest, &dir) {
            Ok(p) => {
                println!("Desktop      : {}  (exists: {})", p.display(), p.exists());
                made.push(p);
            }
            Err(e) => eprintln!("Could not create shortcut in {}: {}", d.display(), e),
        }
    }
    match make_shortcut(&programs_dir(), &dest, &dir) {
        Ok(p) => println!("Start menu   : press Win key and type MemGuard  (exists: {})", p.exists()),
        Err(e) => eprintln!("Start menu shortcut failed: {}", e),
    }
    println!();
    println!("If the Desktop icon is missing: right-click desktop > View > tick \"Show desktop icons\".");
    println!("After starting, look for the colored number in the system tray (click the ^ arrow if hidden).");
    if ui::ask_yes_no("Start MemGuard now?", "MemGuard") {
        let _ = std::process::Command::new(&dest)
            .current_dir(&dir)
            .spawn();
    }
    ui::tell(&format!("MemGuard installed to {}.", dir.display()), "MemGuard");
    0
}

/// True if any other MemGuard process is still alive.
fn other_instance_alive(self_pid: u32) -> bool {
    if let Ok(mut sys) = sysinfo::System::new() {
        sys.refresh_processes(sysinfo::ProcessesToUpdate::All, false);
        for (pid, p) in sys.processes() {
            if pid.as_u32() == self_pid {
                continue;
            }
            let name = p.name().to_string_lossy().to_lowercase();
            if name == "memguard.exe" || name == "memguard" {
                return true;
            }
        }
    }
    false
}

pub fn do_uninstall() -> i32 {
    let self_pid = std::process::id();
    // Stop other running instances.
    if let Ok(mut sys) = sysinfo::System::new() {
        sys.refresh_processes(sysinfo::ProcessesToUpdate::All, false);
    for (pid, p) in sys.processes() {
        if pid.as_u32() == self_pid {
            continue;
        }
        let name = p.name().to_string_lossy().to_lowercase();
        if name == "memguard.exe" || name == "memguard" {
            #[cfg(windows)]
            unsafe {
                use windows::Win32::System::Threading::{
                    OpenProcess, TerminateProcess, PROCESS_TERMINATE,
                };
                use windows::Win32::Foundation::CloseHandle;
                if let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, pid.as_u32()) {
                    let _ = TerminateProcess(h, 0);
                    let _ = CloseHandle(h);
                }
            }
        }
    }
    }
    // Wait until they are really gone: a dying process still locks its
    // .exe file, which would make the folder removal below fail silently.
    for _ in 0..50 {
        if !other_instance_alive(self_pid) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }

    let cands = vec![
        local_desktop().join("MemGuard.lnk"),
        shown_desktop().join("MemGuard.lnk"),
        startup_lnk(),
        programs_dir().join("MemGuard.lnk"),
    ];
    for p in cands {
        if p.exists() {
            let _ = std::fs::remove_file(&p);
            println!("Removed {}", p.display());
        }
    }
    let dir = install_dir();
    if dir.exists() {
        let _ = std::fs::remove_dir_all(&dir);
        // A file may still be locked on the first try; wait a beat and retry
        // once rather than leaving half an install behind.
        if dir.exists() {
            std::thread::sleep(std::time::Duration::from_millis(1500));
            let _ = std::fs::remove_dir_all(&dir);
        }
        if dir.exists() {
            println!(
                "Could NOT fully remove {} (a file is still in use) - reboot and delete it manually",
                dir.display()
            );
        } else {
            println!("Removed {} (including the activity log)", dir.display());
        }
    }
    println!("MemGuard uninstalled.");
    crate::ui::tell("MemGuard uninstalled.", "MemGuard");
    0
}
