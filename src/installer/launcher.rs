//! Launcher ownership
//!
//! The bin directory is usually `~/.local/bin`, shared with programs wenget did not
//! install, so an entry is replaced only when wenget can prove it created it.

use anyhow::{Context, Result};
use colored::Colorize;
use std::path::{Path, PathBuf};

use crate::core::{InstalledSet, WenPaths};

/// Pick a free command name for the package `key` and check its launcher path is usable.
///
/// Call this before touching the previous install, so a refusal changes nothing.
pub fn claim_command_name(
    paths: &WenPaths,
    installed: &InstalledSet,
    key: &str,
    base_name: &str,
) -> Result<String> {
    let taken = installed.command_name_set(Some(key));
    let name = super::package::resolve_command_name(base_name, None, &taken, true);
    ensure_launcher_free(paths, &name)?;
    Ok(name)
}

/// Command name for a script or file installed again under the package `key`.
///
/// `-c` wins; otherwise the name the package has now stays, e.g. one set by `rename`.
pub fn claim_reinstall_name(
    paths: &WenPaths,
    installed: &InstalledSet,
    key: &str,
    custom_name: Option<&str>,
    default_name: &str,
) -> Result<String> {
    let current = installed
        .get_package(key)
        .filter(|p| p.executables.len() == 1)
        .and_then(|p| p.executables.values().next());
    let base_name = custom_name
        .or(current.map(String::as_str))
        .unwrap_or(default_name);
    claim_command_name(paths, installed, key, base_name)
}

/// Remove the launchers the recorded install of `key` had under other names than `keep`
pub fn remove_replaced_launchers(
    paths: &WenPaths,
    installed: &InstalledSet,
    key: &str,
    keep: &str,
) {
    let Some(old) = installed.get_package(key) else {
        return;
    };
    for old_cmd in old.executables.values().filter(|c| *c != keep) {
        // The new files are in place: a leftover launcher must not stop the record
        if let Err(e) = remove_launcher(paths, old_cmd, &[&paths.app_dir(key)]) {
            println!("  {} {:#}", "⚠".yellow(), e);
        }
    }
}

/// Fail when the launcher path for `command` holds something wenget did not create
pub fn ensure_launcher_free(paths: &WenPaths, command: &str) -> Result<()> {
    let path = paths.bin_shim_path(command);
    if std::fs::symlink_metadata(&path).is_err() || launches_into(&path, &paths.apps_dir()) {
        return Ok(());
    }
    anyhow::bail!(
        "{} already exists and was not created by wenget. Move it away, or choose another \
         command name with `-c NAME`",
        path.display()
    )
}

/// Clear the launcher path for `command` and return it.
///
/// The old entry is unlinked, never written through: it may be a symlink.
pub fn prepare_launcher_path(paths: &WenPaths, command: &str) -> Result<PathBuf> {
    ensure_launcher_free(paths, command)?;
    let path = paths.bin_shim_path(command);
    if std::fs::symlink_metadata(&path).is_ok() {
        std::fs::remove_file(&path)
            .with_context(|| format!("Failed to remove old launcher: {}", path.display()))?;
    }
    std::fs::create_dir_all(paths.bin_dir())?;
    Ok(path)
}

/// Remove the launcher for `command` if it launches something inside one of `dirs`.
///
/// Returns whether it was removed; a dangling launcher counts. Another package's
/// launcher or a user's file under that name is left alone.
pub fn remove_launcher(paths: &WenPaths, command: &str, dirs: &[&Path]) -> Result<bool> {
    let path = paths.bin_shim_path(command);
    if !dirs.iter().any(|dir| launches_into(&path, dir)) {
        return Ok(false);
    }
    std::fs::remove_file(&path)
        .with_context(|| format!("Failed to remove launcher: {}", path.display()))?;
    Ok(true)
}

/// Whether this bin entry is a launcher wenget wrote for something inside `dir`
pub fn launches_into(path: &Path, dir: &Path) -> bool {
    #[cfg(unix)]
    if wrapper_points_into(path, dir) {
        return true;
    }
    points_into_apps(path, dir)
}

/// Whether `path` is a script wrapper from `installer::script` for a script inside `dir`
#[cfg(unix)]
fn wrapper_points_into(path: &Path, dir: &Path) -> bool {
    use std::io::Read;

    if !std::fs::symlink_metadata(path).is_ok_and(|m| m.is_file()) {
        return false;
    }
    // The entry may be any program: read only as much as a wrapper needs
    let mut head = Vec::new();
    let Ok(file) = std::fs::File::open(path) else {
        return false;
    };
    if file.take(8192).read_to_end(&mut head).is_err() {
        return false;
    }
    let head = String::from_utf8_lossy(&head);
    let Some(target) = head
        .strip_prefix("#!/bin/sh\nexec python3 ")
        .or_else(|| head.strip_prefix("#!/bin/sh\nexec python "))
        .or_else(|| head.strip_prefix("#!/bin/sh\nexec pwsh -NoProfile -File "))
    else {
        return false;
    };
    // Single-quoted now, double-quoted by older versions
    let dir = format!("{}/", dir.display());
    let quoted = super::script::sh_single_quote(&dir);
    target.starts_with(&quoted[..quoted.len() - 1]) || target.starts_with(&format!("\"{dir}"))
}

/// Whether this bin entry is provably a wenget launcher into `apps_dir`
fn points_into_apps(path: &Path, apps_dir: &Path) -> bool {
    #[cfg(unix)]
    {
        let Ok(meta) = std::fs::symlink_metadata(path) else {
            return false;
        };
        if !meta.file_type().is_symlink() {
            return false;
        }
        let Ok(target) = std::fs::read_link(path) else {
            return false;
        };
        let absolute = if target.is_absolute() {
            target
        } else {
            match path.parent() {
                Some(parent) => parent.join(target),
                None => return false,
            }
        };
        // Compare lexically: the target may not exist, which is exactly the
        // dangling case worth reporting.
        normalize_lexically(&absolute).starts_with(normalize_lexically(apps_dir))
    }

    #[cfg(windows)]
    {
        // `installer::shim` and `installer::script` write a `.cmd` whose quoted target
        // is relative to its own directory via `%~dp0`, or absolute on another drive.
        let Ok(content) = std::fs::read_to_string(path) else {
            return false;
        };
        let Some(parent) = path.parent() else {
            return false;
        };
        for quoted in content.split('"').skip(1).step_by(2) {
            let quoted = quoted.replace("%%", "%");
            let target = match quoted.strip_prefix("%~dp0") {
                Some(relative) => parent.join(relative),
                // wenget writes an absolute path only when no relative one exists
                None => match pathdiff::diff_paths(&quoted, parent) {
                    Some(path) if path.is_absolute() => path,
                    _ => continue,
                },
            };
            if normalize_lexically(&target).starts_with(normalize_lexically(apps_dir)) {
                return true;
            }
        }
        false
    }
}

/// Resolve `.` and `..` without touching the filesystem
///
/// Launcher targets are relative and may dangle, so `canonicalize` is not an
/// option: a removed app directory is exactly the case worth reporting.
fn normalize_lexically(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::core::manifest::ScriptType;
    use crate::installer::create_script_launcher;
    use std::fs;
    use std::os::unix::fs::symlink;

    fn setup() -> (tempfile::TempDir, WenPaths) {
        let tmp = tempfile::TempDir::new().unwrap();
        // A quote in the path covers the shell escaping of wrapper targets
        let paths = WenPaths::with_root(tmp.path().join("it's"));
        fs::create_dir_all(paths.bin_dir()).unwrap();
        fs::create_dir_all(paths.app_dir("tool")).unwrap();
        (tmp, paths)
    }

    #[test]
    fn script_launcher_never_writes_through_a_foreign_link() {
        let (_tmp, paths) = setup();
        let outside = paths.root().join("outside.txt");
        fs::write(&outside, "precious").unwrap();
        symlink(&outside, paths.bin_shim_path("mine")).unwrap();

        let script = paths.app_dir("tool").join("tool.py");
        for script_type in [ScriptType::Python, ScriptType::Bash] {
            assert!(create_script_launcher(&paths, "mine", &script, &script_type).is_err());
        }

        assert_eq!(fs::read_to_string(&outside).unwrap(), "precious");
        assert_eq!(fs::read_link(paths.bin_shim_path("mine")).unwrap(), outside);
    }

    #[test]
    fn own_launchers_are_replaced_without_touching_their_target() {
        let (_tmp, paths) = setup();
        let binary = paths.app_dir("tool").join("tool");
        fs::write(&binary, "binary").unwrap();
        let script = paths.app_dir("tool").join("tool.py");

        // link -> wrapper -> link -> dangling link -> wrapper
        crate::installer::create_launcher(&paths, &binary, "tool").unwrap();
        create_script_launcher(&paths, "tool", &script, &ScriptType::Python).unwrap();
        assert_eq!(fs::read_to_string(&binary).unwrap(), "binary");
        create_script_launcher(&paths, "tool", &script, &ScriptType::Bash).unwrap();
        assert!(!paths.bin_shim_path("tool").exists());
        create_script_launcher(&paths, "tool", &script, &ScriptType::PowerShell).unwrap();
        assert!(launches_into(
            &paths.bin_shim_path("tool"),
            &paths.app_dir("tool")
        ));
    }

    #[test]
    fn user_programs_are_not_ours() {
        let (_tmp, paths) = setup();
        let entry = paths.bin_shim_path("tool");
        let apps = paths.apps_dir();
        for body in [
            "#!/bin/sh\nexec python3 '/home/me/tool.py' \"$@\"\n",
            "\u{7f}ELF",
            "",
        ] {
            fs::write(&entry, body).unwrap();
            assert!(!launches_into(&entry, &apps));
            assert!(ensure_launcher_free(&paths, "tool").is_err());
        }
        // Wrapper format of wenget before 4.x
        let old = format!(
            "#!/bin/sh\nexec python3 \"{}/tool/tool.py\" \"$@\"\n",
            apps.display()
        );
        fs::write(&entry, old).unwrap();
        assert!(launches_into(&entry, &apps));
        assert!(!launches_into(&entry, &paths.app_dir("other")));
    }

    #[test]
    fn remove_launcher_takes_only_the_packages_own_including_dangling() {
        let (_tmp, paths) = setup();
        let (own, other) = (paths.app_dir("tool"), paths.app_dir("other"));
        symlink(own.join("gone"), paths.bin_shim_path("tool")).unwrap();
        symlink(other.join("x"), paths.bin_shim_path("x")).unwrap();
        fs::write(paths.bin_shim_path("mine"), "user file").unwrap();

        assert!(remove_launcher(&paths, "tool", &[&own]).unwrap());
        for kept in ["x", "mine"] {
            assert!(!remove_launcher(&paths, kept, &[&own]).unwrap());
            assert!(fs::symlink_metadata(paths.bin_shim_path(kept)).is_ok());
        }
        assert!(fs::symlink_metadata(paths.bin_shim_path("tool")).is_err());
        assert!(!remove_launcher(&paths, "absent", &[&own]).unwrap());
    }

    #[test]
    fn wenget_itself_is_a_taken_name() {
        let (_tmp, paths) = setup();
        let installed = InstalledSet::new();
        let claim = |key| claim_command_name(&paths, &installed, key, "wenget").unwrap();
        assert_eq!(claim("tool"), "wenget-1");
        assert_eq!(claim("wenget"), "wenget");
    }
}

#[cfg(all(test, windows))]
mod windows_tests {
    use super::*;
    use crate::core::manifest::ScriptType;

    #[test]
    fn launchers_to_another_drive_are_absolute_and_ours() {
        let tmp = tempfile::TempDir::new().unwrap();
        let drive = if tmp.path().starts_with("Q:\\") {
            "R:"
        } else {
            "Q:"
        };
        let root = PathBuf::from(format!("{drive}\\100% mine"));
        let paths = WenPaths::with_root_and_bin(root, tmp.path().to_path_buf());
        let app = paths.app_dir("tool");
        let entry = paths.bin_shim_path("tool");
        let expected = format!("\"{drive}\\100%% mine\\apps\\tool\\tool");

        let check = || {
            let content = std::fs::read_to_string(&entry).unwrap();
            assert!(content.contains(&expected), "{content}");
            assert!(!content.contains("%~dp0"), "{content}");
            assert!(launches_into(&entry, &app));
            assert!(!launches_into(&entry, &paths.app_dir("other")));
        };
        crate::installer::create_launcher(&paths, &app.join("tool.exe"), "tool").unwrap();
        check();
        for script_type in [ScriptType::PowerShell, ScriptType::Batch] {
            let script = app.join(format!("tool.{}", script_type.extension()));
            crate::installer::create_script_launcher(&paths, "tool", &script, &script_type)
                .unwrap();
            check();
        }
    }

    #[test]
    fn a_users_absolute_launcher_on_the_same_drive_is_not_ours() {
        let tmp = tempfile::TempDir::new().unwrap();
        let paths = WenPaths::with_root(tmp.path().to_path_buf());
        std::fs::create_dir_all(paths.bin_dir()).unwrap();
        let entry = paths.bin_shim_path("tool");
        let target = paths.app_dir("tool").join("tool.exe");
        std::fs::write(&entry, format!("@\"{}\" %*\r\n", target.display())).unwrap();
        assert!(!launches_into(&entry, &paths.apps_dir()));
    }
}
