use std::ffi::OsStr;
use std::process::Command;

/// Win32 process creation flag that prevents a console window from appearing.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Creates a background process with the platform's no-console defaults.
pub(crate) fn background_command<S: AsRef<OsStr>>(program: S) -> Command {
    let mut command = Command::new(program);
    hide_background_console(&mut command);
    command
}

/// Creates a background process while preserving additional Win32 creation flags.
/// `CREATE_NO_WINDOW` is always included on Windows.
#[cfg(windows)]
pub(crate) fn background_command_with_creation_flags<S: AsRef<OsStr>>(
    program: S,
    additional_flags: u32,
) -> Command {
    let mut command = Command::new(program);
    set_background_creation_flags(&mut command, additional_flags);
    command
}

/// Applies the no-console default to a pre-built background command.
pub(crate) fn hide_background_console(command: &mut Command) {
    #[cfg(windows)]
    set_background_creation_flags(command, 0);
    #[cfg(not(windows))]
    let _ = command;
}

/// Sets process flags without allowing additional flags to replace CREATE_NO_WINDOW.
#[cfg(windows)]
fn set_background_creation_flags(command: &mut Command, additional_flags: u32) {
    use std::os::windows::process::CommandExt;
    command.creation_flags(CREATE_NO_WINDOW | additional_flags);
}

#[cfg(all(test, windows))]
mod tests {
    use super::background_command;
    use std::path::PathBuf;

    const CONSOLE_PROBE_SCRIPT: &str = r#"Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; public static class TrackContentConsoleProbe { [DllImport("kernel32.dll")] public static extern IntPtr GetConsoleWindow(); }'; if ([TrackContentConsoleProbe]::GetConsoleWindow() -ne [IntPtr]::Zero) { exit 42 }; Write-Output 'NO_CONSOLE_PROBE_OK'"#;

    #[test]
    fn background_command_hides_console_for_a_console_child() {
        let executable = PathBuf::from(std::env::var_os("SystemRoot").expect("SystemRoot"))
            .join("System32")
            .join("WindowsPowerShell")
            .join("v1.0")
            .join("powershell.exe");
        assert!(executable.is_file(), "Windows PowerShell must be installed");
        let output = background_command(executable)
            .args([
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                CONSOLE_PROBE_SCRIPT,
            ])
            .output()
            .expect("spawn hidden console probe");

        assert!(
            output.status.success(),
            "probe failed: stdout={} stderr={}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            String::from_utf8_lossy(&output.stdout).contains("NO_CONSOLE_PROBE_OK"),
            "probe did not report its no-console result"
        );
    }
}
