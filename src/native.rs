//! Raw process operations (ports the Add-Type Native P/Invoke block).
//!
//! - EmptyWorkingSet (psapi)
//! - EcoQoS on/off = SetProcessInformation(ProcessPowerThrottling=4) + SetPriorityClass(IDLE/NORMAL)
//! - ForegroundPid via GetForegroundWindow + GetWindowThreadProcessId
//!
//! All functions fail silently (return false/0) on protected processes.

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::core::BOOL;
use windows::Win32::System::Threading::{
    OpenProcess, SetPriorityClass, SetProcessInformation, IDLE_PRIORITY_CLASS,
    NORMAL_PRIORITY_CLASS, PROCESS_ACCESS_RIGHTS, PROCESS_INFORMATION_CLASS,
};

const PROCESS_SET_INFORMATION: u32 = 0x0200;

/// ABI-compatible 12-byte struct (Version + ControlMask + StateMask),
/// mirrors the C# PTS struct in MemGuard.ps1.
#[repr(C)]
struct PowerThrottling {
    version: u32,
    control: u32,
    state: u32,
}

fn open_pid(access: u32, pid: u32) -> Option<HANDLE> {
    unsafe {
        OpenProcess(PROCESS_ACCESS_RIGHTS(access), false, pid)
            .ok()
            .filter(|h| !h.is_invalid())
    }
}

fn close(h: HANDLE) {
    unsafe {
        let _ = CloseHandle(h);
    }
}

pub fn foreground_pid() -> u32 {
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{
            GetForegroundWindow, GetWindowThreadProcessId,
        };
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return 0;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid as *mut u32));
        pid
    }
}

pub fn empty_working_set(pid: u32) -> bool {
    use windows::Win32::System::ProcessStatus::EmptyWorkingSet;
    // PROCESS_SET_QUOTA (0x0100) | PROCESS_QUERY_INFORMATION (0x0400)
    if let Some(h) = open_pid(0x0100 | 0x0400, pid) {
        let ok = unsafe { EmptyWorkingSet(h).is_ok() };
        close(h);
        return ok;
    }
    false
}

/// Eco mode on/off. Returns true if SetProcessInformation succeeded
/// (priority set is best-effort, mirrors the PS version).
pub fn set_eco(pid: u32, on: bool) -> bool {
    if let Some(h) = open_pid(PROCESS_SET_INFORMATION, pid) {
        let s = PowerThrottling {
            version: 1,
            control: if on { 1 } else { 0 },
            state: if on { 1 } else { 0 },
        };
        let ok = unsafe {
            SetProcessInformation(
                h,
                PROCESS_INFORMATION_CLASS(4), // ProcessPowerThrottling
                &s as *const PowerThrottling as *const std::ffi::c_void,
                std::mem::size_of::<PowerThrottling>() as u32,
            )
            .is_ok()
        };
        unsafe {
            let _ = SetPriorityClass(
                h,
                if on {
                    IDLE_PRIORITY_CLASS
                } else {
                    NORMAL_PRIORITY_CLASS
                },
            );
        }
        close(h);
        return ok;
    }
    false
}

/// True if the process has a visible main window (GUI app).
pub fn has_main_window(pid: u32) -> bool {
    use windows::Win32::Foundation::LPARAM;
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, IsWindowVisible,
    };

    struct Ctx {
        pid: u32,
        found: bool,
    }

    unsafe extern "system" fn cb(hwnd: windows::Win32::Foundation::HWND, lp: LPARAM) -> BOOL {
        let ctx = &mut *(lp.0 as *mut Ctx);
        let mut wpid: u32 = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut wpid as *mut u32));
        if wpid == ctx.pid && IsWindowVisible(hwnd).as_bool() {
            ctx.found = true;
            return BOOL(0); // stop
        }
        BOOL(1) // continue
    }

    let mut ctx = Ctx { pid, found: false };
    unsafe {
        let _ = EnumWindows(
            Some(cb),
            LPARAM(&mut ctx as *mut Ctx as isize),
        );
    }
    ctx.found
}
