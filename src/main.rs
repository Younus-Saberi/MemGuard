//! MemGuard (Rust) - lightweight tray app: memory-pressure gauge, auto trim,
//! automatic Efficiency mode. Ports files/MemGuard.ps1 with 100% parity.
//!
//! Release builds use the GUI subsystem (no console window). CLI modes
//! (--help/--install/--uninstall) attach to the parent console when there
//! is one and fall back to message boxes otherwise (see ui.rs).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod eco;
mod install;
mod log;
mod native;
mod pressure;
mod settings;
mod temp;
mod top;
mod tray;
mod trim;
mod ui;

use muda::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use settings::Settings;
use tray_icon::{TrayIcon, TrayIconBuilder};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::WindowId;

fn print_help() {
    ui::show_help(
        &[
            "MemGuard - lightweight RAM helper for Windows 10/11",
            "",
            "Usage:",
            "  MemGuard.exe            run tray app (default)",
            "  MemGuard.exe --install    per-user install (shortcuts, no admin)",
            "  MemGuard.exe --uninstall  remove shortcuts + Documents\\MemGuard",
            "  MemGuard.exe --help       show this help",
        ],
        "MemGuard",
    );
}

/// Second launch exits quietly (prevents duplicate tray icons).
fn already_running() -> bool {
    unsafe {
        use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
        use windows::Win32::System::Threading::CreateMutexW;
        use windows::core::w;
        match CreateMutexW(None, false, w!("MemGuard_SingleInstance")) {
            Ok(h) => {
                // Hold for process lifetime (leaked on purpose).
                let _guard: &'static _ = Box::leak(Box::new(h));
                GetLastError() == ERROR_ALREADY_EXISTS
            }
            Err(_) => false,
        }
    }
}

fn build_menu(s: &Settings) -> (Menu, MenuHandles) {
    let status_ram = MenuItem::with_id("status_ram", "RAM: ...", false, None);
    let status_pr = MenuItem::with_id("status_pr", "Pressure: ...", false, None);
    let menu = Menu::new();
    let _ = menu.append(&status_ram);
    let _ = menu.append(&status_pr);
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&MenuItem::with_id("optimize", "Optimize now (free memory + background apps)", true, None));
    let _ = menu.append(&MenuItem::with_id("restore", "Restore all apps to normal", true, None));
    let _ = menu.append(&MenuItem::with_id("console", "Show live console (what MemGuard is doing)", true, None));
    let _ = menu.append(&MenuItem::with_id("top", "Show top memory apps", true, None));
    let _ = menu.append(&MenuItem::with_id("ecolist", "Show apps in Efficiency mode", true, None));
    let _ = menu.append(&MenuItem::with_id("temp", "Delete temp files older than 7 days", true, None));
    let _ = menu.append(&MenuItem::with_id("log", "Open activity log", true, None));
    let notify = CheckMenuItem::with_id("notify", "Show notifications", true, s.notify, None);
    let _ = menu.append(&notify);
    let _ = menu.append(&PredefinedMenuItem::separator());
    let active = CheckMenuItem::with_id("active", "Run automatically (off = only when I click)", true, s.active, None);
    let _ = menu.append(&active);
    let autofree = CheckMenuItem::with_id("autofree", "  Auto-free when RAM is high", true, s.auto_free, None);
    let _ = menu.append(&autofree);
    let eco = CheckMenuItem::with_id("eco", "  Efficiency mode for idle apps", true, s.eco_on, None);
    let _ = menu.append(&eco);
    let thr = Submenu::with_id("thr", "RAM threshold", true);
    let mut thr_items = Vec::new();
    for v in [75u8, 80, 85, 90] {
        let it = CheckMenuItem::with_id(
            format!("thr{}", v),
            format!("{}%", v),
            true,
            v == s.threshold,
            None,
        );
        let _ = thr.append(&it);
        thr_items.push((v, it));
    }
    let _ = menu.append(&thr);
    let idle = Submenu::with_id("idle", "Idle time before Efficiency mode", true);
    let mut idle_items = Vec::new();
    for v in [5u64, 15, 30, 60] {
        let it = CheckMenuItem::with_id(
            format!("idle{}", v),
            format!("{} min", v),
            true,
            v == s.idle_min,
            None,
        );
        let _ = idle.append(&it);
        idle_items.push((v, it));
    }
    let _ = menu.append(&idle);
    let startup = CheckMenuItem::with_id(
        "startup",
        "Start with Windows",
        true,
        install::startup_lnk().exists(),
        None,
    );
    let _ = menu.append(&startup);
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&MenuItem::with_id("exit", "Exit", true, None));
    let handles = MenuHandles {
        status_ram,
        status_pr,
        notify,
        active,
        autofree,
        eco,
        thr: thr_items,
        idle: idle_items,
        startup,
    };
    (menu, handles)
}

/// Cloned handles to every menu item that needs live updates
/// (muda items are Arc-backed, so clones stay in sync with the shown menu).
#[derive(Clone)]
struct MenuHandles {
    status_ram: MenuItem,
    status_pr: MenuItem,
    notify: CheckMenuItem,
    active: CheckMenuItem,
    autofree: CheckMenuItem,
    eco: CheckMenuItem,
    thr: Vec<(u8, CheckMenuItem)>,
    idle: Vec<(u64, CheckMenuItem)>,
    startup: CheckMenuItem,
}

fn handle_menu(id: &str, s: &mut Settings, tray: Option<&TrayIcon>, h: Option<&MenuHandles>) {
    let _ = tray;
    let h = match h {
        Some(h) => h,
        None => return, // headless: no menu to sync
    };
    match id {
        "optimize" => {
            log::write_log("You clicked: Optimize now");
            trim::invoke_trim_notify(s, "Manual");
            eco::invoke_efficiency(s, true);
        }
        "restore" => {
            eco::clear_efficiency(s);
            log::send_note("MemGuard", "All apps restored to normal", s.notify);
        }
        "console" => {
            log::write_log("Console opened");
            let lp = log::log_path();
            let cmd = format!(
                "$Host.UI.RawUI.WindowTitle='MemGuard live log'; Get-Content -Path '{}' -Tail 30 -Wait",
                lp.display()
            );
            let _ = std::process::Command::new("powershell.exe")
                .args(["-NoProfile", "-NoExit", "-Command", &cmd])
                .spawn();
        }
        "top" => {
            let t = top::format_top(&top::get_top_apps(5));
            log::send_note("Top memory apps", &t, true);
        }
        "ecolist" => {
            let t = if s.throttled.is_empty() {
                "None right now".to_string()
            } else {
                let mut v: Vec<String> = s.throttled.values().cloned().collect();
                v.sort();
                v.dedup();
                v.join(", ")
            };
            log::send_note("Efficiency mode", &t, true);
        }
        "temp" => {
            let n = temp::clean_temp_older_than_7d();
            log::send_note("MemGuard", &format!("Old temp files removed ({})", n), s.notify);
        }
        "log" => {
            let p = log::log_path();
            if !p.exists() {
                log::write_log("Log created");
            }
            let _ = std::process::Command::new("notepad.exe").arg(&p).spawn();
        }
        "notify" => {
            s.notify = !s.notify;
            h.notify.set_checked(s.notify);
        }
        "active" => {
            s.active = !s.active;
            h.active.set_checked(s.active);
            log::write_log(&format!(
                "Automatic mode: {}",
                if s.active { "ON" } else { "OFF - acts only on click" }
            ));
        }
        "autofree" => {
            s.auto_free = !s.auto_free;
            h.autofree.set_checked(s.auto_free);
        }
        "eco" => {
            s.eco_on = !s.eco_on;
            h.eco.set_checked(s.eco_on);
            if !s.eco_on {
                eco::clear_efficiency(s);
            }
        }
        id if id.starts_with("thr") => {
            if let Ok(v) = id[3..].parse::<u8>() {
                s.threshold = v;
                for (val, item) in &h.thr {
                    item.set_checked(*val == v);
                }
            }
        }
        id if id.starts_with("idle") => {
            if let Ok(v) = id[4..].parse::<u64>() {
                s.idle_min = v;
                for (val, item) in &h.idle {
                    item.set_checked(*val == v);
                }
            }
        }
        "startup" => {
            toggle_startup();
            h.startup.set_checked(install::startup_lnk().exists());
        }
        _ => {}
    }
}

fn toggle_startup() {
    let lnk = install::startup_lnk();
    if lnk.exists() {
        let _ = std::fs::remove_file(&lnk);
    } else if let Ok(me) = std::env::current_exe() {
        if let Some(dir) = me.parent() {
            let folder = dir.to_path_buf();
            if let Ok(mut sl) = mslnk::ShellLink::new(&me) {
                sl.set_working_dir(Some(folder.to_string_lossy().to_string()));
                let windir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
                sl.set_icon_location(Some(format!("{}\\System32\\perfmon.exe,0", windir)));
                sl.set_name(Some("MemGuard - RAM monitor".into()));
                if let Some(parent) = lnk.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = sl.create_lnk(&lnk);
            }
        }
    }
}

fn run_tray() -> i32 {
    if already_running() {
        log::write_log("MemGuard already running - exiting");
        return 0;
    }
    log::write_log("MemGuard started - acts only when you click 'Optimize now' (automatic mode is OFF)");
    // First-run hint so the user knows where the app lives (no auto-shortcut,
    // no taskbar pin — both are explicit user actions by design).
    let marker = install::install_dir().join(".welcomed");
    if !marker.exists() {
        log::send_note(
            "MemGuard is running",
            "Look for the % number in the system tray (click ^ if hidden). Right-click it for options.",
            true,
        );
        let _ = std::fs::create_dir_all(install::install_dir());
        let _ = std::fs::write(&marker, "1");
    }
    let event_loop = match EventLoop::new() {
        Ok(el) => el,
        Err(e) => {
            log::write_log(&format!("Event loop unavailable ({:?}) - running headless", e));
            return run_headless();
        }
    };
    let mut app = App::new();
    match event_loop.run_app(&mut app) {
        Ok(()) => 0,
        Err(e) => {
            log::write_log(&format!("Event loop error ({:?}) - running headless", e));
            run_headless()
        }
    }
}

/// Fallback when no event loop is available: log-only mode (no tray menu).
fn run_headless() -> i32 {
    let mut s = Settings::default();
    loop {
        std::thread::sleep(std::time::Duration::from_secs(10));
        do_tick(&mut s, None, None);
    }
}

/// The 10s timer tick (first tick after 1s — mirrors the PS timer).
/// Status lines are rewritten every tick so the menu always shows live
/// values, exactly like the reference build.
fn do_tick(s: &mut Settings, tray: Option<&TrayIcon>, h: Option<&MenuHandles>) {
    s.tick += 1;
    let u = pressure::get_usage();
    let pr = pressure::get_pressure(s, u);
    if let Some(h) = h {
        h.status_ram.set_text(format!("RAM: {}% used", u));
        h.status_pr.set_text(format!(
            "Pressure: {}   |   Efficiency apps: {}",
            pr.as_str(),
            s.throttled.len()
        ));
    }
    let rgb = tray::color_for_pressure(pr);
    if let Some(t) = tray {
        if let Some(ic) = tray::make_icon(&format!("{}", u), rgb) {
            let _ = t.set_icon(Some(ic));
        }
        let _ = t.set_tooltip(Some(format!("RAM {}% - pressure {}", u, pr.as_str())));
    }
    if s.tick % 6 == 1 {
        let auto = if s.active { "True" } else { "False" };
        log::write_log(&format!(
            "Check: RAM {}%, pressure {}, Efficiency apps {}, automatic={}",
            u,
            pr.as_str(),
            s.throttled.len(),
            auto
        ));
    }
    if s.active && s.auto_free && u >= s.threshold && s.cooldown_elapsed() {
        trim::invoke_trim_notify(s, &format!("Auto - RAM was {}%", u));
    }
    if pr == pressure::Pressure::High && !s.warned {
        s.warned = true;
        let t = top::format_top(&top::get_top_apps(3));
        log::send_note(
            "Memory pressure is HIGH - consider closing",
            &t,
            s.notify,
        );
    }
    if pr == pressure::Pressure::Low {
        s.warned = false;
    }
    eco::restore_foreground(s);
    if s.active && s.eco_on && s.tick % 6 == 1 {
        eco::invoke_efficiency(s, false);
    }
}

struct App {
    settings: Settings,
    tray: Option<TrayIcon>,
    handles: Option<MenuHandles>,
    next_tick: std::time::Instant,
}

impl App {
    fn new() -> Self {
        Self {
            settings: Settings::default(),
            tray: None,
            handles: None,
            // Fallback until resumed() runs an immediate first tick, then every 10s.
            next_tick: std::time::Instant::now() + std::time::Duration::from_secs(1),
        }
    }
}

impl ApplicationHandler<()> for App {
    fn resumed(&mut self, _event_loop: &ActiveEventLoop) {
        if self.tray.is_some() {
            return;
        }
        let (menu, handles) = build_menu(&self.settings);
        let icon = tray::make_icon("..", (128, 128, 128)).expect("icon");
        self.tray = TrayIconBuilder::new()
            .with_menu_on_left_click(true)
            .with_menu(Box::new(menu))
            .with_tooltip("MemGuard starting...")
            .with_icon(icon)
            .build()
            .ok();
        if self.tray.is_none() {
            log::write_log("Tray icon unavailable - running headless (log only)");
        }
        self.handles = Some(handles);
        // Immediate first tick: live number + color within milliseconds of
        // startup (the gray ".." icon is the only loading state, by design).
        do_tick(
            &mut self.settings,
            self.tray.as_ref(),
            self.handles.as_ref(),
        );
        self.next_tick = std::time::Instant::now() + std::time::Duration::from_secs(10);
    }

    fn window_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        _event: WindowEvent,
    ) {
        // MemGuard creates no windows; all interaction is via the tray menu.
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // Drain menu clicks (left- and right-click both open the menu now).
        while let Ok(ev) = MenuEvent::receiver().try_recv() {
            let id = ev.id.0.clone();
            if id == "exit" {
                eco::clear_efficiency(&mut self.settings);
                log::write_log("MemGuard stopped");
                event_loop.exit();
                return;
            }
            handle_menu(
                &id,
                &mut self.settings,
                self.tray.as_ref(),
                self.handles.as_ref(),
            );
        }
        if std::time::Instant::now() >= self.next_tick {
            do_tick(
                &mut self.settings,
                self.tray.as_ref(),
                self.handles.as_ref(),
            );
            self.next_tick = std::time::Instant::now() + std::time::Duration::from_secs(10);
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_tick));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("--help") | Some("-h") | Some("/?") => {
            print_help();
        }
        Some("--install") => {
            std::process::exit(install::do_install());
        }
        Some("--uninstall") => {
            std::process::exit(install::do_uninstall());
        }
        Some(unknown) => {
            eprintln!("Unknown argument: {}", unknown);
            print_help();
            std::process::exit(1);
        }
        None => {
            std::process::exit(run_tray());
        }
    }
}
