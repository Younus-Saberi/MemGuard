# MemGuard → Rust Migration — Developer Tasks

Goal: rewrite MemGuard (`files/MemGuard.ps1`, ~313 lines) in Rust with **100% behavior parity**, single `.exe`, no admin, no runtime deps.

User decisions locked in:
- Tray UI: `tray-icon + winit` (maintained, Win10/11 tested)
- Installer: **Full Rust installer** — `MemGuard.exe --install` / `--uninstall` replaces `install-script.ps1` / `uninstall-script.ps1`. Thin `.bat` launchers remain (no `ExecutionPolicy` needed for exe).
- Scope: 100% parity (all menu items, log, console tail, temp cleanup, thresholds, autostart).
- Toolchain: **locked `x86_64-pc-windows-msvc` (Option 1)** — verified 2026-12-10: `rustc 1.100.0`, `cargo build` OK with default msvc toolchain. Keep code portable so `x86_64-pc-windows-gnu` also builds.

Source of truth: `docs/Build-your-own-AI-prompt.txt` + `files/MemGuard.ps1` + `AGENTS.md`. Do not change behavior unless this file says so.

## Recommended stack

- Rust stable, edition 2021, `x86_64-pc-windows-msvc` release build.
- Crates (pin in `Cargo.toml`, prefer minimal):
  - `tray-icon` — tray icon + context menu + balloons
  - `winit` — event loop / timer (1s first tick, then 10s)
  - `windows` — `Win32_Foundation`, `Win32_System_Memory`, `Win32_System_ProcessStatus` (`EmptyWorkingSet`, `GetPerformanceInfo`), `Win32_System_Threading` (`SetPriorityClass`, `SetProcessInformation`, `OpenProcess`), `Win32_UI_WindowsAndMessaging` (`GetForegroundWindow`, `GetWindowThreadProcessId`), `Win32_System_Diagnostics` / PDH for counters, `Win32_UI_Shell` for known folders (Documents/Desktop/Startup/Programs)
  - `sysinfo` (optional, for top-apps enumeration + `WorkingSet64` equivalent) — or pure `windows` Toolhelp + `GetProcessMemoryInfo`. Pick one, don't mix.
  - `image` / `tiny-skia` or GDI via `windows` — draw 32×32 icon: solid color + RAM% text (Segoe UI Bold ~17px, white). Must dispose old icons (tray-icon handles this if you replace icon object each tick).
  - `chrono` — log timestamps `yyyy-MM-dd HH:mm:ss`
  - `dirs` — Documents / Desktop paths (fallback to `SHGetKnownFolderPath` if needed)
  - `mslnk` (or raw `IShellLinkW`) — create `.lnk` shortcuts without PowerShell/COM boilerplate
  - `single-instance` / named mutex — prevent double tray instances; `--uninstall` kills other instances via process enumeration
- `#![windows_subsystem = "windows"]` for tray mode. For `--install` / `--uninstall` CLI mode call `AllocConsole` + `AttachConsole` so prompts are visible. Alternative: keep `console` subsystem and hide window in tray mode via `GetConsoleWindow` + `ShowWindow(SW_HIDE)` — acceptable if subsystem juggling causes issues. Document choice.

## Target layout

```text
Cargo.toml
build.rs (optional: embed manifest + icon via winres)
src/
  main.rs        // CLI dispatch (--install/--uninstall vs tray run) + winit loop
  settings.rs    // Threshold=85, Active=false, Auto=true, EcoOn=true, IdleMin=15, CooldownS=120, LastTrim, Warned, Tick, LastFg, Throttled, PgHist
  pressure.rs    // Get-Usage + Get-Pressure (RAM%, commit%, Pages Output/sec 3-sample avg)
  native.rs      // EmptyWorkingSet, Eco(on/off), ForegroundPid, OpenProcess wrappers (all fallible, silent on access-denied)
  eco.rs         // Invoke-Efficiency, Restore-Foreground, Clear-Efficiency, 150MB + skip-list + idle logic + dead-PID prune
  trim.rs        // Invoke-Trim + Invoke-TrimNotify (skip fg/self/PID<=4/EcoSkip)
  tray.rs        // New-TrayIcon rendering + tooltip "RAM x% - pressure y"
  menu.rs        // full context menu tree (see T6)
  log.rs         // Write-Log (512KB trim → keep 500 lines) + Send-Note (balloon unless muted)
  top.rs         // Get-TopApps (group by name, sum WorkingSet, top 5 / top 3)
  temp.rs        // %TEMP% recursive delete >7 days, click-only
  install.rs     // --install / --uninstall (copy self, shortcuts, zip-check)
Install MemGuard.bat    // thin: "%~dp0target\release\MemGuard.exe" --install  (or shipped exe next to bat)
Uninstall MemGuard.bat  // thin: ... --uninstall
README.txt              // update: exe instead of ps1, no ExecutionPolicy section
```

## Exact constants to preserve (do not "improve")

- Threshold default 85, menu 75/80/85/90. IdleMin default 15, menu 5/15/30/60. Cooldown 120s. Eco eligibility `WorkingSet64 >= 150MB`, `MainWindowHandle != 0`.
- Timer: first tick 1s, then 10s. `Tick%6==1` → `Check:` log line + auto-Eco pass (~1/min).
- Pressure: High = `commit>=95 || (ram>=90 && avgPagesOut>200)`; Medium = `ram>=Threshold || commit>=85 || avgPagesOut>200`; else Low. 3-sample history. Counters missing → RAM%-only fallback, never crash.
- Colors: Low `SeaGreen`, Medium `DarkOrange`, High `Firebrick`, starting `Gray ".."`.
- `$EcoSkip` exact list: `explorer,dwm,powershell,pwsh,WindowsTerminal,cmd,conhost,claude,Code,devenv,idea64,Teams,ms-teams,Zoom,Spotify,slack,webex,vlc,chrome,msedge,firefox,SearchHost,StartMenuExperienceHost,ShellExperienceHost,TextInputHost,LockApp` + always skip foreground PID, self PID, PID<=4. Case-insensitive compare. Applies to BOTH trim and Eco.
- Log path `Documents\MemGuard\memguard.log`, `Check: RAM x%, pressure y, Efficiency apps n, automatic=bool`, trim line `before% -> after%`, Eco on/off lines, start line `MemGuard started - acts only when you click 'Optimize now' (automatic mode is OFF)`.
- High warning once with top-3 apps, re-arm on Low.
- Shortcut target: exe path quoted, working dir `Documents\MemGuard`, icon `perfmon.exe,0` (or embedded icon — note change in README if changed).

---

## Tasks (implement in order)

### T0 — Scaffolding + CI check
1. `cargo init --bin`, edition 2021, add crates above.
2. `#![windows_subsystem]` handling + `--help`, `--install`, `--uninstall`, no-args=tray.
3. `cargo check` passes on Windows. Keep `cargo check` green after every task.
- Done when: `cargo check` clean; `MemGuard.exe --help` prints modes.

### T1 — Settings + logging + notifications (`settings.rs`, `log.rs`)
1. Port all `$script:` state with identical defaults (`Active=false` click-only!).
2. `write_log(msg)`: create dir, append `yyyy-MM-dd HH:mm:ss  msg`, if >512KB keep last 500 lines. Never panic on IO error.
3. `send_note(title, text)`: always `write_log`, balloon only if `Notify && tray ready`.
- Done when: unit test writes/rotates a temp log without panic.

### T2 — Memory reading + pressure gauge (`pressure.rs`)
1. `get_usage() -> u8`: `GlobalMemoryStatusEx` or `GetPerformanceInfo` → `100*(1-free/total)`.
2. Commit% via `GetPerformanceInfo` (`CommittedPages/CommitLimit`) or PDH `% Committed Bytes In Use`; Pages Output/sec via PDH `Memory\Pages Output/sec` with 3-sample rolling avg. All counter failures → fallback values, no crash (covers localized Windows).
3. `get_pressure(ram) -> Low/Medium/High` with exact thresholds above.
- Done when: on idle machine returns Low repeatedly; no false Medium from file reads (same property as PS version).

### T3 — Native process ops (`native.rs`)
1. `foreground_pid()`: `GetForegroundWindow` + `GetWindowThreadProcessId` (0 if none).
2. `empty_working_set(pid) -> bool`: `OpenProcess(PROCESS_SET_QUOTA|PROCESS_QUERY_INFORMATION)` → `EmptyWorkingSet`. Failures silent.
3. `set_eco(pid, on) -> bool`: `OpenProcess(PROCESS_SET_INFORMATION 0x0200)` → `SetProcessInformation(ProcessPowerThrottling=4, v1/mask)` + `SetPriorityClass(IDLE/NORMAL)`. Exact struct layout `PROCESS_POWER_THROTTLING_STATE{Version=1,ControlMask,StateMask}` size 12.
- Done when: integration test on dummy `notepad.exe`: set Eco → priority Idle, restore → Normal (see `migration_testcase.md` C4).

### T4 — Trim (`trim.rs`)
1. `invoke_trim() -> String`: skip fg/self/PID<=4/EcoSkip (case-insensitive), `EmptyWorkingSet` the rest, return `"before% -> after%"`, update `LastTrim`.
2. `invoke_trim_notify(why)`: trim + `send_note("MemGuard freed memory", "why. RAM use r")`.
- Done when: trim skips foreground + skips `chrome/msedge` etc.; returns correctly formatted string.

### T5 — Efficiency engine (`eco.rs`)
1. `restore_foreground()`: update `LastFg[fg]=now`; if `Throttled` contains fg → un-Eco + remove + log `Efficiency mode OFF (you returned to): name`. Called EVERY tick in EVERY mode.
2. `invoke_efficiency(force)`: port PS logic exactly — restore fg if throttled; iterate GUI processes (`MainWindowHandle!=0`); init `LastFg` for unseen (skip unless force); skip throttled/fg/skipped; if `(force || idle>=IdleMin) && ws>=150MB` → Eco on + record + collect `name (MB)`; prune dead PIDs from `Throttled` + `LastFg`; balloon `Efficiency mode ON` with list or `No eligible background apps...` if force and none; log restored.
3. `clear_efficiency()`: un-Eco all + clear + log.
- Done when: idle big GUI app gets throttled, switching to it restores immediately even with `Active=false`.

### T6 — Tray icon + menu (`tray.rs`, `menu.rs`)
1. `new_tray_icon(text, color)`: 32×32, solid fill, white bold text centered. Colors mapped from pressure.
2. Menu tree (exact labels for parity): disabled status `RAM: ...` + `Pressure: ...`; separator; `Optimize now (free memory + background apps)` (bold/default); `Restore all apps to normal`; `Show live console (what MemGuard is doing)`; `Show top memory apps`; `Show apps in Efficiency mode`; `Delete temp files older than 7 days`; `Open activity log`; `Show notifications` (checked); separator; `Run automatically (off = only when I click)` (unchecked); `  Auto-free when RAM is high` (checked); `  Efficiency mode for idle apps` (checked); `RAM threshold` → 75/80/85/90 (radio, 85 checked); `Idle time before Efficiency mode` → 5/15/30/60 min (radio, 15 checked); `Start with Windows` (checked iff Startup lnk exists); separator; `Exit`.
3. Handlers: Optimize → log click + trim-notify(Manual) + efficiency(force=true); Restore → clear + note; Live console → spawn `powershell -NoExit -Command Get-Content <log> -Tail 30 -Wait` (or `conhost` tail); Top apps → balloon top-5; Eco list → balloon list or `None right now`; Temp → `temp.rs` + note; Log → open notepad; toggles update settings (+ un-Eco all when EcoOn turned off); threshold/idle radios; Startup toggle creates/deletes Startup `.lnk`; Exit → stop timer + clear Eco + log + quit.
- Done when: every menu item fires without panic; status lines update each tick.

### T7 — Main loop (`main.rs`)
1. `winit` event loop + 1s→10s timer. Each tick: `Tick++`, usage, pressure, recolor icon, tooltip `RAM x% - pressure y`, status texts `RAM: x% used` / `Pressure: y   |   Efficiency apps: n`, `Check:` log when `Tick%6==1`, auto-trim if `Active&&Auto&&ram>=Threshold&&now-LastTrim>120s`, High-warn-once (top-3) + re-arm on Low, `restore_foreground()` ALWAYS, auto-Eco if `Active&&EcoOn&&Tick%6==1`.
2. Single-instance guard (mutex); second launch focuses/exits gracefully.
3. Exit path restores Eco.
- Done when: runs 30s+ with no crash, low CPU, log shows `Check:` lines.

### T8 — Top apps / temp / console / log-open (`top.rs`, `temp.rs`)
1. Top apps: group by process name, sum WS MB, sort desc, take n. Format `Name: MB MB`.
2. Temp: walk `%TEMP%` files, `LastWriteTime < now-7d` → delete, ignore errors.
3. Console: spawn tail window titled `MemGuard live log`.
- Done when: temp only touches `%TEMP%` >7d; top-5 balloon shows plausible entries.

### T9 — Full Rust installer (`install.rs` + bats)
1. Refuse to run from inside zip: if `current_exe` path matches `\.zip\\|\\Temp\\Temp\d+_` → print `Please EXTRACT the zip first...` + wait Enter + exit 1.
2. `--install`: copy `current_exe` → `Documents\MemGuard\MemGuard.exe`; create shortcuts (local Desktop `$USERPROFILE\Desktop` + shown Desktop known-folder, dedupe if same; Start Menu Programs; NOT Startup unless user toggled it later) with working dir + `perfmon.exe,0` icon; print each path + exists check; hint about `Show desktop icons` + `^` tray arrow; prompt `Start MemGuard now? (Y/n)` → spawn installed exe; reveal shortcut in Explorer.
3. `--uninstall`: kill other `MemGuard.exe` processes (match by exe path/name, skip self PID); delete the 4 shortcuts (both Desktops, Startup, Programs); delete `Documents\MemGuard` recursively; print confirmations; wait Enter.
4. Rewrite `Install MemGuard.bat` → `"%~dp0MemGuard.exe" --install` (+ optional `Unblock-File` no longer needed for exe policy, but keep handling Mark-of-Web note in README). Same for Uninstall.
5. `Start with Windows` menu toggle creates/deletes Startup `.lnk` pointing at installed exe.
- Done when: cases I1–I4 in `migration_testcase.md` pass from a Mark-of-Web zip.

### T10 — Docs + packaging
1. Update `README.txt`: exe flow, no `ExecutionPolicy`/`RemoteSigned` section (replace with SmartScreen/`Unblock` zip note), keep honesty disclaimer + troubleshooting (`^` arrow, tray settings).
2. Update `AGENTS.md` verify section to `cargo` commands.
3. `cargo build --release` → single exe (~2–8MB). Zip contains: `MemGuard.exe`, `Install/Uninstall MemGuard.bat`, `README.txt`. No `.ps1` shipped.
- Done when: clean VM test: extract zip → install → tray appears → uninstall leaves nothing.

## Out of scope
- No admin elevation, no services, no kernel driver, no registry writes beyond shortcuts, no network calls.
- Do not add auto-update, localization, or new features. Parity first.
