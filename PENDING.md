# MemGuard — Pending tasks (pick up later)

Working model is good — do not churn it for these. Each item lists its
acceptance so a later session can execute without re-investigation.

## P1 — E1–E4 zip install/uninstall flow (needs a human + Windows)

From `migration_testcase.md` §E. Not headless-testable.
1. Mark the zip as downloaded (Zone.Identifier) so Mark-of-Web is realistic.
2. Extract, run `MemGuard.exe --install` → exe copies to
   `Documents\MemGuard\MemGuard.exe`, Desktop + Start Menu shortcuts exist,
   prompt offers Start-now, Explorer reveals the shortcut.
3. Fresh double-click of the installed shortcut → NO console window,
   tray icon appears, first-run balloon shows once.
4. `Start with Windows` toggle creates/deletes the Startup `.lnk`.
5. `MemGuard.exe --uninstall` → all 4 shortcuts + `Documents\MemGuard` gone.
Done when: all pass, or failures logged with command + first 20 log lines.

## P2 — PDH true-positive verification (paging storm → Medium/High)

`src/pressure.rs` reads `Memory\Pages Output/sec` via PDH (English counter
name, locale-proof). Idle-verified (`typeperf` + live runs show 0.0, Low).
True-positive (sustained paging → Medium/High + warning balloon) was never
staged — doing so needs a real memory-pressure load on a Windows box.
Done when: under induced paging, `Check:` lines show Medium/High and the
one-shot High warning fires; big file copies still do NOT flip it (D1).

## P3 — Owner-drawn tray menu [APPROVED — awaiting "go"]

Goal: pixel-parity with the reference build: **bold "Optimize now"** +
**square checkbox boxes**. `muda` cannot do either (no font/owner-draw API
on native menus — verified in its docs).

Plan (no behavior changes, look only):
1. `TrayIconBuilder::set_menu(None)`; listen on `tray_icon::TrayIconEvent`
   for left/right clicks (left-click parity already expected).
2. New `src/ownermenu.rs`: own popup `HMENU` via `CreatePopupMenu`,
   `TrackPopupMenuEx` at cursor on click; owner-drawn items
   (`WM_MEASUREITEM`/`WM_DRAWITEM`): bold font for the default item,
   `DrawFrameControl`-style square boxes for checks, live text updates on
   the same 10s tick via `SetMenuItemInfoW`/`set_text` equivalent.
3. Keep every action ID + `handle_menu` logic untouched; keep check/radio
   sync (`set_checked` equivalents) and the disabled status lines.
4. Same thread owns the menu HWND and pumps messages (winit `about_to_wait`
   already wakes on tray interaction — verify; else dedicated pump thread).
Done when: side-by-side with the C# screenshot is indistinguishable,
every menu item fires, `clippy -- -D warnings` clean, exe stays ~1 MB.

## P4 — Git push (user runs git; repo is prepped, NOT initialized)

`.gitignore` covers `target/` + `dist/` + `*.mp4`; `Cargo.lock` is committed
(binary crate). To publish:
```powershell
git init; git add .; git commit -m "MemGuard Rust port"
git remote add origin <url>; git push -u origin main
```
Tracked: code + `README.md` + `CHANGELOG.md` + `AGENTS.md` +
`scripts/` + `migration_*.md` + `PENDING.md` + `docs/`. Never tracked:
`target/`, `dist/`, `*.mp4`, `Documents\MemGuard`.

## P5 — First GitHub release (after git push)

Requires `gh` authed (`gh auth login`).
1. Move `CHANGELOG.md` `[Unreleased]` entries under a dated version header.
2. Dry run: `.\scripts\publish-release.ps1 -Version 0.1.0 -DryRun`.
3. Publish: `.\scripts\publish-release.ps1 -Version 0.1.0` (builds, zips,
   creates release `v0.1.0` with notes from the changelog).
Done when: release visible on GitHub with the `MemGuard-0.1.0-win64.zip` asset.

## P6 — Windows Search discoverability

Typing "MemGuard" in Start/search must offer the app. Mechanism: the
per-user Start Menu shortcut (`Programs\MemGuard.lnk`, created by
`--install`) is what Windows indexes — likely already working, needs
proof, not code.
Done when: on a fresh user profile after `--install`, Win key → type
"MemGuard" → app appears and launches. If missing: fix placement/metadata
(AppUserModelID, shortcut properties) until indexed. Do NOT attempt
taskbar pinning (no API for it).

## P7 — Install.exe / Uninstall.exe launchers + complete removal

Replaces the deleted `.bat` launchers with compiled helpers (no console
flash on double-click). Small GUI-subsystem bins (same crate, `[[bin]]`
targets or one exe with argv[0] dispatch) sitting next to `MemGuard.exe`:
`Install.exe` → clears Mark-of-Web (own + siblings) and runs
`MemGuard.exe --install`; `Uninstall.exe` → runs `--uninstall`.
"Free to remove entirely": uninstall must leave zero traces — all 4
shortcuts, install dir, log, `.welcomed` marker — verified by the P1 flow.
Ship all three exes + `README.md` in the release zip.
Done when: P1 passes using only the two launcher exes, and a post-uninstall
sweep finds no MemGuard files/shortcuts anywhere user-writable.
