//! Restarting the program with administrator rights.
//!
//! The original had no such command: it simply failed to open a log it was not allowed to
//! read. This is the button the person asked for. Windows asks UAC; on macOS the person
//! chose the `osascript` administrator prompt, on Linux and the BSDs `sudo` in a terminal.
//! See MECHANICS.md section 11.

use std::path::Path;

/// True when this process already runs with administrator / root rights.
///
/// Called once at start-up: on non-Windows it runs `id -u`, which is a child process.
pub fn is_elevated() -> bool {
    #[cfg(windows)]
    {
        token_is_elevated()
    }
    #[cfg(not(windows))]
    {
        std::process::Command::new("id")
            .arg("-u")
            .output()
            .map(|out| out.stdout == b"0\n")
            .unwrap_or(false)
    }
}

/// Starts a second copy of the program with administrator rights, passing `args` to it.
///
/// `Ok` only means the elevated copy was started; the caller closes this window after that.
pub fn relaunch(args: &[String]) -> Result<(), String> {
    let exe =
        std::env::current_exe().map_err(|e| format!("Could not find the program file: {e}"))?;
    #[cfg(windows)]
    {
        runas(&exe, args)
    }
    #[cfg(not(windows))]
    {
        elevation_helper(&exe, args)
    }
}

/// The program this platform asks to do the elevation, for `--mechanics-check` to report.
pub fn helper() -> &'static str {
    #[cfg(windows)]
    {
        "ShellExecuteExW with verb runas"
    }
    #[cfg(target_os = "macos")]
    {
        "osascript with administrator privileges"
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        "sudo in the first terminal emulator found"
    }
}

/// Quoted for `CreateProcess`, following the rules the C runtime uses when it splits a
/// command line back into arguments: backslashes before a quote are doubled, the quote
/// itself is escaped, a run of backslashes at the end of an argument is doubled.
#[cfg(windows)]
fn quote(arg: &str) -> String {
    let mut out = String::with_capacity(arg.len() + 2);
    out.push('"');
    let mut slashes = 0usize;
    for c in arg.chars() {
        match c {
            '\\' => slashes += 1,
            '"' => {
                out.push_str(&"\\".repeat(slashes * 2 + 1));
                slashes = 0;
                out.push('"');
            }
            other => {
                out.push_str(&"\\".repeat(slashes));
                slashes = 0;
                out.push(other);
            }
        }
    }
    out.push_str(&"\\".repeat(slashes * 2));
    out.push('"');
    out
}

/// The arguments of the new copy: one quoted word per argument.
#[cfg(windows)]
fn command_line(args: &[String]) -> String {
    args.iter().map(|a| quote(a)).collect::<Vec<_>>().join(" ")
}

#[cfg(windows)]
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// `GetTokenInformation(TokenElevation)` on our own token. A standard user who has not
/// consented to UAC has a filtered token here, so it reports false.
#[cfg(windows)]
fn token_is_elevated() -> bool {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{
        GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
    };
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    let mut token = HANDLE::default();
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }.is_err() {
        return false;
    }
    let mut elevation = TOKEN_ELEVATION::default();
    let mut returned = 0u32;
    let read = unsafe {
        GetTokenInformation(
            token,
            TokenElevation,
            Some(&mut elevation as *mut TOKEN_ELEVATION as *mut core::ffi::c_void),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut returned,
        )
    };
    let _ = unsafe { CloseHandle(token) };
    read.is_ok() && elevation.TokenIsElevated != 0
}

/// `ShellExecuteExW` with the `runas` verb: this is what shows the UAC consent dialog.
#[cfg(windows)]
fn runas(exe: &Path, args: &[String]) -> Result<(), String> {
    use windows::Win32::Foundation::ERROR_CANCELLED;
    use windows::Win32::UI::Shell::{SHELLEXECUTEINFOW, ShellExecuteExW};
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::PCWSTR;

    let exe_w = wide(&exe.to_string_lossy());
    let verb_w = wide("runas");
    let params_w = wide(&command_line(args));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        lpVerb: PCWSTR(verb_w.as_ptr()),
        lpFile: PCWSTR(exe_w.as_ptr()),
        lpParameters: PCWSTR(params_w.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    match unsafe { ShellExecuteExW(&mut info) } {
        Ok(()) => Ok(()),
        Err(err) if err.code() == ERROR_CANCELLED.to_hresult() => {
            // The person pressed No on the UAC dialog: not worth an error box.
            Err("Elevation was declined.".to_owned())
        }
        Err(err) => Err(format!("Could not restart as administrator: {err}")),
    }
}

/// Quoting for `/bin/sh`: wrap in single quotes, a literal quote becomes `'\''`.
#[cfg(not(windows))]
fn sh_quote(arg: &str) -> String {
    format!("'{}'", arg.replace('\'', "'\\''"))
}

/// The program and its arguments as one `/bin/sh` command line, each word quoted.
#[cfg(not(windows))]
fn shell_command(exe: &Path, args: &[String]) -> String {
    std::iter::once(exe.to_string_lossy().into_owned())
        .chain(args.iter().cloned())
        .map(|a| sh_quote(&a))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The person's choice for Linux and the BSDs (2026-12-18): `sudo` in a terminal, not
/// `pkexec`. The first terminal emulator found gets the command in the exec form it
/// expects: *argv* = words after the flag (wrapped in `sh -c` so the quoting is the
/// shell's), *string* = the whole command as one shell-parsed argument. Never run
/// outside Windows - the flag syntax of each terminal is from its manual page.
#[cfg(all(unix, not(target_os = "macos")))]
fn elevation_helper(exe: &Path, args: &[String]) -> Result<(), String> {
    let cmd = format!("{} {}", sh_quote("sudo"), shell_command(exe, args));
    // (program, exec flag, whether the flag takes words or one string)
    const TERMINALS: &[(&str, &[&str], bool)] = &[
        ("x-terminal-emulator", &["-e"], true),
        ("gnome-terminal", &["--wait", "--"], true),
        ("mate-terminal", &["--wait", "--"], true),
        ("konsole", &["-e"], true),
        ("xfce4-terminal", &["--command"], false),
        ("lxterminal", &["-e"], false),
        ("xterm", &["-e"], true),
        ("alacritty", &["-e"], true),
        ("foot", &["--"], true),
        ("kitty", &["--"], true),
    ];
    for (term, flag, words) in TERMINALS {
        let mut child = std::process::Command::new(term);
        child.args(*flag);
        if *words {
            child.args(["sh", "-c", &cmd]);
        } else {
            child.arg(&cmd);
        }
        if child.spawn().is_ok() {
            return Ok(());
        }
    }
    Err(
        "No terminal emulator was found to run sudo in. Start OSDFollow from a \
         terminal with sudo instead."
            .to_owned(),
    )
}

/// The person's choice for macOS (2026-12-18): the `osascript` prompt, which shows the
/// system's own administrator password dialog and runs the command as root through
/// `/bin/sh` - no `sudo` inside, which would need a terminal. `nohup … &` detaches the
/// app so the script returns while it keeps running, letting us tell a decline
/// (AppleScript error -128) from a launch. Never run on macOS.
#[cfg(target_os = "macos")]
fn elevation_helper(exe: &Path, args: &[String]) -> Result<(), String> {
    let cmd = shell_command(exe, args);
    let script = format!(
        "do shell script \"nohup {} >/dev/null 2>&1 &\" with administrator privileges",
        cmd.replace('\\', "\\\\").replace('"', "\\\"")
    );
    match std::process::Command::new("osascript")
        .arg("-e")
        .arg(script)
        .output()
    {
        Ok(out) if out.status.success() => Ok(()),
        Ok(out) if String::from_utf8_lossy(&out.stderr).contains("-128") => {
            // The person cancelled the password dialog: same handling as declining UAC.
            Err("Elevation was declined.".to_owned())
        }
        Ok(out) => Err(format!(
            "Could not restart as administrator: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )),
        Err(err) => Err(format!("Could not restart as administrator: {err}")),
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn quoting_keeps_paths_with_spaces_and_quotes() {
        assert_eq!(quote(r"C:\Logs\smsts.log"), r#""C:\Logs\smsts.log""#);
        assert_eq!(quote(r"C:\My Logs\smsts.log"), r#""C:\My Logs\smsts.log""#);
        // A trailing backslash would otherwise escape the closing quote.
        assert_eq!(quote(r"\\server\share\"), r#""\\server\share\\""#);
        assert_eq!(quote("say \"hi\""), r#""say \"hi\"""#);
        // Every argument is quoted; the C runtime strips the quotes again in the child.
        assert_eq!(
            command_line(&["--tab".to_owned(), r"C:\a b\c.log".to_owned()]),
            r#""--tab" "C:\a b\c.log""#
        );
    }
}

#[cfg(all(test, unix))]
mod unix_tests {
    use super::*;

    #[test]
    fn shell_quoting_holds_paths_with_spaces_and_quotes() {
        assert_eq!(
            sh_quote("/opt/osdfollow/OSDFollow"),
            "'/opt/osdfollow/OSDFollow'"
        );
        assert_eq!(sh_quote("/logs/my log.log"), "'/logs/my log.log'");
        // A literal quote leaves and re-enters the single-quoted run: '\''
        assert_eq!(sh_quote("it's"), r#"'it'\''s'"#);
        assert_eq!(
            shell_command(
                std::path::Path::new("/opt/my app/OSDFollow"),
                &["--tab".to_owned(), "/logs/my log.log".to_owned()]
            ),
            "'/opt/my app/OSDFollow' '--tab' '/logs/my log.log'"
        );
    }
}
