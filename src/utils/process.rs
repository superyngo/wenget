//! Detached helper-process launching
//!
//! Used on Windows to run a batch script after wenget exits (self-update
//! cleanup, self-uninstall).

use std::ffi::OsString;
use std::path::Path;

/// Build the `cmd` arguments that start `script` in the background
///
/// `start` treats its first quoted argument as the window title, and a script
/// path containing spaces is passed quoted, so an explicit empty title (`""`)
/// comes first. Arguments stay `OsString`, so non-UTF-8 paths need no `unwrap`.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn start_script_args(script: &Path, window_flag: &str) -> Vec<OsString> {
    vec![
        "/C".into(),
        "start".into(),
        "".into(),
        window_flag.into(),
        script.as_os_str().to_owned(),
    ]
}

/// Environment variable that hands the path to remove to the cleanup script
#[cfg_attr(not(windows), allow(dead_code))]
const TARGET_VAR: &str = "WENGET_CLEANUP_TARGET";

/// Batch script that waits, applies `remove` to the target, then deletes itself
///
/// The path comes from the environment because `cmd` reads a script in the
/// console's code page, which garbles non-ASCII paths written into it. `start`
/// runs a script with `cmd /K`, so it must `exit`, on the line that deletes the
/// script, since nothing after that line can be read.
#[cfg_attr(not(windows), allow(dead_code))]
fn cleanup_script(remove: &str) -> String {
    format!(
        "@echo off\r\ntimeout /t 2 /nobreak >nul\r\n{remove} \"%{TARGET_VAR}%\"\r\ndel /f /q \"%~f0\" & exit\r\n"
    )
}

/// Remove `target` with the `cmd` command `remove` once wenget has exited
///
/// Writes the cleanup script to `script` and starts it without waiting for it.
#[cfg(windows)]
pub fn remove_after_exit(
    script: &Path,
    remove: &str,
    target: &Path,
    window_flag: &str,
) -> std::io::Result<()> {
    std::fs::write(script, cleanup_script(remove))?;
    std::process::Command::new("cmd")
        .args(start_script_args(script, window_flag))
        .env(TARGET_VAR, target)
        .spawn()
        .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_start_script_args_has_empty_title() {
        let args = start_script_args(Path::new("C:\\Program Files\\w\\x.cmd"), "/B");
        assert_eq!(args[2], OsString::from(""));
        assert_eq!(args[3], OsString::from("/B"));
        assert_eq!(args[4], OsString::from("C:\\Program Files\\w\\x.cmd"));
    }

    /// `start` keeps the window of a script open unless it exits itself (UN-2)
    #[test]
    fn test_cleanup_script_is_ascii_and_exits() {
        let script = cleanup_script("rd /s /q");
        assert!(script.is_ascii());
        assert!(script.contains("rd /s /q \"%WENGET_CLEANUP_TARGET%\""));
        assert!(script.ends_with("del /f /q \"%~f0\" & exit\r\n"));
    }

    /// Paths with spaces and non-ASCII characters must work (UN-1)
    #[cfg(windows)]
    #[test]
    fn test_remove_after_exit_with_spaces_and_non_ascii_path() {
        let tmp = tempfile::TempDir::new().unwrap();
        let dir = tmp.path().join("Zoë 王");
        let target = dir.join("app dir");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(target.join("file.txt"), "x").unwrap();
        let script = dir.join("clean up.cmd");

        remove_after_exit(&script, "rd /s /q", &target, "/B").unwrap();

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while (target.exists() || script.exists()) && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        assert!(!target.exists(), "target was not removed");
        assert!(!script.exists(), "script did not delete itself");
    }
}
