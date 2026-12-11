//! Console-or-GUI prompts for CLI modes.
//!
//! Release builds are `windows_subsystem`, so a double-clicked exe has no
//! console. CLI modes (--help/--install/--uninstall) attach to the parent
//! console when launched from one, and fall back to message boxes otherwise.

pub enum UiMode {
    Console,
    Gui,
}

pub fn ui_mode() -> UiMode {
    unsafe {
        use windows::Win32::System::Console::{
            AttachConsole, GetConsoleWindow, ATTACH_PARENT_PROCESS,
        };
        if !GetConsoleWindow().0.is_null() {
            return UiMode::Console;
        }
        if AttachConsole(ATTACH_PARENT_PROCESS).is_ok() {
            UiMode::Console
        } else {
            UiMode::Gui
        }
    }
}

fn msgbox(text: &str, caption: &str, style: windows::Win32::UI::WindowsAndMessaging::MESSAGEBOX_STYLE) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, IDYES};
    use windows::core::HSTRING;
    let t: HSTRING = text.into();
    let c: HSTRING = caption.into();
    unsafe { MessageBoxW(None, &t, &c, style) == IDYES }
}

/// Yes/No question. Returns true for Yes.
pub fn ask_yes_no(question: &str, title: &str) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONQUESTION, MB_YESNO};
    match ui_mode() {
        UiMode::Console => {
            println!("{} (Y/n)", question);
            let mut ans = String::new();
            let _ = std::io::stdin().read_line(&mut ans);
            ans.trim().to_lowercase() != "n"
        }
        UiMode::Gui => msgbox(question, title, MB_YESNO | MB_ICONQUESTION),
    }
}

/// Info message with an acknowledgement step.
pub fn tell(text: &str, title: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONINFORMATION, MB_OK};
    match ui_mode() {
        UiMode::Console => {
            println!("{}", text);
            println!("Press Enter to close...");
            let mut s = String::new();
            let _ = std::io::stdin().read_line(&mut s);
        }
        UiMode::Gui => {
            msgbox(text, title, MB_OK | MB_ICONINFORMATION);
        }
    }
}

/// Print help to the attached console, or a dialog when there is none.
pub fn show_help(usage_lines: &[&str], title: &str) {
    match ui_mode() {
        UiMode::Console => {
            for line in usage_lines {
                println!("{}", line);
            }
            // Give double-clicked-console users a beat to read it.
        }
        UiMode::Gui => {
            tell(&usage_lines.join("\n"), title);
        }
    }
}
