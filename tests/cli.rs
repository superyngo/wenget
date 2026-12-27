//! End-to-end tests for `init`, `bucket`, `list`, and `info` over the real `wenget` binary
//!
//! A one-route local HTTP server hosts the bucket manifest, so no network access is needed.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};

use assert_cmd::Command;
use tempfile::TempDir;

/// Serve `body` for every request; returns the manifest URL
fn serve(body: String) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/manifest.json", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(&stream);
            let mut line = String::new();
            while reader.read_line(&mut line).map(|n| n > 2).unwrap_or(false) {
                line.clear();
            }
            let mut out = &stream;
            let _ = write!(
                out,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    url
}

fn platform_key() -> String {
    let os = if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    };
    format!("{os}-{}", std::env::consts::ARCH)
}

fn manifest() -> String {
    serde_json::json!({
        "packages": [{
            "name": "fixturetool",
            "description": "a fixture package for cli tests",
            "repo": "https://github.com/fx/fixturetool",
            "version": "1.2.3",
            "platforms": {
                platform_key(): [{ "url": "https://example.invalid/a.tar.gz", "size": 1, "asset_name": "a.tar.gz" }]
            }
        }],
        "scripts": []
    })
    .to_string()
}

struct Sandbox {
    dir: TempDir,
}

impl Sandbox {
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        fs::create_dir_all(dir.path().join("home")).unwrap();
        Self { dir }
    }

    fn root(&self) -> PathBuf {
        self.dir.path().join("root")
    }

    fn home(&self) -> PathBuf {
        self.dir.path().join("home")
    }

    fn wenget(&self) -> Command {
        let mut cmd = Command::cargo_bin("wenget").unwrap();
        cmd.env("WENGET_ROOT", self.root())
            .env("HOME", self.home())
            .env("NO_COLOR", "1")
            // Unreachable API keeps `info`'s latest-version lookup offline
            .env("WENGET_GITHUB_API", "http://127.0.0.1:9")
            .env_remove("GITHUB_TOKEN")
            .write_stdin("");
        cmd
    }

    fn stdout(&self, args: &[&str]) -> String {
        let out = self.wenget().args(args).assert().success();
        String::from_utf8_lossy(&out.get_output().stdout).into_owned()
    }
}

#[test]
fn bucket_add_list_del_round_trip() {
    let sb = Sandbox::new();
    let url = serve(manifest());

    assert!(sb
        .stdout(&["bucket", "add", "fx", &url])
        .contains("Bucket 'fx' added"));
    assert!(sb
        .stdout(&["bucket", "add", "fx", &url])
        .contains("already"));
    // The same name for another URL is not what was asked for
    let other = sb
        .wenget()
        .args(["bucket", "add", "fx", "http://127.0.0.1:9/other.json"])
        .assert()
        .failure();
    let stderr = String::from_utf8_lossy(&other.get_output().stderr);
    assert!(stderr.contains(&url), "{stderr}");

    let list = sb.stdout(&["bucket", "list"]);
    assert!(list.contains("fx") && list.contains(&url), "{list}");
    assert!(list.contains("Total: 1 bucket(s)"), "{list}");

    // A missing name fails, after the others are done
    let del = sb
        .wenget()
        .args(["bucket", "del", "fx", "nope"])
        .assert()
        .failure();
    let del = String::from_utf8_lossy(&del.get_output().stdout);
    assert!(del.contains("1 bucket(s) deleted"), "{del}");
    assert!(del.contains("1 bucket(s) not found"), "{del}");
    assert!(del.contains("Total buckets: 0"), "{del}");
    sb.wenget()
        .args(["bucket", "del", "nope"])
        .assert()
        .failure();
}

#[test]
fn list_all_and_info_read_bucket_packages() {
    let sb = Sandbox::new();
    let url = serve(manifest());
    sb.wenget()
        .args(["bucket", "add", "fx", &url])
        .assert()
        .success();

    let all = sb.stdout(&["list", "--all"]);
    assert!(all.contains("fixturetool"), "{all}");

    let info = sb.stdout(&["info", "fixturetool"]);
    assert!(info.contains("a fixture package for cli tests"), "{info}");
    assert!(info.contains("https://github.com/fx/fixturetool"), "{info}");

    // A missing name fails the command even when another name is found
    let missing = sb
        .wenget()
        .args(["info", "fixturetool", "nosuchpkg"])
        .assert()
        .failure();
    let stdout = String::from_utf8_lossy(&missing.get_output().stdout);
    assert!(
        stdout.contains("https://github.com/fx/fixturetool"),
        "{stdout}"
    );
    let stderr = String::from_utf8_lossy(&missing.get_output().stderr);
    assert!(
        stderr.contains("nosuchpkg") && stderr.contains("Not found"),
        "{stderr}"
    );

    let installed = sb.stdout(&["list"]);
    assert!(!installed.contains("fixturetool"), "{installed}");
}

#[test]
fn init_is_idempotent_and_leaves_shell_rc_alone_under_wenget_root() {
    let sb = Sandbox::new();
    // A pre-existing `wenget` bucket makes init skip the network bucket fetch
    let url = serve(manifest());
    sb.wenget()
        .args(["bucket", "add", "wenget", &url])
        .assert()
        .success();

    for _ in 0..2 {
        sb.wenget().args(["init", "-y"]).assert().success();
    }
    for dir in ["apps", "bin", "cache"] {
        assert!(sb.root().join(dir).is_dir(), "{dir} created");
    }
    let bin = fs::read_dir(sb.root().join("bin")).unwrap();
    assert!(
        bin.flatten()
            .any(|e| e.path().file_stem().and_then(|s| s.to_str()) == Some("wenget")),
        "wenget launcher created"
    );
    assert_eq!(
        fs::read_dir(sb.home()).unwrap().count(),
        0,
        "HOME untouched"
    );

    let buckets = sb.stdout(&["bucket", "list"]);
    assert!(buckets.contains("Total: 1 bucket(s)"), "{buckets}");
}

/// `-c` names the launcher only: files and record stay under the script's own name
#[cfg(unix)]
#[test]
fn bucket_script_with_custom_command_deletes_cleanly() {
    let sb = Sandbox::new();
    let script_url = serve("#!/bin/sh\necho hi\n".to_string()).replace("manifest.json", "greet.sh");
    let body = serde_json::json!({
        "packages": [],
        "scripts": [{
            "name": "greet",
            "description": "a fixture script",
            "repo": "https://github.com/fx/greet",
            "platforms": { "bash": { "url": script_url } }
        }]
    })
    .to_string();
    let url = serve(body);
    let ls = |dir: &str| {
        let mut names: Vec<_> = fs::read_dir(sb.root().join(dir))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    };

    sb.stdout(&["bucket", "add", "fx", &url]);
    sb.stdout(&["add", "-y", "greet", "-c", "hey"]);
    assert_eq!(
        (ls("apps"), ls("bin")),
        (vec!["greet".into()], vec!["hey".into()])
    );

    // A second `-c` replaces the first command name
    sb.stdout(&["add", "-y", "greet", "-c", "yo"]);
    assert_eq!(
        (ls("apps"), ls("bin")),
        (vec!["greet".into()], vec!["yo".into()])
    );

    sb.stdout(&["del", "-y", "greet"]);
    assert!(ls("apps").is_empty() && ls("bin").is_empty());
}

/// CM-3
#[test]
fn a_broken_config_file_is_ignored_and_kept() {
    let sb = Sandbox::new();
    fs::create_dir_all(sb.root()).unwrap();
    let config = sb.root().join("config.toml");
    let broken = "download_connections = [8\n";
    fs::write(&config, broken).unwrap();

    let editor = if cfg!(windows) { "cmd /c rem" } else { "true" };
    for args in [&["config"][..], &["repair", "--force"], &["list"]] {
        let out = sb
            .wenget()
            .env_remove("VISUAL")
            .env("EDITOR", editor)
            .args(args)
            .assert()
            .success();
        let stderr = String::from_utf8_lossy(&out.get_output().stderr);
        assert!(
            stderr.contains("config.toml") && stderr.contains("Using default"),
            "{args:?}: {stderr}"
        );
        assert_eq!(fs::read_to_string(&config).unwrap(), broken, "{args:?}");
    }
}

/// LA-5
#[test]
fn a_broken_config_file_keeps_its_custom_bin_dir() {
    let sb = Sandbox::new();
    let custom = sb.root().join("custom-bin");
    let (ext, body) = if cfg!(windows) {
        ("bat", "@echo hi\r\n")
    } else {
        ("sh", "#!/bin/sh\necho hi\n")
    };
    let script = sb.root().join(format!("greet.{ext}"));
    fs::create_dir_all(sb.root()).unwrap();
    fs::write(&script, body).unwrap();
    let launchers = |dir: &Path| fs::read_dir(dir).map_or(0, |d| d.count());

    for rest in ["preferred_platform = [", "download_connections = 99"] {
        let bin = format!("custom_bin_path = '{}'\n", custom.display());
        fs::write(sb.root().join("config.toml"), &bin).unwrap();
        sb.stdout(&["add", "-y", script.to_str().unwrap()]);
        assert_eq!(launchers(&custom), 1);

        fs::write(sb.root().join("config.toml"), format!("{rest}\n{bin}")).unwrap();
        sb.stdout(&["repair", "--force"]);
        sb.stdout(&["del", "-y", "greet"]);
        assert_eq!(launchers(&custom), 0, "{rest}: left behind");
        assert_eq!(launchers(&sb.root().join("bin")), 0, "{rest}: elsewhere");
    }
}

/// TS-1: what `info` shows without a bucket entry
#[test]
fn info_shows_a_local_install_and_fails_for_an_unknown_name() {
    let sb = Sandbox::new();
    let (file, kind) = if cfg!(windows) {
        ("hello.cmd", "Batch")
    } else {
        ("hello.sh", "Bash")
    };
    let script = sb.home().join(file);
    fs::write(&script, "echo hi\n").unwrap();
    let script = script.to_str().unwrap();
    sb.stdout(&["add", "-y", script]);

    let info = sb.stdout(&["info", "hello"]);
    let label = format!("[{kind} Script]");
    for part in [label.as_str(), script, "→ hello", "Installed"] {
        assert!(info.contains(part), "no {part:?} in {info}");
    }

    // The names that exist are still shown
    let out = sb
        .wenget()
        .args(["info", "nope", "hello"])
        .assert()
        .failure();
    let stdout = String::from_utf8_lossy(&out.get_output().stdout);
    let stderr = String::from_utf8_lossy(&out.get_output().stderr);
    assert!(stdout.contains(&label), "{stdout}");
    assert!(stderr.contains("nope: Not found"), "{stderr}");
    assert!(stderr.contains("No information for: nope"), "{stderr}");
}

/// `irm | iex` runs `install.ps1` in the user's session, so nothing may stay behind (IN-11)
#[cfg(windows)]
#[test]
fn installer_leaves_the_powershell_session_unchanged() {
    // The release lookup fails first, so the installer never touches the real profile
    let check = "function Invoke-RestMethod { throw 'offline' }; \
                 try { Get-Content install.ps1 -Raw | iex } catch { \"$_\" }; \
                 \"$ErrorActionPreference $((Get-Command Write-Warning).CommandType)\"";
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", check])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("offline"), "the installer ran: {stdout}");
    assert!(stdout.contains("Continue Cmdlet"), "{stdout}");
}
