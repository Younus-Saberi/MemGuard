# MemGuard → Rust Migration — Test Cases (testing agent)

Direct execution list. Mark each `[ ]` as `[x] pass` / `[ ] fail + note`. Stop on crash, log it, continue with the rest. Reference: `migration_task.md` (tasks T0–T10), source of truth `files/MemGuard.ps1`.

## A. Build (Windows, MSVC)

- [ ] A1 `cargo check` — expect: clean, 0 errors.
- [ ] A2 `cargo clippy -- -D warnings` — expect: clean (or only documented allows).
- [ ] A3 `cargo build --release` — expect: single `target\release\MemGuard.exe`, no extra DLLs, ~2–8 MB.
- [ ] A4 `MemGuard.exe --help` — expect: documents no-args tray run + `--install` + `--uninstall`.

## B. Tray run (30s smoke)

- [ ] B1 Run `MemGuard.exe` (no args) → tray icon appears within ~1s (gray `..` first, then green/orange/red number). CPU idle low, no crash over 30s.
- [ ] B2 `Documents\MemGuard\memguard.log` created, first line `MemGuard started - acts only when you click 'Optimize now'...`, then `Check:` line ~1/min with `RAM x%, pressure y, Efficiency apps n, automatic=False`.
- [ ] B3 Hover tooltip reads `RAM <n>% - pressure <Low|Medium|High>`. Color matches pressure (green/orange/red).
- [ ] B4 Right-click menu shows all items from T6 (status lines, Optimize bold, Restore, console, top apps, Eco list, temp delete, log, notifications✓, Run automatically☐, auto-free✓, Eco✓, threshold 85✓, idle 15✓, Start with Windows, Exit).

## C. Core behavior parity

- [ ] C1 Click `Optimize now` → balloon `MemGuard freed memory — Manual. RAM use <before>% -> <after>%`, log line matches, background GUI apps throttled (if any ≥150 MB).
- [ ] C2 `Show top memory apps` → balloon lists 5 `Name: MB MB` entries, plausible (browser/IDE on top).
- [ ] C3 `Delete temp files older than 7 days` → only `%TEMP%` files with `LastWriteTime < 7d` removed, nothing else touched.
- [ ] C4 Eco on test app: open `notepad.exe`, force `Optimize now`, confirm Notepad priority = Idle (Task Manager → Details → Priority); switch to Notepad → priority back to Normal + log `Efficiency mode OFF (you returned to)`. Verifies `Restore-Foreground` runs in click-only mode.
- [ ] C5 `Restore all apps to normal` → all priorities Normal, log `Efficiency mode OFF for all` (if any).
- [ ] C6 `Exit` → Eco restored, log `MemGuard stopped`, tray icon gone, process ended.

## D. Pressure gauge (no false alarms)

- [ ] D1 Idle machine 2 min → pressure stays `Low` (copy a large file to stress disk — must NOT flip to Medium; `Pages Input/sec` must not be used).
- [ ] D2 Threshold toggle: set `RAM threshold 75%` → status/medium logic follows new threshold; set back to 85%.

## E. Installer (`--install` / `--uninstall`, full-Rust)

- [ ] E1 From inside zip (`Temp\Temp*_` path): run `Install MemGuard.bat` → refuses with `Please EXTRACT the zip first`, exit 1.
- [ ] E2 Extracted: run `Install MemGuard.bat` → copies exe to `Documents\MemGuard\MemGuard.exe`, creates Desktop lnk (local + shown, deduped if same) + Start Menu lnk, prints each path + `(exists: True)`, prompts `Start MemGuard now? (Y/n)`.
- [ ] E3 Desktop/Start shortcuts launch with hidden window; `Start with Windows` toggle creates/deletes Startup lnk.
- [ ] E4 Run `Uninstall MemGuard.bat` → stops running instances, deletes all 4 lnks + `Documents\MemGuard`, prints confirmations. Nothing left behind.

## F. Manual-only checks (report, cannot automate headless)

- F1 Tray icon visible under `^` arrow; `Settings > Taskbar > Other system tray icons` if hidden.
- F2 SmartScreen/`Unblock` zip note in README is accurate (no `ExecutionPolicy`/`RemoteSigned` text remains).
- F3 What could NOT be verified (tray visuals, balloon rendering) — list explicitly.

## Sign-off

- [ ] All A–E pass or have logged failures. Paste failing command + first 20 log lines per failure.
- [ ] `README.txt` honesty disclaimer intact (trim = pagefile move, gauge + top-apps are most useful).
