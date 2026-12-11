# MemGuard – AGENTS.md

Lightweight Windows 10/11 RAM helper. Rust port (Cargo.toml / src/*.rs, MSVC target) — single .exe, no admin, no service, no dependencies.

## Structure

- `src/*.rs` (~12 modules) – the app: `main.rs` (winit event loop, menu, tick), `settings.rs`, `log.rs`, `pressure.rs` (gauge + PDH), `native.rs` (EmptyWorkingSet/Eco/foreground), `eco.rs`, `trim.rs`, `top.rs`, `temp.rs`, `tray.rs` (32x32 icon renderer), `menu` (in `main.rs` via muda), `install.rs` (`--install/--uninstall`), `ui.rs` (console-or-dialog prompts).
- `Cargo.toml` / `Cargo.lock` – MSVC target, tray-icon + winit + muda + windows + sysinfo. Lockfile IS committed (binary crate).
- Distribution is exe-only: share `target\release\MemGuard.exe` (+ `README.md`). The exe self-installs via `MemGuard.exe --install` / `--uninstall` (per-user, no admin) and clears its own Mark-of-Web on install.
- `README.md` – user-facing docs (install, tray colors, honesty disclaimer, troubleshooting; GitHub-rendered).
- `docs/Build-your-own-AI-prompt.txt` – authoritative spec for behavior, installer, testing. Consult before changing behavior.

## Architecture / Key Behavior

- Tray icon = RAM % text on colored square: `SeaGreen` Low / `DarkOrange` Medium / `Firebrick` High. Refresh: 1s first tick, then 10s. Dispose old `Icon` handles via `DestroyIcon` (leak otherwise). Tooltip: `RAM xx% - pressure xxx`.
- Pressure gauge (`src/pressure.rs`): do NOT use RAM% alone, never `Pages Input/sec` (false alarms on file reads).
  - High: `commit% >=95` OR (`RAM>=90` AND 3-sample avg `Memory\Pages Output/sec >200`)
  - Medium: `RAM>=Threshold(default 85)` OR `commit>=85` OR `avg Pages Output >200`, else Low.
  - Performance counters may be missing on localized Windows – fall back to RAM% only, never crash.
- Default mode is CLICK-ONLY (`$Active=$false`): change nothing until `Optimize now`. `Run automatically` toggle (off by default) enables auto-trim (threshold + 120s cooldown) + auto Efficiency mode (~once/min).
- `Optimize now` = (a) `EmptyWorkingSet` (psapi) on other processes + (b) force Efficiency mode on eligible background GUI apps.
- Efficiency mode = Task Manager leaf: `SetProcessInformation(ProcessPowerThrottling=4, {Version=1, ControlMask=1, StateMask=1})` + `SetPriorityClass(IDLE)`, opened with `PROCESS_SET_INFORMATION (0x0200)`. Restore = `ControlMask=0, StateMask=0` + `NORMAL`. Restore-on-foreground-switch (`eco::restore_foreground`) must run EVERY tick in EVERY mode, plus restore-all on Exit and via menu.
- Skip list `ECO_SKIP` (`settings.rs`, was `$EcoSkip`) applies to BOTH trim and Efficiency mode: foreground app, self (`$PID`), `PID<=4`, `explorer,dwm,shells(powershell,pwsh,cmd,conhost,WindowsTerminal),IDEs(Code,devenv,idea64,claude),Teams/ms-teams,Zoom,Spotify,slack,webex,vlc,browsers(chrome,msedge,firefox),SearchHost,StartMenuExperienceHost,ShellExperienceHost,TextInputHost,LockApp`. Keep easy to edit at top of file.
- Eligibility for Efficiency: `MainWindowHandle !=0`, `WorkingSet64 >=150MB`, not foreground/skipped; in auto mode idle `>=IdleMin` (menu 5/15/30/60, default 15). Prune dead PIDs from `$Throttled`/`$LastFg` each pass.
- Menu (right-click): status lines (RAM/pressure/Efficiency count, disabled), `Optimize now` (bold), `Restore all`, `Show live console` (tails log), `Show top memory apps` (top 5 grouped by name, balloon), `Show apps in Efficiency mode`, `Delete temp files older than 7 days` (%TEMP% only, click-only), `Open activity log`, `Show notifications` toggle, `Run automatically` toggle + sub-items (auto-free, Efficiency, threshold 75/80/85/90, idle time), `Start with Windows` (Startup-folder shortcut), `Exit`.
- Log: `Documents\MemGuard\memguard.log`, timestamped lines for start/stop, clicks, trim before->after %, Efficiency on/off, `Check:` line ~1/min. Self-trim >512KB (keep last 500 lines). Balloon on every action unless notifications are muted. High-pressure warning once with top-3 apps, re-arm on Low.
- All P/Invoke + counter calls wrapped in try/catch; protected processes fail silently.

## Conventions

- Rust 2021 edition, MSVC target (`x86_64-pc-windows-msvc`). Keep `cargo check` + `cargo clippy -- -D warnings` clean after every change.
- Release builds are GUI-subsystem (`windows_subsystem`, no console); debug keeps a console. CLI modes attach to the parent console or fall back to message boxes (`src/ui.rs`) — never `Read-Host`-style blocking without a console.
- Single-file-per-concern modules; `Settings` holds all runtime state (was `$script:` globals). Keep exact behavior constants (thresholds, skip list, colors, log format).
- Per-user install only. Never require admin. Installer refuses to run from inside a zip. `Cargo.lock` committed; `target/` + `*.mp4` untracked (see `.gitignore`).
- Tray menu is native (muda) — no bold/owner-draw support. Any pixel-parity menu work goes through the P3 plan in `PENDING.md`, not ad-hoc styling.
- `PENDING.md` is the pickup list (P1 user-run install test, P2 paging true-positive, P3 owner-draw). `migration_*.md` are process history — consult, don't rewrite.
- Keep README honesty disclaimer: trimming only moves pages to pagefile (improves free-RAM number more than speed); pressure gauge + top-apps are most useful.
- User-facing changes go in `CHANGELOG.md` under `[Unreleased]` (Keep a Changelog). Releases: rename the section to the version + date, then run `.\scripts\publish-release.ps1 -Version X.Y.Z` (needs `gh` authed; builds, zips exe + bats + README + CHANGELOG, creates the GitHub release with notes from the changelog).

## Verify / Test

No build step. Syntax check:
```powershell
cargo check                  # expect 0 errors
cargo clippy -- -D warnings  # expect 0 warnings
cargo build --release        # single target\release\MemGuard.exe (~1 MB)
.\target\debug\MemGuard.exe --help   # usage text (debug keeps a console; release is GUI-subsystem)
```
- Headless smoke: run the exe ~15s, confirm `Documents\MemGuard\memguard.log` gains `MemGuard started…` + `Check:` lines, then kill it. Release is GUI-subsystem (PE Subsystem=2, no console); debug keeps a console for `--help` testing.
- PowerShell quirk: GUI-subsystem exe + `> file` redirection doesn't synchronize — test CLI modes with direct pipes and no redirect (`"n","" | .\target\release\MemGuard.exe --install`), or use `Start-Process -Wait`.
- Non-admin proof (all verified unelevated): no manifest (asInvoker, never UAC), every install path is user-profile; live `--install` created shortcuts + `--uninstall` removed everything with zero `Access denied`.
- Manual (Windows only, cannot verify headless): run 30s, stays alive low CPU; pressure Low on idle (no false Medium); Efficiency on test proc sets Idle priority, restore returns Normal; click every menu item; zip-with-Mark-of-Web install → shortcuts exist; uninstall leaves nothing. State what could NOT be verified (tray icon invisible headless).
