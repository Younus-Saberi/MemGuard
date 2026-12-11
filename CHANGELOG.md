# Changelog

All notable changes to MemGuard (Rust port) are documented here.
Format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]
### Removed
- `Install/Uninstall MemGuard.bat` — distribution is exe-only; the exe
  self-installs (`--install` / `--uninstall`) and clears its own
  Mark-of-Web on install.

## [0.1.0] - 2026-12-11

First Rust release. Full port of the PowerShell tray app (`files/*.ps1`
retired) to a single `MemGuard.exe` — no admin, no service, no runtime
dependencies.

### Added
- System-tray app: live RAM % icon (green/orange/red = Low/Medium/High
  memory pressure), 10s refresh, tooltip `RAM xx% - pressure xxx`.
- Memory-pressure gauge: RAM% + `% Committed Bytes In Use` + 3-sample avg
  of `Memory\Pages Output/sec` via PDH (English counter name, works on
  localized Windows; graceful fallback to RAM% if counters are missing).
- `Optimize now`: trims background working sets (`EmptyWorkingSet`) and
  puts big idle GUI apps (150 MB+, not foreground) into Efficiency mode
  (EcoQoS + idle priority, same as Task Manager's leaf); auto-restore on
  focus return, on Exit, and via `Restore all apps to normal`.
- Full tray menu: live `RAM: x% used` / `Pressure: x | Efficiency apps: n`
  status lines, top-apps balloon (top 5), Efficiency-list balloon,
  `%TEMP%` cleanup (>7 days, click-only), live-console tail, activity log
  (`Documents\MemGuard\memguard.log`, self-trims at 512 KB), notifications
  toggle, `Run automatically` + auto-free / Efficiency / threshold
  (75/80/85/90) / idle-time (5/15/30/60) sub-options, `Start with Windows`.
- Full-Rust installer: `MemGuard.exe --install` / `--uninstall` (per-user
  shortcuts for both Desktops + Start Menu, Mark-of-Web handling, zip-guard);
  thin `Install/Uninstall MemGuard.bat` launchers.
- No-console UX: release exe is GUI-subsystem (no terminal popup);
  first-run tray hint balloon; single-instance guard; click (left or right)
  opens the menu; live icon from the first tick.
- `Show notifications`, auto High-pressure warning (top 3 apps, re-arms on Low).

### Changed
- Install/uninstall and `--help` work with or without a console: attached
  parent console when launched from one, message boxes otherwise.

### Removed
- PowerShell 5.1 implementation and its scripts (no `ExecutionPolicy` /
  signing-policy friction anymore); console window at runtime.
