MemGuard - lightweight RAM helper for Windows 10/11
====================================================

A small system-tray app. Single .exe, no installer service, no admin rights,
no dependencies (no PowerShell needed at runtime).

INSTALL
  1. Download MemGuard.exe (GitHub release) or build it (`cargo build --release`).
  2. Double-click MemGuard.exe.
  3. Look for a colored number in the system tray (click the ^ arrow if hidden).
     No black window should appear - the app lives only in the tray.

  Optional: run `MemGuard.exe --install` once from a terminal to create
  Desktop + Start Menu shortcuts (per-user, no admin).

WHAT YOU SEE
  Tray icon number = RAM % used.
  Color = memory PRESSURE (like the Mac gauge):
    green = Low, orange = Medium, red = High.
  By default MemGuard changes NOTHING until you click. Right-click the icon:

    Optimize now ............ frees memory (trims background apps' working sets)
                              and puts big idle background apps in Efficiency mode
    Restore all apps ........ undoes Efficiency mode
    Show live console ....... opens a window streaming everything MemGuard does
    Show top memory apps .... pop-up of the 3-5 biggest memory users
    Open activity log ....... Documents\MemGuard\memguard.log
    Run automatically ....... tick to let it act by itself (Auto-free at a RAM
                              threshold; Efficiency mode for apps idle 5-60 min)
    Show notifications ...... pop-ups for each action
    Start with Windows ...... launches at sign-in

WHAT IT DOES AND DOES NOT DO
  - "Efficiency mode" is the same as the leaf in Task Manager (low priority +
    power throttling). Apps go back to normal when you switch to them, and when
    you exit MemGuard.
  - Both Optimize/memory trimming and Efficiency mode skip the app you are using,
    browsers, Teams, Zoom, Spotify, terminals, IDEs and Windows shell processes.
  - Trimming memory only moves pages to the page file; Windows pulls them back
    when needed. It improves the free-RAM number more than real speed. The
    pressure gauge and the "top apps" warning are the most useful parts.
  - It deletes nothing except files in %TEMP% older than 7 days, and only when
    you click "Delete temp files older than 7 days".
  - Running MemGuard twice does nothing - the second copy exits at once.

UNINSTALL
  If installed with --install: run `MemGuard.exe --uninstall` (removes shortcuts
  and Documents\MemGuard). If run portably: just delete MemGuard.exe.

TROUBLESHOOTING
  - "Windows protected your PC" (SmartScreen): this exe is not code-signed.
    Click "More info" > "Run anyway". To see this less often, right-click the
    zip > Properties > Unblock before extracting. Running `MemGuard.exe --install`
    from a terminal clears the download mark automatically.
  - Icon not visible: click the ^ arrow in the taskbar; or Settings >
    Personalization > Taskbar > Other system tray icons. To keep it always
    visible, drag it out of the ^ overflow (Windows cannot auto-pin tray icons).
  - Zip blocked by Windows: right-click the zip > Properties > Unblock, then extract.

ZIP CONTENTS
  MemGuard.exe            <- the app (double-click runs it portably)
  README.md
