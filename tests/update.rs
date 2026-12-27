//! End-to-end `update` tests over the real `wenget` binary
//!
//! A local HTTP fixture stands in for both the bucket manifest host and the GitHub API
//! (`WENGET_GITHUB_API`), so no network access is needed.

use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use assert_cmd::Command;
use tempfile::TempDir;

type Routes = Arc<Mutex<HashMap<String, (u16, Vec<u8>)>>>;
type Hits = Arc<Mutex<HashMap<String, usize>>>;

/// Minimal HTTP/1.1 server answering from a mutable path -> (status, body) map
struct Fixture {
    base: String,
    routes: Routes,
    /// Requests seen per path
    hits: Hits,
}

impl Fixture {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let routes: Routes = Arc::default();
        let shared = routes.clone();
        let hits: Hits = Arc::default();
        let counter = hits.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut reader = BufReader::new(&stream);
                let mut request_line = String::new();
                if reader.read_line(&mut request_line).is_err() {
                    continue;
                }
                let mut line = String::new();
                while reader.read_line(&mut line).map(|n| n > 2).unwrap_or(false) {
                    line.clear();
                }
                let mut parts = request_line.split_whitespace();
                let method = parts.next().unwrap_or("");
                let path = parts.next().unwrap_or("").to_string();
                *counter.lock().unwrap().entry(path.clone()).or_default() += 1;
                let (status, body) = shared
                    .lock()
                    .unwrap()
                    .get(&path)
                    .cloned()
                    .unwrap_or((404, b"not found".to_vec()));
                let mut out = &stream;
                let _ = write!(
                    out,
                    "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                if method != "HEAD" {
                    let _ = out.write_all(&body);
                }
            }
        });
        Self { base, routes, hits }
    }

    fn set(&self, path: &str, status: u16, body: impl Into<Vec<u8>>) {
        self.routes
            .lock()
            .unwrap()
            .insert(path.to_string(), (status, body.into()));
    }

    fn hits(&self, path: &str) -> usize {
        self.hits.lock().unwrap().get(path).copied().unwrap_or(0)
    }

    /// Publish release `tag` of `{owner}/demo`, whose program prints `demo-{owner}-{tag}`.
    /// Returns its package entry for a bucket manifest.
    fn release(&self, owner: &str, tag: &str) -> serde_json::Value {
        let asset = format!("demo-{}.tar.gz", target_triple());
        let asset_path = format!("/{owner}/demo/releases/download/{tag}/{asset}");
        let archive = demo_archive(&format!("{owner}-{tag}"));
        let (url, size) = (format!("{}{asset_path}", self.base), archive.len());
        self.set(&asset_path, 200, archive);
        let repo = format!("https://github.com/{owner}/demo");
        self.set(
            &format!("/api/repos/{owner}/demo"),
            200,
            serde_json::json!({ "name": "demo", "description": "d", "html_url": repo }).to_string(),
        );
        self.set(
            &format!("/api/repos/{owner}/demo/releases/latest"),
            200,
            serde_json::json!({
                "tag_name": tag,
                "assets": [{ "name": asset, "browser_download_url": url, "size": size }]
            })
            .to_string(),
        );
        serde_json::json!({
            "name": "demo", "description": "d", "repo": repo,
            "version": tag.trim_start_matches('v'),
            "platforms": { platform_key(): [{ "url": url, "size": size, "asset_name": asset }] }
        })
    }

    /// Serve a bucket manifest holding `packages`; returns its URL
    fn bucket(&self, name: &str, packages: &[serde_json::Value]) -> String {
        let path = format!("/{name}.json");
        let manifest = serde_json::json!({ "packages": packages, "scripts": [] });
        self.set(&path, 200, manifest.to_string());
        format!("{}{path}", self.base)
    }

    /// Publish `demo` at `version` in both the bucket manifest and the release API
    fn publish(&self, version: &str) {
        self.publish_to(version, true);
    }

    /// Publish `demo` at `version` in the release API (and bucket when `bucket`)
    fn publish_to(&self, version: &str, bucket: bool) {
        let asset = format!("demo-{version}-{}.tar.gz", target_triple());
        let asset_path = format!("/fx/demo/releases/download/v{version}/{asset}");
        let archive = demo_archive(version);
        let url = format!("{}{}", self.base, asset_path);
        let size = archive.len();
        self.set(&asset_path, 200, archive);

        let manifest = serde_json::json!({
            "last_updated": "2026-09-23T00:00:00Z",
            "packages": [{
                "name": "demo",
                "description": "fixture package",
                "repo": "https://github.com/fx/demo",
                "version": version,
                "platforms": {
                    platform_key(): [{ "url": url, "size": size, "asset_name": asset }]
                }
            }],
            "scripts": []
        });
        if bucket {
            self.set("/bucket/manifest.json", 200, manifest.to_string());
        }

        let release = serde_json::json!({
            "tag_name": format!("v{version}"),
            "assets": [{ "name": asset, "browser_download_url": url, "size": size }]
        });
        self.set(
            "/api/repos/fx/demo/releases/latest",
            200,
            release.to_string(),
        );
    }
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

fn target_triple() -> String {
    let arch = std::env::consts::ARCH;
    if cfg!(windows) {
        format!("{arch}-pc-windows-msvc")
    } else if cfg!(target_os = "macos") {
        format!("{arch}-apple-darwin")
    } else {
        format!("{arch}-unknown-linux-gnu")
    }
}

/// tar.gz holding a `demo` executable: a script printing `version` on Unix,
/// a copy of the wenget binary on Windows (only the record version is checked there)
fn demo_archive(version: &str) -> Vec<u8> {
    let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    let mut tar = tar::Builder::new(gz);
    if cfg!(windows) {
        let exe = PathBuf::from(env!("CARGO_BIN_EXE_wenget"));
        tar.append_path_with_name(&exe, "demo.exe").unwrap();
    } else {
        let body = format!("#!/bin/sh\necho demo-{version}\n");
        let mut header = tar::Header::new_gnu();
        header.set_size(body.len() as u64);
        header.set_mode(0o755);
        header.set_cksum();
        tar.append_data(&mut header, "demo", body.as_bytes())
            .unwrap();
    }
    tar.into_inner().unwrap().finish().unwrap()
}

struct Sandbox {
    dir: TempDir,
    fx: Fixture,
}

impl Sandbox {
    fn new() -> Self {
        let sb = Self {
            dir: TempDir::new().unwrap(),
            fx: Fixture::start(),
        };
        fs::create_dir_all(sb.dir.path().join("home")).unwrap();
        sb
    }

    /// Run wenget; returns (exit ok, stdout + stderr)
    fn run(&self, args: &[&str]) -> (bool, String) {
        let out = self.wenget().args(args).output().unwrap();
        let text = [out.stdout, out.stderr].concat();
        (
            out.status.success(),
            String::from_utf8_lossy(&text).into_owned(),
        )
    }

    /// Run wenget, requiring success; returns stdout + stderr
    fn ok(&self, args: &[&str]) -> String {
        let (ok, text) = self.run(args);
        assert!(ok, "{args:?} failed: {text}");
        text
    }

    /// The installed package record
    fn record(&self) -> serde_json::Value {
        let record = self.root().join("apps/demo/.wenget/package.json");
        serde_json::from_str(&fs::read_to_string(record).unwrap()).unwrap()
    }

    /// Sandbox with the fixture bucket added and `demo` 1.0.0 installed
    fn with_demo_installed() -> Self {
        let sb = Self::new();
        sb.fx.publish("1.0.0");
        let bucket = format!("{}/bucket/manifest.json", sb.fx.base);
        sb.wenget()
            .args(["bucket", "add", "fx", &bucket])
            .assert()
            .success();
        sb.wenget().args(["add", "-y", "demo"]).assert().success();
        assert_eq!(sb.version(), "1.0.0");
        sb
    }

    fn root(&self) -> PathBuf {
        self.dir.path().join("root")
    }

    fn wenget(&self) -> Command {
        let mut cmd = Command::cargo_bin("wenget").unwrap();
        cmd.env("WENGET_ROOT", self.root())
            .env("HOME", self.dir.path().join("home"))
            .env("WENGET_GITHUB_API", format!("{}/api", self.fx.base))
            .env_remove("GITHUB_TOKEN")
            .write_stdin("");
        cmd
    }

    /// Installed version from the package record
    fn version(&self) -> String {
        self.record()["version"].as_str().unwrap().to_string()
    }

    /// Output of running the installed `demo` launcher (Unix only)
    #[cfg(unix)]
    fn run_demo(&self) -> String {
        let out = std::process::Command::new(self.root().join("bin/demo"))
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    fn update(&self) -> String {
        let out = self
            .wenget()
            .args(["update", "-y", "demo"])
            .assert()
            .success();
        String::from_utf8_lossy(&out.get_output().stdout).to_string()
    }
}

#[test]
fn update_upgrades_to_new_release() {
    let sb = Sandbox::with_demo_installed();
    #[cfg(unix)]
    assert_eq!(sb.run_demo(), "demo-1.0.0");

    // Only the GitHub release moves; the bucket manifest still says 1.0.0
    sb.fx.publish_to("1.1.0", false);
    let stdout = sb.update();

    assert_eq!(sb.version(), "1.1.0", "record upgraded: {stdout}");
    #[cfg(unix)]
    assert_eq!(sb.run_demo(), "demo-1.1.0");
}

/// PL-17: a bare binary named after a hyphenated repository
#[test]
fn hyphenated_name_is_kept_and_an_older_short_one_survives_update() {
    let sb = Sandbox::new();
    let exe = fs::read(env!("CARGO_BIN_EXE_wenget")).unwrap();
    let asset = format!(
        "my-demo-{}{}",
        target_triple(),
        std::env::consts::EXE_SUFFIX
    );
    let publish = |version: &str| {
        let path = format!("/fx/my-demo/releases/download/v{version}/{asset}");
        sb.fx.set(&path, 200, exe.clone());
        let (url, size) = (format!("{}{path}", sb.fx.base), exe.len());
        sb.fx.set(
            "/api/repos/fx/my-demo/releases/latest",
            200,
            serde_json::json!({
                "tag_name": format!("v{version}"),
                "assets": [{ "name": asset, "browser_download_url": url, "size": size }]
            })
            .to_string(),
        );
        serde_json::json!({
            "name": "my-demo", "description": "d", "repo": "https://github.com/fx/my-demo",
            "version": version,
            "platforms": { platform_key(): [{ "url": url, "size": size, "asset_name": asset }] }
        })
    };
    let launcher = |name: &str| {
        let ext = if cfg!(windows) { ".cmd" } else { "" };
        let path = sb.root().join("bin").join(format!("{name}{ext}"));
        path.symlink_metadata().is_ok()
    };

    let bucket = sb.fx.bucket("fx", &[publish("1.0.0")]);
    sb.ok(&["bucket", "add", "fx", &bucket]);
    sb.ok(&["add", "-y", "my-demo"]);
    assert!(launcher("my-demo") && !launcher("my"));

    // The name older versions gave it
    sb.ok(&["rename", "my-demo", "my"]);
    publish("1.1.0");
    let text = sb.ok(&["update", "-y", "my-demo"]);
    assert!(text.contains("1.1.0"), "{text}");
    assert!(launcher("my") && !launcher("my-demo"), "{text}");
}

/// PL-19: a bare binary with the version in its file name
#[test]
fn renamed_command_survives_update_of_a_versioned_file_name() {
    let sb = Sandbox::new();
    let exe = fs::read(env!("CARGO_BIN_EXE_wenget")).unwrap();
    let publish = |version: &str| {
        let asset = format!(
            "mihomo-{}-v{version}{}",
            target_triple(),
            std::env::consts::EXE_SUFFIX
        );
        let path = format!("/fx/mihomo/releases/download/v{version}/{asset}");
        sb.fx.set(&path, 200, exe.clone());
        let (url, size) = (format!("{}{path}", sb.fx.base), exe.len());
        sb.fx.set(
            "/api/repos/fx/mihomo/releases/latest",
            200,
            serde_json::json!({
                "tag_name": format!("v{version}"),
                "assets": [{ "name": asset, "browser_download_url": url, "size": size }]
            })
            .to_string(),
        );
        serde_json::json!({
            "name": "mihomo", "description": "d", "repo": "https://github.com/fx/mihomo",
            "version": version,
            "platforms": { platform_key(): [{ "url": url, "size": size, "asset_name": asset }] }
        })
    };
    let launcher = |name: &str| {
        let ext = if cfg!(windows) { ".cmd" } else { "" };
        let path = sb.root().join("bin").join(format!("{name}{ext}"));
        path.symlink_metadata().is_ok()
    };

    let bucket = sb.fx.bucket("fx", &[publish("1.0.0")]);
    sb.ok(&["bucket", "add", "fx", &bucket]);
    sb.ok(&["add", "-y", "mihomo"]);
    sb.ok(&["rename", "mihomo", "m"]);
    publish("1.1.0");
    let text = sb.ok(&["update", "-y", "mihomo"]);
    assert!(text.contains("1.1.0"), "{text}");
    assert!(launcher("m") && !launcher("mihomo"), "{text}");
}

#[test]
fn update_is_noop_when_current() {
    let sb = Sandbox::with_demo_installed();
    let stdout = sb.update();

    assert!(
        stdout.contains("up to date"),
        "reports up to date: {stdout}"
    );
    assert!(!stdout.contains("Installing"), "no reinstall: {stdout}");
    assert_eq!(sb.version(), "1.0.0");
}

#[test]
fn update_falls_back_to_bucket_when_api_fails() {
    let sb = Sandbox::with_demo_installed();
    sb.fx.publish("1.1.0");
    sb.fx.set(
        "/api/repos/fx/demo/releases/latest",
        500,
        "boom".to_string(),
    );

    let stdout = sb.update();

    assert_eq!(sb.version(), "1.1.0", "upgraded from bucket data: {stdout}");
    #[cfg(unix)]
    assert_eq!(sb.run_demo(), "demo-1.1.0");
}

const FX: &str = "https://github.com/fx/demo";

/// CM-4
#[test]
fn update_sees_new_release_behind_a_prefixed_tag() {
    let sb = Sandbox::new();
    let bucket = sb.fx.bucket("a", &[sb.fx.release("fx", "demo-1.0.0")]);
    sb.ok(&["bucket", "add", "a", &bucket]);
    sb.ok(&["add", "-y", "demo"]);

    sb.fx.release("fx", "demo-2.0.0");
    let text = sb.ok(&["update", "-y"]);
    assert_eq!(sb.version(), "demo-2.0.0", "{text}");
}

/// CM-1
#[test]
fn update_keeps_a_direct_url_install_on_its_own_repo() {
    let sb = Sandbox::new();
    sb.fx.release("fx", "v1.0.0");
    sb.ok(&["add", "-y", FX]);
    let bucket = sb.fx.bucket("other", &[sb.fx.release("other", "v0.5.0")]);
    sb.ok(&["bucket", "add", "other", &bucket]);

    for (version, args) in [
        ("2.0.0", &["update", "-y"][..]),
        ("3.0.0", &["update", "-y", "demo"][..]),
    ] {
        sb.fx.release("fx", &format!("v{version}"));
        let text = sb.ok(args);
        assert_eq!(sb.version(), version, "{text}");
        assert_eq!(sb.record()["source"]["url"], FX);
        #[cfg(unix)]
        assert_eq!(sb.run_demo(), format!("demo-fx-v{version}"));
    }

    // With its own repo unreachable, the bucket's package is still no substitute
    sb.fx.set("/api/repos/fx/demo/releases/latest", 404, "");
    let bucket = sb.fx.bucket("other", &[sb.fx.release("other", "v9.0.0")]);
    assert!(!bucket.is_empty());
    sb.run(&["update", "-y"]);
    assert_eq!(sb.version(), "3.0.0");
}

/// CM-1: files and scripts have no release to follow, so a namesake package never replaces them
#[test]
fn update_leaves_file_and_script_installs_of_the_same_name_alone() {
    let sb = Sandbox::new();
    let bucket = sb.fx.bucket("other", &[sb.fx.release("other", "v9.0.0")]);
    let archive = sb.dir.path().join("demo.tar.gz");
    fs::write(&archive, demo_archive("mine")).unwrap();
    sb.ok(&["add", "-y", archive.to_str().unwrap()]);
    sb.ok(&["bucket", "add", "other", &bucket]);

    for args in [&["update", "-y"][..], &["update", "-y", "demo"][..]] {
        let text = sb.ok(args);
        assert_eq!(sb.version(), "local", "{text}");
    }
    sb.ok(&["del", "-y", "demo"]);

    // A bucket script stays a script, also when a new version of it appears
    if cfg!(windows) {
        return; // the fixture script needs sh
    }
    let publish = |file: &str| {
        sb.fx.set(&format!("/{file}"), 200, "#!/bin/sh\necho hi\n");
        let script = serde_json::json!({ "packages": [], "scripts": [{
            "name": "demo", "description": "d", "repo": "https://github.com/s/demo",
            "platforms": { "bash": { "url": format!("{}/{file}", sb.fx.base) } }
        }]});
        sb.fx.set("/s.json", 200, script.to_string());
    };
    publish("demo.sh");
    sb.ok(&["bucket", "del", "other"]);
    sb.ok(&["bucket", "add", "s", &format!("{}/s.json", sb.fx.base)]);
    sb.ok(&["add", "-y", "demo"]);
    sb.ok(&["bucket", "add", "other", &bucket]);
    publish("demo2.sh");
    let text = sb.ok(&["update", "-y", "demo"]);
    let url = sb.record()["download_url"].to_string();
    assert!(url.contains("demo2.sh"), "{url}: {text}");
}

/// CM-9
#[test]
fn name_in_two_buckets_installs_once_from_the_first() {
    let sb = Sandbox::new();
    // `z` lists the same repo as `a` as well, so neither may hide the other
    let fx = sb.fx.release("fx", "v2.0.0");
    let a = sb.fx.bucket("a", std::slice::from_ref(&fx));
    let b = sb.fx.bucket("b", &[sb.fx.release("other", "v5.0.0")]);
    let z = sb.fx.bucket("z", &[fx]);
    for (name, url) in [("a", &a), ("b", &b), ("z", &z)] {
        sb.ok(&["bucket", "add", name, url]);
    }

    for input in ["demo", "de*"] {
        let text = sb.ok(&["add", "-y", input]);
        assert!(!text.contains("2 package(s)"), "{text}");
        assert_eq!(sb.version(), "2.0.0", "{text}");
        assert_eq!(sb.record()["source"]["name"], "a");
        sb.ok(&["del", "-y", "demo"]);
    }

    // Updates stay with the bucket it came from, even when another lists a newer one
    sb.ok(&["add", "-y", "demo"]);
    sb.fx.release("other", "v6.0.0");
    sb.fx.release("fx", "v2.1.0");
    sb.ok(&["update", "-y"]);
    assert_eq!(sb.version(), "2.1.0");
    assert_eq!(sb.record()["source"]["name"], "a");

    // ... and never move to another bucket when theirs is deleted
    sb.ok(&["bucket", "del", "a"]);
    sb.ok(&["update", "-y"]);
    sb.ok(&["update", "-y", "demo"]);
    assert_eq!(sb.version(), "2.1.0");
    assert_eq!(sb.record()["source"]["name"], "a");
}

/// CM-5
#[test]
fn named_update_never_downgrades_a_direct_url_install() {
    let sb = Sandbox::new();
    sb.fx.release("fx", "v1.0.0");
    sb.ok(&["add", "-y", FX]);
    sb.fx.release("fx", "v0.9.0");

    for args in [&["update", "-y"][..], &["update", "-y", "demo"][..]] {
        let text = sb.ok(args);
        assert_eq!(sb.version(), "1.0.0", "{text}");
    }
}

/// CM-6: only a bucket that failed to answer makes `update` fail
#[test]
fn update_fails_only_for_an_unreachable_bucket() {
    let sb = Sandbox::with_demo_installed();
    let demo = sb.fx.release("fx", "v1.0.0");

    // Dropped from its bucket
    sb.fx.set(
        "/bucket/manifest.json",
        200,
        r#"{"packages":[],"scripts":[]}"#,
    );
    for args in [&["update", "-y"][..], &["update", "-y", "demo"][..]] {
        let text = sb.ok(args);
        assert!(text.contains("demo is no longer in bucket 'fx'"), "{text}");
    }

    // The bucket itself is down and there is no good copy that lists it (DL-2)
    sb.fx.set("/bucket/manifest.json", 404, "");
    for args in [&["update", "-y"][..], &["update", "-y", "demo"][..]] {
        let (ok, text) = sb.run(args);
        assert!(!ok && text.contains("Could not check"), "{text}");
        assert!(!text.contains("up to date"), "{text}");
    }

    // Bucket down with a good copy: GitHub alone can still answer, but not when it is down too
    sb.fx.publish("1.0.0");
    sb.ok(&["bucket", "refresh"]);
    sb.fx.set("/bucket/manifest.json", 404, "");
    let latest = "/api/repos/fx/demo/releases/latest";
    for args in [&["update", "-y"][..], &["update", "-y", "demo"][..]] {
        let text = sb.ok(args);
        assert!(text.contains("up to date"), "{text}");
    }
    sb.fx.set(latest, 404, "");
    for args in [&["update", "-y"][..], &["update", "-y", "demo"][..]] {
        let (ok, text) = sb.run(args);
        assert!(!ok && text.contains("Could not check"), "{text}");
        assert!(!text.contains("up to date"), "{text}");
    }

    // The bucket is removed
    let other = sb.fx.bucket("other", &[demo]);
    sb.ok(&["bucket", "add", "other", &other]);
    sb.ok(&["bucket", "del", "fx"]);
    for args in [&["update", "-y"][..], &["update", "-y", "demo"][..]] {
        let text = sb.ok(args);
        assert!(text.contains("bucket 'fx' is not configured"), "{text}");
    }
}

/// CM-11, CM-12
#[test]
fn unreachable_bucket_is_reported_and_retried_alone() {
    let sb = Sandbox::new();
    let good = sb.fx.bucket("good", &[sb.fx.release("fx", "v1.0.0")]);
    let bad = sb.fx.bucket("bad", &[]);
    sb.ok(&["bucket", "add", "good", &good]);
    sb.ok(&["bucket", "add", "bad", &bad]);
    let text = sb.ok(&["bucket", "refresh"]);
    assert!(text.contains("refreshed successfully"), "{text}");

    sb.fx.set("/bad.json", 404, "");
    let (ok, text) = sb.run(&["bucket", "refresh"]);
    assert!(!ok && text.contains("could not be refreshed"), "{text}");
    assert!(!text.contains("refreshed successfully"), "{text}");
    assert!(!text.contains("✓ bucket:bad"), "{text}");
    assert!(text.contains("✓ bucket:good"), "{text}");

    // The next commands use the cache as is
    let before = (sb.fx.hits("/good.json"), sb.fx.hits("/bad.json"));
    sb.ok(&["search", "demo"]);
    sb.ok(&["list", "-a"]);
    let after = (sb.fx.hits("/good.json"), sb.fx.hits("/bad.json"));
    assert_eq!(after, before, "no refetch within the hour");

    // An hour later only the failed bucket is asked again
    let cache = sb.root().join("manifest-cache.json");
    let mut json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&cache).unwrap()).unwrap();
    json["sources"]["bucket:bad"]["failed_at"] = "2020-01-01T00:00:00Z".into();
    fs::write(&cache, json.to_string()).unwrap();
    sb.fx.bucket("bad", &[]);
    let text = sb.ok(&["search", "demo"]);
    assert!(text.contains("demo"), "{text}");
    assert_eq!(sb.fx.hits("/good.json"), before.0);
    assert_eq!(sb.fx.hits("/bad.json"), before.1 + 1);
    let text = sb.ok(&["list", "-a"]);
    assert!(!text.contains("bad"), "recovered: {text}");
}

/// LA-3
#[test]
fn changing_buckets_keeps_the_copy_of_an_unreachable_one() {
    let sb = Sandbox::new();
    let a = sb.fx.bucket("a", &[sb.fx.release("fx", "v1.0.0")]);
    let b = sb.fx.bucket("b", &[]);
    sb.ok(&["bucket", "add", "a", &a]);
    sb.ok(&["bucket", "refresh"]);
    sb.fx.set("/a.json", 503, "");

    let found = || sb.run(&["info", "demo"]).0;
    sb.ok(&["bucket", "add", "b", &b]);
    assert!(found(), "after bucket add");
    assert!(sb.fx.hits("/b.json") > 0, "the new bucket is fetched");
    sb.ok(&["bucket", "del", "b"]);
    assert!(found(), "after bucket del");

    // Another bucket under the same name does not get that copy
    sb.ok(&["bucket", "del", "a"]);
    let gone = format!("{}/gone.json", sb.fx.base);
    sb.ok(&["bucket", "add", "a", &gone]);
    assert!(!found());
}

/// LA-4
#[test]
fn bare_update_sees_an_outdated_variant_beside_a_current_one() {
    let sb = Sandbox::with_demo_installed();
    let apps = sb.root().join("apps");
    let record = |dir: &str| apps.join(dir).join(".wenget/package.json");
    let mut variant = sb.record();
    variant["variant"] = "old".into();
    variant["executables"] = serde_json::json!({});

    // The order in which records are read must not matter
    for (main, other) in [("1.1.0", "1.0.0"), ("1.0.0", "1.1.0")] {
        sb.fx.publish("1.1.0");
        let mut demo = sb.record();
        demo["version"] = main.into();
        fs::write(record("demo"), demo.to_string()).unwrap();
        variant["version"] = other.into();
        fs::create_dir_all(record("demo-old").parent().unwrap()).unwrap();
        fs::write(record("demo-old"), variant.to_string()).unwrap();
        for _ in 0..4 {
            let (_, text) = sb.run(&["update"]);
            assert!(text.contains("1.0.0"), "{main}/{other}: {text}");
            assert!(!text.contains("up to date"), "{main}/{other}: {text}");
        }
    }
}

/// PL-1: a side tool built for the preferred libc must not win over the program itself, and an
/// installed variant is still updated from the libc it exists for
#[cfg(unix)]
#[test]
fn main_build_and_variants_install_from_their_own_libc() {
    let sb = Sandbox::new();
    let release = |tag: &str| {
        let assets: Vec<_> = [
            "demo-lint-x86_64-unknown-linux-gnu.tar.gz",
            "demo-exec-x86_64-unknown-linux-musl.tar.gz",
            "demo-x86_64-unknown-linux-musl.tar.gz",
        ]
        .iter()
        .map(|asset| {
            let path = format!("/dl/{tag}/{asset}");
            let archive = demo_archive(&format!("{asset}-{tag}"));
            let size = archive.len();
            sb.fx.set(&path, 200, archive);
            let url = format!("{}{path}", sb.fx.base);
            serde_json::json!({ "name": asset, "browser_download_url": url, "size": size })
        })
        .collect();
        sb.fx.set(
            "/api/repos/fx/demo/releases/latest",
            200,
            serde_json::json!({ "tag_name": tag, "assets": assets }).to_string(),
        );
    };
    let record = |dir: &str| -> (String, String) {
        let path = sb
            .root()
            .join("apps")
            .join(dir)
            .join(".wenget/package.json");
        let json: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
        let get = |k: &str| json[k].as_str().unwrap().to_string();
        (get("version"), get("asset_name"))
    };
    let (main, lint) = (
        "demo-x86_64-unknown-linux-musl.tar.gz".to_string(),
        "demo-lint-x86_64-unknown-linux-gnu.tar.gz".to_string(),
    );
    release("v1.0.0");
    let mut entry = sb.fx.release("fx", "v1.0.0");
    entry["platforms"] = serde_json::json!({
        "linux-x86_64-gnu": [{ "url": "http://127.0.0.1:9/a", "size": 1, "asset_name": lint }],
        "linux-x86_64-musl": [{ "url": "http://127.0.0.1:9/b", "size": 1, "asset_name": main }],
    });
    release("v1.0.0");
    let bucket = sb.fx.bucket("fx", &[entry]);
    sb.ok(&["bucket", "add", "fx", &bucket]);
    fs::write(
        sb.root().join("config.toml"),
        "preferred_platform = \"linux-x86_64\"\n",
    )
    .unwrap();

    let text = sb.ok(&["add", "-y", "demo"]);
    assert_eq!(record("demo"), ("1.0.0".into(), main.clone()), "{text}");
    let text = sb.ok(&["add", "-y", "demo::lint"]);
    assert_eq!(
        record("demo-lint"),
        ("1.0.0".into(), lint.clone()),
        "{text}"
    );

    // An older wenget installed the side tool as `demo`: the update brings the program itself
    let path = sb.root().join("apps/demo/.wenget/package.json");
    let old = fs::read_to_string(&path).unwrap().replace(&main, &lint);
    fs::write(&path, old).unwrap();

    release("v2.0.0");
    let text = sb.ok(&["update", "-y"]);
    assert_eq!(record("demo"), ("2.0.0".into(), main), "{text}");
    assert_eq!(record("demo-lint"), ("2.0.0".into(), lint), "{text}");

    // A variant that is gone stays installed and does not fail the update
    let path = "/api/repos/fx/demo/releases/latest";
    release("v3.0.0");
    let body = sb.fx.routes.lock().unwrap()[path].1.clone();
    let mut json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    json["assets"].as_array_mut().unwrap().remove(0);
    sb.fx.set(path, 200, json.to_string());
    let text = sb.ok(&["update", "-y"]);
    assert!(text.contains("wenget del demo::lint"), "{text}");
    assert_eq!(record("demo").0, "3.0.0", "{text}");
    assert_eq!(record("demo-lint").0, "2.0.0", "{text}");
}

/// CM-10: a name that GitHub refused to answer for is not "not found"
#[test]
fn github_errors_are_shown_for_a_direct_url_install() {
    let sb = Sandbox::new();
    sb.fx.release("fx", "v1.0.0");
    sb.ok(&["add", "-y", FX]);
    sb.fx
        .set("/api/repos/fx/demo/releases/latest", 403, "limited");

    let text = sb.ok(&["info", "demo"]);
    assert!(
        text.contains("HTTP 403") && text.contains("1.0.0"),
        "{text}"
    );
    for args in [
        &["info", FX][..],
        &["update", "-y", "demo"],
        &["update", "-y"],
    ] {
        let (ok, text) = sb.run(args);
        assert!(!ok && text.contains("HTTP 403"), "{args:?}: {text}");
        assert!(!text.contains("Not found"), "{args:?}: {text}");
    }
}

/// PL-8: only a 404 means that a version does not exist
#[test]
fn a_version_is_not_found_only_on_404() {
    let sb = Sandbox::with_demo_installed();
    let (ok, text) = sb.run(&["add", "-y", "demo", "-v", "9.9.9"]);
    assert!(!ok && text.contains("Version '9.9.9' not found"), "{text}");
    assert_eq!(sb.version(), "1.0.0");

    // The first tag form is refused, the second is a 404
    sb.fx
        .set("/api/repos/fx/demo/releases/tags/v9.9.9", 403, "limited");
    let (ok, text) = sb.run(&["add", "-y", "demo", "-v", "9.9.9"]);
    assert!(!ok && text.contains("HTTP 403"), "{text}");
    assert!(!text.contains("Version '9.9.9' not found"), "{text}");
}

/// PL-13: `-v` without a value, or with one that does not exist, lists what can be installed
#[test]
fn versions_are_listed_for_a_missing_or_unknown_one() {
    const LIST: &str = "/api/repos/fx/demo/releases?per_page=30&page=1";
    let sb = Sandbox::with_demo_installed();
    let latest = "/api/repos/fx/demo/releases/latest";
    let one: serde_json::Value =
        serde_json::from_slice(&sb.fx.routes.lock().unwrap()[latest].1).unwrap();
    let release = |tag: &str, prerelease: bool| {
        let mut r = one.clone();
        r["tag_name"] = tag.into();
        r["prerelease"] = prerelease.into();
        r
    };
    let mut list = vec![release("v3.0.0-rc", true), release("v2.9.9", false)];
    list[1]["assets"] = serde_json::json!([]);
    list.extend((0..12).map(|n| release(&format!("demo-v2.{n}.0"), false)));
    sb.fx.set(LIST, 200, serde_json::json!(list).to_string());

    for name in ["demo", FX, "de*"] {
        let text = sb.ok(&["add", name, "-v"]);
        assert_eq!(text.matches("\n  demo-v2.").count(), 10, "{text}");
        assert!(!text.contains("-rc") && !text.contains("2.9.9"), "{text}");
        assert!(!text.contains("Installing"), "{text}");
    }

    // The other packages of the command are still installed
    let entry = sb.fx.release("b", "v1.0.0");
    let other = serde_json::from_value::<serde_json::Map<_, _>>(entry).unwrap();
    let mut other = serde_json::Value::Object(other);
    other["name"] = "other".into();
    let bucket = sb.fx.bucket("b", &[other]);
    sb.ok(&["bucket", "add", "b", &bucket]);
    let body = sb.fx.routes.lock().unwrap()["/api/repos/b/demo/releases/latest"].clone();
    let tag = "/api/repos/b/demo/releases/tags/v1.0.0";
    sb.fx.set(tag, body.0, body.1);
    let (ok, text) = sb.run(&["add", "-y", "demo", "other", "-v", "1.0.0"]);
    assert!(!ok && text.contains("Version '1.0.0' not found"), "{text}");
    assert!(text.contains("  demo-v2.0.0"), "{text}");
    assert!(!text.contains("fx/demo/releases/download"), "{text}");
    assert!(!text.contains("up to date"), "{text}");
    assert!(sb.root().join("apps/other").exists(), "{text}");

    // Only prereleases: GitHub has no latest release, and the listed one is installable by URL
    sb.ok(&["del", "-y", "demo"]);
    let rc = release("v3.0.0-rc", true);
    sb.fx.set(LIST, 200, serde_json::json!([rc]).to_string());
    sb.fx.set(latest, 404, "none");
    let info = serde_json::json!({ "name": "demo", "html_url": FX });
    sb.fx.set("/api/repos/fx/demo", 200, info.to_string());
    let (ok, text) = sb.run(&["add", "-y", FX, "-v", "9.9.9"]);
    assert!(!ok && text.contains("  v3.0.0-rc"), "{text}");
    let tag = "/api/repos/fx/demo/releases/tags/v3.0.0-rc";
    sb.fx.set(tag, 200, rc.to_string());
    sb.ok(&["add", "-y", FX, "-v", "v3.0.0-rc"]);
    assert_eq!(sb.version(), "3.0.0-rc");

    // A refusal is not an empty list
    sb.fx.set(LIST, 403, "limited");
    let (ok, text) = sb.run(&["add", "demo", "-v"]);
    assert!(!ok && text.contains("HTTP 403"), "{text}");

    let text = sb.ok(&["add", "-v", "demo"]);
    assert!(text.contains("wenget add demo -v"), "{text}");
}

/// PL-14: `-p` without a value lists the platforms of the release that would be installed
#[test]
fn platforms_are_listed_for_a_missing_one() {
    let sb = Sandbox::with_demo_installed();
    let latest = "/api/repos/fx/demo/releases/latest";
    let mut release: serde_json::Value =
        serde_json::from_slice(&sb.fx.routes.lock().unwrap()[latest].1).unwrap();
    let mut assets = Vec::new();
    for triple in ["x86_64-pc-windows-msvc", "aarch64-apple-darwin"] {
        let mut asset = release["assets"][0].clone();
        asset["name"] = format!("demo-{triple}.zip").into();
        assets.push(asset);
    }
    release["assets"] = serde_json::json!(assets);
    let tag = "/api/repos/fx/demo/releases/tags/v0.5.0";
    sb.fx.set(latest, 200, release.to_string());
    release["assets"] = serde_json::json!([assets[0]]);
    release["tag_name"] = "v0.5.0".into();
    sb.fx.set(tag, 200, release.to_string());

    let info = serde_json::json!({ "name": "demo", "html_url": FX });
    sb.fx.set("/api/repos/fx/demo", 200, info.to_string());

    let before = sb.version();
    for name in ["demo", FX, "de*"] {
        let text = sb.ok(&["add", name, "-p"]);
        let mac = text.find("\n  macos-aarch64").expect(&text);
        assert!(mac < text.find("\n  windows-x86_64").expect(&text));
        assert!(!text.contains("Installing"), "{text}");
    }
    let text = sb.ok(&["add", "demo", "-v", "v0.5.0", "-p"]);
    assert!(!text.contains("macos-aarch64"), "{text}");
    assert!(text.contains("add demo -v v0.5.0 -p windows-"), "{text}");
    assert_eq!(sb.version(), before);

    let (ok, text) = sb.run(&["add", "./nope.sh", "-p"]);
    assert!(!ok && text.contains("Only packages"), "{text}");
    let text = sb.ok(&["add", "-p", "demo"]);
    assert!(text.contains("wenget add demo -p"), "{text}");
}

/// PL-9: a tag prefix is hidden, but kept in the record because `add -v` needs the full tag
#[test]
fn tag_prefix_is_hidden_from_displayed_versions() {
    let sb = Sandbox::new();
    let entry = sb.fx.release("fx", "demo-1.0.0");
    let bucket = sb.fx.bucket("a", &[entry]);
    sb.ok(&["bucket", "add", "a", &bucket]);

    let text = sb.ok(&["add", "-y", "demo"]);
    assert!(text.contains("demo v1.0.0"), "{text}");
    let text = sb.ok(&["list"]);
    assert!(!text.contains("demo-1.0.0"), "{text}");
    let text = sb.ok(&["info", "demo"]);
    assert!(text.contains("1.0.0 (tag demo-1.0.0)"), "{text}");
    assert!(text.contains("- v1.0.0"), "{text}");

    sb.fx.release("fx", "demo-1.1.0");
    let text = sb.ok(&["update", "-y"]);
    assert!(text.contains("demo 1.0.0 -> 1.1.0"), "{text}");
    assert!(!text.contains("vdemo-"), "{text}");
    assert_eq!(sb.version(), "demo-1.1.0");
    let text = sb.ok(&["del", "-y", "demo"]);
    assert!(text.contains(" v1.1.0"), "{text}");
}

/// BK-2: `bucket create` tells why a repository gives no package, and goes on with the others
#[test]
fn bucket_create_tells_why_a_release_is_missing() {
    let sb = Sandbox::new();
    for owner in ["pre", "none", "draft", "limited", "nolist", "good"] {
        sb.fx.release(owner, "v1.0.0");
    }
    let latest = |owner: &str| format!("/api/repos/{owner}/demo/releases/latest");
    let list = |owner: &str| format!("/api/repos/{owner}/demo/releases?per_page=30&page=1");
    for owner in ["pre", "none", "draft", "nolist"] {
        sb.fx.set(&latest(owner), 404, "not found");
    }
    let release = |draft: bool| {
        serde_json::json!([{ "tag_name": "v1.0.0", "assets": [], "prerelease": true, "draft": draft }])
            .to_string()
    };
    sb.fx.set(&list("pre"), 200, release(false));
    sb.fx.set(&list("none"), 200, "[]");
    sb.fx.set(&list("draft"), 200, release(true));
    sb.fx.set(&latest("limited"), 403, "limited");
    sb.fx.set(&list("nolist"), 403, "limited");

    let source = sb.dir.path().join("repos.txt");
    let output = sb.dir.path().join("manifest.json");
    let urls = ["pre", "none", "draft", "limited", "nolist", "good"]
        .map(|owner| format!("https://github.com/{owner}/demo"));
    fs::write(&source, urls.join("\n")).unwrap();
    let text = sb.ok(&[
        "bucket",
        "create",
        "-r",
        source.to_str().unwrap(),
        "-o",
        output.to_str().unwrap(),
        "-u",
        "overwrite",
    ]);

    for (owner, message) in [
        ("pre", "only prereleases"),
        ("none", "no releases"),
        ("draft", "no releases"),
        ("limited", "failed to fetch release"),
        ("nolist", "failed to fetch release"),
        ("good", "1 platform(s)"),
    ] {
        let line = text
            .lines()
            .find(|l| l.contains(&format!(" {owner}/demo...")))
            .unwrap_or_else(|| panic!("no line for {owner}: {text}"));
        assert!(line.contains(message), "{line}");
    }
    assert_eq!(sb.fx.hits(&list("limited")), 0);
    assert_eq!(sb.fx.hits(&list("good")), 0);

    let manifest: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&output).unwrap()).unwrap();
    let packages = manifest["packages"].as_array().unwrap();
    assert_eq!(packages.len(), 1, "{manifest}");
    assert_eq!(packages[0]["repo"], "https://github.com/good/demo");
}

/// CM-14: a missing name exits with an error once the other names are done; a name that is
/// already as requested does not
#[test]
fn missing_names_fail_and_satisfied_ones_do_not() {
    let sb = Sandbox::with_demo_installed();
    sb.ok(&["update", "-y", "demo"]);
    sb.ok(&["add", "-y", "demo"]);

    for args in [
        &["update", "-y", "nope"][..],
        &["update", "-y", "demo::nope"],
        &["del", "-y", "nope"],
        &["del", "-y", "no*"],
        &["del", "-y", "demo", "--variant", "nope"],
    ] {
        let (ok, text) = sb.run(args);
        assert!(!ok, "{args:?}: {text}");
        assert_eq!(sb.version(), "1.0.0", "{args:?}");
    }

    sb.fx.publish("1.1.0");
    let (ok, text) = sb.run(&["update", "-y", "nope", "demo"]);
    assert!(!ok && text.contains("nope"), "{text}");
    assert_eq!(sb.version(), "1.1.0");

    let (ok, text) = sb.run(&["del", "-y", "nope", "demo"]);
    assert!(!ok && text.contains("nope"), "{text}");
    assert!(!sb.root().join("apps/demo").exists());
    let (ok, _) = sb.run(&["update", "-y", "nope"]);
    assert!(!ok, "nothing installed at all");
    sb.ok(&["update", "-y"]);
}

/// TS-1: every URL is tried, and a downloaded file is removed however its install ends
#[test]
fn url_install_reports_each_failure_and_leaves_no_download() {
    use sha2::Digest;

    let sb = Sandbox::new();
    let dir = "/fx/demo/releases/download/v1.0.0";
    let archive = demo_archive("1.0.0");
    let hash = |data: &[u8]| -> String {
        let digest = sha2::Sha256::digest(data);
        digest.iter().map(|b| format!("{b:02x}")).collect()
    };
    let sums = format!(
        "{}  demo.tar.gz\n{}  tampered.tar.gz\n{}  broken.tar.gz\n",
        hash(&archive),
        hash(b"other"),
        hash(b"no archive"),
    );
    sb.fx.set(&format!("{dir}/SHA256SUMS"), 200, sums);
    sb.fx
        .set(&format!("{dir}/tampered.tar.gz"), 200, archive.clone());
    sb.fx
        .set(&format!("{dir}/broken.tar.gz"), 200, "no archive");
    sb.fx.set(&format!("{dir}/demo.tar.gz"), 200, archive);

    let url = |file: &str| format!("{}{dir}/{file}", sb.fx.base);
    let urls = ["missing.tar.gz", "tampered.tar.gz", "broken.tar.gz"].map(url);
    let good = url("demo.tar.gz");
    let mut args = vec!["add", "-y"];
    args.extend(urls.iter().map(String::as_str));
    args.push(&good);
    let (ok, text) = sb.run(&args);

    assert!(!ok, "{text}");
    for part in [
        "Failed to download",
        "Checksum mismatch for tampered.tar.gz",
        "Failed to install broken.tar.gz",
        "Checksum verified",
        "1 URL(s) installed",
        "3 URL(s) failed",
        "3 install(s) failed",
    ] {
        assert!(text.contains(part), "no {part:?} in {text}");
    }
    assert_eq!(sb.record()["source"]["url"], good);
    let apps = fs::read_dir(sb.root().join("apps")).unwrap().flatten();
    let apps: Vec<_> = apps
        .map(|e| e.file_name().into_string().unwrap())
        .filter(|name| !name.starts_with('.'))
        .collect();
    assert_eq!(apps, ["demo"]);
    let left = fs::read_dir(sb.root().join("cache/downloads")).unwrap();
    assert_eq!(left.count(), 0, "downloads are removed");
}

/// TS-1: `update` replaces the running wenget, but only with a verified file
#[test]
fn self_update_replaces_the_binary_after_verifying_it() {
    use sha2::Digest;

    let sb = Sandbox::new();
    let own = PathBuf::from(env!("CARGO_BIN_EXE_wenget"));
    // A copy, so the build output stays as it is
    let bin = sb.dir.path().join("own");
    fs::create_dir_all(&bin).unwrap();
    let exe = bin.join(own.file_name().unwrap());
    fs::copy(&own, &exe).unwrap();
    let before = fs::read(&exe).unwrap();
    // Trailing bytes tell the new build apart and still let it run
    let new = [before.as_slice(), b"new build"].concat();

    let asset = format!("wenget-{}{}", platform_key(), std::env::consts::EXE_SUFFIX);
    let dir = "/superyngo/wenget/releases/download/v99.0.0";
    let url = format!("{}{dir}/{asset}", sb.fx.base);
    sb.fx.set(&format!("{dir}/{asset}"), 200, new.clone());
    let release = serde_json::json!({
        "tag_name": "v99.0.0",
        "assets": [{ "name": asset, "browser_download_url": url, "size": new.len() }]
    });
    sb.fx.set(
        "/api/repos/superyngo/wenget/releases/latest",
        200,
        release.to_string(),
    );
    let publish_hash_of = |data: &[u8]| {
        let digest = sha2::Sha256::digest(data);
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        let sums = format!("{hex}  {asset}\n");
        sb.fx.set(&format!("{dir}/SHA256SUMS"), 200, sums);
    };
    let update = || {
        let out = std::process::Command::new(&exe)
            .args(["update", "-y"])
            .env("WENGET_ROOT", sb.root())
            .env("HOME", sb.dir.path().join("home"))
            .env("WENGET_GITHUB_API", format!("{}/api", sb.fx.base))
            .env_remove("GITHUB_TOKEN")
            .stdin(std::process::Stdio::null())
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).into_owned();
        (out.status.success(), text)
    };

    publish_hash_of(b"something else");
    let (ok, text) = update();
    assert!(!ok && text.contains("Checksum mismatch"), "{text}");
    assert!(fs::read(&exe).unwrap() == before, "the old binary stays");
    assert!(!sb.root().join("cache/self-upgrade").exists(), "{text}");

    publish_hash_of(&new);
    let (ok, text) = update();
    assert!(ok && text.contains("upgraded to v99.0.0"), "{text}");
    assert!(fs::read(&exe).unwrap() == new, "the new binary is in place");
    assert!(!sb.root().join("cache/self-upgrade").exists(), "{text}");
    let out = std::process::Command::new(&exe).arg("--version").output();
    assert!(out.unwrap().status.success());
}
