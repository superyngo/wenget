//! End-to-end lifecycle tests over the real `wenget` binary
//!
//! Every test runs the compiled binary against a throwaway `WENGET_ROOT` and
//! `HOME`, installing from local files only, so no network access is needed
//! and the user's real `~/.wenget/` and shell rc files are never touched.

use std::fs;
use std::path::{Path, PathBuf};

use assert_cmd::Command;
use tempfile::TempDir;

/// A sandboxed wenget root plus a directory for source files
struct Sandbox {
    dir: TempDir,
}

impl Sandbox {
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        fs::create_dir_all(dir.path().join("home")).unwrap();
        fs::create_dir_all(dir.path().join("src")).unwrap();
        Self { dir }
    }

    fn root(&self) -> PathBuf {
        self.dir.path().join("root")
    }

    fn src(&self, name: &str) -> PathBuf {
        self.dir.path().join("src").join(name)
    }

    fn app_dir(&self, name: &str) -> PathBuf {
        self.root().join("apps").join(name)
    }

    fn record(&self, name: &str) -> PathBuf {
        self.app_dir(name).join(".wenget").join("package.json")
    }

    /// Launcher for `name` in the bin dir, whatever its platform extension
    fn launcher(&self, name: &str) -> Option<PathBuf> {
        let bin = self.root().join("bin");
        fs::read_dir(&bin)
            .ok()?
            .flatten()
            .map(|e| e.path())
            .find(|p| {
                p.file_stem().and_then(|s| s.to_str()) == Some(name) && p.symlink_metadata().is_ok()
            })
    }

    fn wenget(&self) -> Command {
        let mut cmd = Command::cargo_bin("wenget").unwrap();
        cmd.env("WENGET_ROOT", self.root())
            .env("HOME", self.dir.path().join("home"))
            .env_remove("GITHUB_TOKEN")
            .write_stdin("");
        cmd
    }

    /// Write a tiny script that prints `hello-from-script`
    fn script(&self) -> PathBuf {
        if cfg!(windows) {
            let p = self.src("hello.cmd");
            fs::write(&p, "@echo off\r\necho hello-from-script\r\n").unwrap();
            p
        } else {
            let p = self.src("hello.sh");
            fs::write(&p, "#!/bin/sh\necho hello-from-script\n").unwrap();
            p
        }
    }

    /// Pack a copy of the wenget binary, renamed to `mytool`, into a tar.gz
    fn tool_archive(&self) -> PathBuf {
        let exe = PathBuf::from(env!("CARGO_BIN_EXE_wenget"));
        let name = if cfg!(windows) {
            "mytool.exe"
        } else {
            "mytool"
        };
        let path = self.src("mytool.tar.gz");
        let file = fs::File::create(&path).unwrap();
        let gz = flate2::write::GzEncoder::new(file, flate2::Compression::fast());
        let mut tar = tar::Builder::new(gz);
        tar.append_path_with_name(&exe, name).unwrap();
        tar.into_inner().unwrap().finish().unwrap();
        path
    }
}

fn arg(path: &Path) -> &str {
    path.to_str().unwrap()
}

#[test]
fn script_install_list_delete() {
    let sb = Sandbox::new();
    let script = sb.script();

    sb.wenget()
        .args(["add", "-y", arg(&script)])
        .assert()
        .success();
    assert!(sb.record("hello").is_file(), "package record written");
    let launcher = sb.launcher("hello").expect("launcher created");

    #[cfg(unix)]
    {
        let out = std::process::Command::new(&launcher).output().unwrap();
        assert_eq!(
            String::from_utf8_lossy(&out.stdout).trim(),
            "hello-from-script"
        );
    }
    let _ = launcher;

    let list = sb.wenget().arg("list").assert().success();
    let stdout = String::from_utf8_lossy(&list.get_output().stdout).to_string();
    assert!(stdout.contains("hello"), "list shows package: {stdout}");

    sb.wenget().args(["info", "hello"]).assert().success();

    sb.wenget().args(["del", "-y", "hello"]).assert().success();
    assert!(!sb.app_dir("hello").exists(), "app dir removed");
    assert!(sb.launcher("hello").is_none(), "launcher removed");
}

#[test]
fn archive_install_runs_extracted_binary() {
    let sb = Sandbox::new();
    let archive = sb.tool_archive();

    sb.wenget()
        .args(["add", "-y", arg(&archive)])
        .assert()
        .success();
    assert!(sb.record("mytool").is_file(), "package record written");
    let launcher = sb.launcher("mytool").expect("launcher created");

    let out = std::process::Command::new(&launcher)
        .arg("--version")
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).starts_with("wenget "));

    sb.wenget().args(["del", "-y", "mytool"]).assert().success();
    let left: Vec<_> = fs::read_dir(sb.root().join("apps"))
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();
    assert!(left.is_empty(), "apps/ empty after delete: {left:?}");
    assert!(sb.launcher("mytool").is_none());
}

#[test]
fn rename_then_delete_cleans_new_name() {
    let sb = Sandbox::new();
    let script = sb.script();
    sb.wenget()
        .args(["add", "-y", arg(&script)])
        .assert()
        .success();

    sb.wenget()
        .args(["rename", "hello", "hi"])
        .assert()
        .success();
    assert!(sb.launcher("hi").is_some(), "renamed launcher exists");
    assert!(sb.launcher("hello").is_none(), "old launcher gone");

    sb.wenget().args(["del", "-y", "hello"]).assert().success();
    assert!(sb.launcher("hi").is_none(), "renamed launcher removed");
    assert!(!sb.app_dir("hello").exists());
}

#[test]
fn reinstall_keeps_a_renamed_command_as_the_only_launcher() {
    let sb = Sandbox::new();
    for (file, name) in [(sb.script(), "hello"), (sb.tool_archive(), "mytool")] {
        let add = |extra: &[&str]| {
            sb.wenget()
                .args(["add", "-y", arg(&file)])
                .args(extra)
                .assert()
                .success();
        };
        add(&[]);
        sb.wenget()
            .args(["rename", name, "renamed"])
            .assert()
            .success();
        add(&[]);
        assert!(sb.launcher(name).is_none(), "{name}: old name came back");
        assert!(sb.launcher("renamed").is_some(), "{name}: rename lost");

        // `-c` with the package's own name asks for that name again
        add(&["-c", name]);
        assert!(sb.launcher(name).is_some());
        assert!(sb.launcher("renamed").is_none(), "{name}: leftover");

        sb.wenget().args(["del", "-y", name]).assert().success();
        assert!(sb.launcher(name).is_none());
    }
}

#[test]
fn repair_recreates_missing_launcher() {
    let sb = Sandbox::new();
    let archive = sb.tool_archive();
    sb.wenget()
        .args(["add", "-y", arg(&archive)])
        .assert()
        .success();

    let launcher = sb.launcher("mytool").unwrap();
    fs::remove_file(&launcher).unwrap();

    sb.wenget().args(["repair", "-f"]).assert().success();
    assert!(sb.launcher("mytool").is_some(), "launcher recreated");
}

#[test]
fn failed_install_exits_nonzero_and_leaves_no_state() {
    let sb = Sandbox::new();
    let broken = sb.src("broken.tar.gz");
    fs::write(&broken, "not an archive").unwrap();

    sb.wenget()
        .args(["add", "-y", arg(&broken)])
        .assert()
        .failure();
    assert!(!sb.app_dir("broken").exists(), "no app dir left behind");
    assert!(sb.launcher("broken").is_none(), "no launcher left behind");
}

#[test]
fn reinstall_keeps_single_record() {
    let sb = Sandbox::new();
    let script = sb.script();

    sb.wenget()
        .args(["add", "-y", arg(&script)])
        .assert()
        .success();
    sb.wenget()
        .args(["add", "-y", arg(&script)])
        .assert()
        .success();

    let apps: Vec<_> = fs::read_dir(sb.root().join("apps"))
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();
    assert_eq!(apps, vec![std::ffi::OsString::from("hello")]);
    assert!(sb.record("hello").is_file());
    assert!(sb.launcher("hello").is_some());
}

#[test]
fn taken_command_gets_a_suffix_and_delete_keeps_the_other_launcher() {
    let sb = Sandbox::new();
    let archive = sb.tool_archive();
    let script = sb.script();
    let run = |args: &[&str]| sb.wenget().args(args).assert().success();
    // `mytool` owns the command `hello`, then a script package `hello` arrives
    run(&["add", "-y", arg(&archive)]);
    run(&["rename", "mytool", "hello"]);
    run(&["add", "-y", arg(&script)]);
    assert!(sb.launcher("hello-1").is_some(), "taken name is suffixed");

    run(&["del", "-y", "hello"]);
    assert!(sb.launcher("hello-1").is_none());
    let kept = sb.launcher("hello").expect("mytool's launcher is kept");
    let out = std::process::Command::new(kept)
        .arg("--version")
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).starts_with("wenget "));
}

#[test]
fn install_refuses_to_replace_a_user_file() {
    let sb = Sandbox::new();
    let script = sb.script();
    let bin = sb.root().join("bin");
    fs::create_dir_all(&bin).unwrap();
    let mine = bin.join(if cfg!(windows) { "hello.cmd" } else { "hello" });
    fs::write(&mine, "my program").unwrap();

    sb.wenget()
        .args(["add", "-y", arg(&script)])
        .assert()
        .failure();
    assert_eq!(fs::read_to_string(&mine).unwrap(), "my program");
    assert!(!sb.app_dir("hello").exists(), "nothing half-installed");

    sb.wenget()
        .args(["add", "-y", arg(&script), "-c", "greet"])
        .assert()
        .success();
    assert_eq!(fs::read_to_string(&mine).unwrap(), "my program");
}

/// PL-7: `repair` must not bring back a package the user deleted
#[test]
fn deleted_package_is_not_restored_from_leftovers() {
    let sb = Sandbox::new();
    let script = sb.script();
    sb.wenget()
        .args(["add", "-y", arg(&script)])
        .assert()
        .success();
    let leftover = sb.root().join("apps").join("hello.old-123");
    fs::create_dir_all(leftover.join(".wenget")).unwrap();
    fs::copy(sb.record("hello"), leftover.join(".wenget/package.json")).unwrap();

    sb.wenget().args(["del", "-y", "hello"]).assert().success();
    sb.wenget().args(["repair", "--force"]).assert().success();
    assert!(!sb.app_dir("hello").exists(), "hello came back");
    assert!(!leftover.exists());
}

/// IN-8: an interpreter that cannot run is not available, and the working one is launched
#[cfg(unix)]
#[test]
fn python_script_uses_the_interpreter_that_works() {
    use std::os::unix::fs::PermissionsExt;
    let sb = Sandbox::new();
    let stub = |name: &str, body: &str| {
        let path = sb.src(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    };
    let path = format!("{}:/usr/bin:/bin", sb.src("").display());
    let script = sb.src("tool.py");
    fs::write(&script, "print('hi')\n").unwrap();
    let add = || {
        sb.wenget()
            .env("PATH", &path)
            .args(["add", "-y", arg(&script)])
            .assert()
    };

    stub("python3", "exit 1");
    stub("python", "exit 1");
    add().failure();
    assert!(!sb.app_dir("tool").exists());

    stub("python", "echo working-python");
    add().success();
    let out = std::process::Command::new(sb.launcher("tool").unwrap())
        .env("PATH", &path)
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        "working-python"
    );

    // The launcher is recognized as its own on reinstall and removal
    add().success();
    sb.wenget().args(["del", "-y", "tool"]).assert().success();
    assert!(sb.launcher("tool").is_none());
}

/// The installers put wenget itself under `apps/wenget`, without a package record
#[test]
fn repair_keeps_the_launcher_of_wenget_itself() {
    let sb = Sandbox::new();
    let bin = sb.root().join("bin");
    let exe = sb.app_dir("wenget").join("wenget.exe");
    fs::create_dir_all(&bin).unwrap();
    fs::create_dir_all(sb.app_dir("wenget")).unwrap();
    fs::write(&exe, "x").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&exe, bin.join("wenget")).unwrap();
    #[cfg(windows)]
    fs::write(
        bin.join("wenget.cmd"),
        "@echo off\r\n\"%~dp0..\\apps\\wenget\\wenget.exe\" %*\r\n",
    )
    .unwrap();

    sb.wenget().args(["repair", "--force"]).assert().success();
    assert!(sb.launcher("wenget").is_some());
}

/// LK-1: a command that changes the root waits for the one that holds the lock
#[test]
fn changing_commands_wait_for_the_lock_and_reading_ones_do_not() {
    use std::io::{BufRead, BufReader, Read};

    let sb = Sandbox::new();
    let script = sb.script();
    fs::create_dir_all(sb.root()).unwrap();
    let lock = fs::File::create(sb.root().join(".lock")).unwrap();

    for args in [
        vec!["add", "-y", arg(&script)],
        vec!["rename", "hello", "hi"],
        vec!["repair"],
        vec!["del", "-y", "hello"],
        vec!["del", "self", "-y"],
    ] {
        lock.lock().unwrap();
        let mut waiting = std::process::Command::new(env!("CARGO_BIN_EXE_wenget"))
            .args(&args)
            .env("WENGET_ROOT", sb.root())
            .env("HOME", sb.dir.path().join("home"))
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let mut stderr = BufReader::new(waiting.stderr.take().unwrap());
        let mut line = String::new();
        stderr.read_line(&mut line).unwrap();
        assert!(line.contains("waiting"), "{args:?}: {line}");
        assert!(waiting.try_wait().unwrap().is_none(), "{args:?} waits");

        sb.wenget().arg("list").assert().success();
        sb.wenget().args(["bucket", "list"]).assert().success();

        lock.unlock().unwrap();
        let mut rest = String::new();
        stderr.read_to_string(&mut rest).unwrap();
        assert!(waiting.wait().unwrap().success(), "{args:?}: {rest}");
        if args[0] == "add" {
            assert!(sb.record("hello").is_file());
        }
    }
    assert!(!sb.app_dir("hello").exists());
}
