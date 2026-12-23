# Full Codebase Audit — 2026-12-19
Status: Resolved (2026-12-23)

Six-dimension sweep of v4.2.1 (`69d7769`, clean tree). Targets the modules the
[2026-11-13 audit](2026-11-13-full-codebase-audit.md) left unreviewed — `core/platform.rs`
scoring, `core/store.rs`, `core/registry.rs`, `commands/{add,rename,bucket,init,info,list,
search,update,config}.rs`, `installer/script.rs`, `install.sh`, `install.ps1` — plus a lighter
re-check of everything that audit already covered. Findings already closed in
[`../plan/BACKLOG.md`](../plan/BACKLOG.md) are not repeated. Evidence is file + symbol.
**PROVEN** means reproduced on the real debug binary under `WENGET_ROOT=/tmp/wg-audit-*`
(scratch dirs and two local fixture servers used during review; all stopped, none deleted
per `conduct.no-destroy`); **REASONED** means read from the code only.

## Executive summary

- Overall health: **B-**. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and
  `cargo test` (253 passed, 4 network tests ignored, 3 extra binaries) are green across Linux,
  macOS and Windows CI. Line coverage is 74.2% (`cargo llvm-cov`); `commands/search.rs` (8%),
  `utils/prompt.rs` (10%), `commands/config.rs` (32%), `commands/update.rs` (36%) and
  `commands/bucket.rs` (42%) are the weakest spots. CI has been red since 2026-12-10 on the
  `cargo audit` job alone (clippy/fmt/tests all pass).
- Critical: 0. High: 6. Medium: 16. Low: 14.
- Top 3 priorities:
  1. **PL-1/PL-2** asset scoring picks the wrong binary for a meaningful slice of the live
     bucket (musl/gnu ordering, OS-detection gaps) — installs the wrong program under the
     right name, silently.
  2. **CM-1** `update` can swap an installed direct-URL package for an unrelated bucket
     package of the same name, including a downgrade, with no prompt.
  3. **IN-1** script launchers overwrite through an existing symlink, which can destroy a
     file outside wenget's management (another package's binary, or arbitrary user data).
- **D-2** `cargo audit` fails on 4 new advisories (`serde_json` ×3, `url`) plus 2 unmaintained
  and 4 yanked warnings; CI has had no green run in over a week because of this one job.

## Coverage limits

Delegated reviewers (opus) hit account rate limits mid-review on the first pass of core/
commands/installer; retried after revival (core, installer finished from already-gathered
evidence) and one fresh retry (commands). All three completed. Only three High/Medium claims
were checked personally against source (`PL-1`/`PL-2` scoring order, `IN-1` symlink overwrite,
`CM-1` resolve_from_cache). Not independently re-verified beyond that: every other finding,
including the Windows-only PowerShell claims (no Windows sandbox available
here; CI's Windows job is green, which only proves the compiled paths, not these scenarios).
`install.sh`/`install.ps1` and the GitHub Actions workflows got a first-ever audit pass.
`core/preferences.rs`, `core/cache.rs`, `core/fuzzy.rs`, `core/migrate.rs`,
`downloader/{mod,resume,segmented}.rs` were not targeted this round (covered or partly covered
in 2026-09/2026-11 audits, and coverage is 90%+ on most of them).

---

## Corrections (2026-12-23)

Found while planning the fixes. Totals are corrected in place; the finding texts below are left as
written, and this table takes precedence over them.

| Item | Written | Correct |
|---|---|---|
| Totals | 4 High, 17 Medium, 12 Low (33) | 6 High, 16 Medium, 14 Low (36) |
| D-2 | `cargo update -p serde_json -p url`; 3 yanked | `url` also needs `--precise 2.5.9`; 4 yanked crates |
| IN-1 | `fs::remove_file` follows a symlink | It unlinks the link; only the `fs::write` arm overwrites the target. The Bash arm fails on a dangling link |
| IN-5 | `install.ps1` only | `commands::init::create_wenget_shim` also embeds an absolute path |
| IN-9 | Dependabot covers only `cargo` | `github-actions` is already covered |
| CM-2 | Not reproducible in a sandbox | Reproducible in a container or with a throwaway `HOME` |
| CM-4 | Compare digit runs as a sequence | Would rank `1.0.0-rc.1` above `1.0.0`; prerelease suffixes must sort before the release |
| PL-1 | Rank by package-name prefix | `codex-npm-linux-x64` shares the prefix; prefer an asset with no variant |
| PL-9 | Strip the tag prefix | The stored version is used for tag lookups; change the display only |

---

## Security

### D-2 (High) New RustSec advisories since 2026-11-13; CI audit job has been red for over a week
- Evidence: `cargo audit` on `Cargo.lock` — `serde_json 1.0.154` (RUSTSEC-2026-0650 stack
  overflow in `Value` parsing, -0649 `RawValue` skips validation, -0659 non-UTF-8 error on
  `bool` map key; patched `>=1.0.157`/`>=1.0.156`), `url 2.5.8` (RUSTSEC-2026-0592, stack
  overflow in `Url::origin()` on nested `blob:` URLs; patched `>=2.5.9`); plus `chrono 0.4.45`
  and `number_prefix 0.4.0` unmaintained, and `pin-project-lite`/`serde`/`serde_core`/
  `serde_derive` yanked versions in the lock.
- `.github/workflows/ci.yml` already runs `cargo install cargo-audit --locked && cargo audit`
  (`audit` job) — the gate from D-1 exists — but it has been failing since 2026-12-10
  (`gh run list`), so nobody is re-pinning the lockfile when it goes red. clippy/fmt/tests
  pass on every one of those runs.
- Reachability: `serde_json`'s advisories are reachable wherever wenget parses JSON from the
  network — manifest cache, GitHub API responses — all untrusted input (REASONED, not proven
  with a crafted payload). `url`'s advisory needs a `blob:` URL, which wenget's HTTP client
  does not construct or follow (REASONED, not reachable as written).
- Fix: `cargo update -p serde_json -p url` (semver-compatible bumps); treat a red `audit` job
  as a release blocker, not noise — add a BACKLOG entry or a scheduled reminder so a failing
  advisory gate gets acted on instead of staying red for a week. Effort: S.

### IN-1 (High) Script launchers on Unix write through an existing symlink, overwriting its target — PROVEN
- Evidence: `installer::script::create_script_shim_unix` (`src/installer/script.rs:449-488`).
  The `Bash` arm checks `shim_path.exists()` (misses a dangling symlink) before
  `remove_file`+`symlink`; the PowerShell/Python/Batch arm calls `fs::write(&shim_path, …)`
  directly with no existence or symlink check at all, then `set_permissions(0o755)`. Both
  `fs::write` and `fs::remove_file` follow a symlink to its target. Callers
  (`commands/add.rs` `resolve_script_candidate`, `install_single_script`,
  `install_script_from_bucket`) never check whether the command name already points
  somewhere outside wenget's own launchers.
- Scenario: `bin/rgx` is a symlink into another installed package's app directory (or a
  user-made `ln -s ~/some/real/binary $ROOT/bin/mine`). `wenget add -y ./rgx.py` (or
  `./mine.py`) overwrites whatever `rgx`/`mine` pointed at with the Python wrapper and marks
  it executable. Verified both for another package's binary and for an arbitrary file outside
  `$ROOT`.
  - PROVEN: `env WENGET_ROOT=/tmp/wg-audit-sec/root target/debug/wenget add -y ./rgx.py`
    after installing a `pkgx` tarball providing `rgx`, and again with
    `ln -s /tmp/wg-audit-sec/outside.txt $ROOT/bin/mine; add -y ./mine.py`.
- Fix: before writing, check `symlink_metadata(&shim_path)`; if it exists, `remove_file` it
  first regardless of script type (the Bash arm already does half of this — extend it to
  dangling links and to the wrapper-script arm). Route script command names through the same
  taken-name check other installs use (`resolve_command_name` / `InstalledSet` names).
  Effort: S.

### IN-2 (Medium) Local/script installs can replace a launcher another installed package still owns — PROVEN
- Evidence: `installer::local::install_local_file` (`src/installer/local.rs:96-114`) never
  checks the new command name against `taken_names`; `installer::symlink::create_symlink`
  (`src/installer/symlink.rs:20-24`) unconditionally removes whatever is at the link path;
  `installer::package::plan_launchers` only checks names wenget already has a record for, not
  names that exist as files/symlinks in the bin dir but belong to another record.
- Scenario: with package `multi` installed, `wenget add -y ./other.tar.gz` where `other.tar.gz`
  also contains an executable named `multi` repoints `bin/multi` at `apps/other/multi`.
  `list` then shows two packages each claiming `[Command: multi]`; deleting either one breaks
  the other's launcher.
- Fix: run local-file and archive command-name resolution through the same taken-name set as
  bucket/URL installs (`resolve_command_name`), and refuse (or confirm) when the bin-dir entry
  resolves into another package's app directory that isn't being replaced. Effort: S-M.

### IN-3 (Medium) `update`/`del`/script-uninstall miss dangling launchers because they `.exists()` instead of checking symlink presence — PROVEN
- Evidence: `installer::package::remove_obsolete_commands` (`src/installer/package.rs:555`)
  tests `old_bin.exists()`, which follows the symlink and returns `false` once the target is
  gone — exactly the state after `staged.commit()` deletes the old app directory. The same
  pattern is in `installer/script.rs:449` and `commands/delete.rs:222-240`. `rename.rs`
  already uses the correct `symlink_metadata` check, showing the fix is already in the
  codebase elsewhere.
- Scenario: a package drops an executable between versions (v1 ships `multi` + `multihelper`,
  v2 ships only `multi`). After `wenget update -y multi`, `bin/multihelper` is left dangling,
  with no "Removed obsolete command" message; `wenget repair` later reports it as an orphan
  launcher.
  - PROVEN: local HTTP bucket serving v1 then v2 of a fixture package, `update -y multi`.
- Fix: use `fs::symlink_metadata(&p).is_ok()` in all three call sites, matching `rename.rs`.
  Effort: S.

### IN-4 (Medium) `install.ps1` ignores wenget's exit code on install and uninstall
- Evidence: `install.ps1` `Install-wenget` (lines 186-191) and `Uninstall-wenget` (lines
  212-215) wrap the native call in `try { & $BIN_PATH … } catch {}`; a non-zero exit from a
  native command does not throw in Windows PowerShell 5.1 (or PowerShell 7 without
  `$PSNativeCommandUseErrorActionPreference`), and `$LASTEXITCODE` is never read.
- Scenario: `del self --yes` fails (e.g. a locked file) — the script still prints "wenget
  uninstalled successfully!" and skips the manual-cleanup fallback branch. A failed `init`
  (PATH not set) still prints "Installation completed!". `install.sh`'s equivalent checks
  exit codes correctly. REASONED — no Windows sandbox available this session.
- Fix: check `$LASTEXITCODE -ne 0` after each call and fall back accordingly. Effort: S.

### IN-5 (Medium) `wenget.cmd` written by `install.ps1` breaks for non-ASCII profile paths
- Evidence: `install.ps1` `New-Shim` (lines 89-91) writes the absolute `$BIN_PATH` with
  `Set-Content -Encoding ASCII`; .NET's ASCII encoder replaces every non-ASCII character with
  `?`. `commands/init.rs` only (re)creates `wenget.cmd` when it's missing (lines ~109, 160),
  so a corrupted shim is never repaired automatically.
- Scenario: a user profile containing non-ASCII characters (e.g. `C:\Users\王小明`) produces a
  shim pointing at a path with `?`s, so `wenget` fails immediately after install. REASONED.
- Fix: write a relative shim (`%~dp0..\apps\wenget\wenget.exe` or similar), as the Rust
  `create_shim` already does, so no absolute path — ASCII or not — needs to be embedded.
  Effort: S.

### IN-6 (Low) `exit` in `install.ps1` closes the caller's shell under the documented `irm | iex` usage
- Evidence: `install.ps1` lines 63, 122, 140, 156, 168 call `exit` directly; README.md (lines
  43, 74) documents running the script via `irm … | iex`, which executes in the caller's own
  session, so `exit` terminates that session/window, hiding any error message printed just
  before it. REASONED.
- Fix: wrap script body in a function and `return`/`throw` instead of `exit`, or document an
  invocation that isolates the script (`& ([scriptblock]::Create((irm …)))`). Effort: S.

### IN-7 (Low) Version-fallback URL substitution can rewrite the wrong part of the URL
- Evidence: `installer::package::derive_versioned_package` (~`src/installer/package.rs:225-235`)
  does `b.url.replace(old_ver, new_ver)` and the same for the asset name — a bare string
  substring replace, not a tag-position-aware rewrite.
- Scenario: cached version `2`, asset URL `.../releases/download/v2/tool-linux.tar.gz`; if the
  API is rate-limited and a stale cache gives old_ver="4", requesting `tool@3` could replace
  an unrelated `4` elsewhere in the URL path (e.g. in the owner/repo segment) rather than only
  the version tag, or mis-rewrite an architecture token (`x86_64` → `x86_65` if version is
  `4`→`5`... contrived but shows the substitution isn't scoped). REASONED.
- Fix: rewrite only the tag segment after `/releases/download/` and the asset file name, not
  the full URL string. Effort: S.

### IN-8 (Low) Interpreter detection accepts a failing stub as "available" — REASONED
- Evidence: `installer::script::InterpreterCache::detect` (~lines 62-80) treats any successful
  process spawn (`.output().is_ok()`) as the interpreter being present, without checking exit
  status. Windows ships a Microsoft Store `python.exe` stub that spawns and exits 9009 when no
  distribution is installed; `bash.exe`'s WSL stub behaves similarly with no distro installed.
- Fix: require `status.success()`, and record which concrete interpreter name succeeded so the
  wrapper invokes that same name. Effort: S.

### IN-9 (Low) Release workflow: excess permissions, incomplete action pinning, residual from S-4
- Evidence: `.github/workflows/release.yml` grants `contents: write` + `actions: write`
  workflow-wide (lines 14-16); `actions: write` is unused. `dtolnay/rust-toolchain@stable`,
  `swatinem/rust-cache@v2`, `actions/*@v4` are tag-pinned, not SHA-pinned, in both `release.yml`
  and `ci.yml`. The 2026-11 fix (S-4) only SHA-pinned `cross`, `action-gh-release`,
  `winget-releaser`.
- Fix: scope `contents: write` to the `release` job only; drop `actions: write`; SHA-pin the
  remaining third-party actions; add Dependabot coverage for `github-actions` (currently only
  `cargo` per `.github/dependabot.yml` — verify and extend). Effort: S.

### IN-10 (Low) Workflow expression injection and a ref bug in `workflow_dispatch`
- Evidence: `release.yml` lines 288-289 interpolate `"${{ github.event.inputs.version }}"`
  directly into a `run:` shell block; `publish-gate.yml` line 83 does the same with
  `${{ github.event.workflow_run.head_branch }}`. Tag/branch names can contain shell
  metacharacters. Separately, the `build` job's checkout (release.yml line 107) has no `ref:`,
  so a manual dispatch builds whatever `main` HEAD currently is, not the tag being released —
  re-running the workflow for an old tag after `main` has moved attaches wrong-commit binaries
  to that release.
- Fix: pass values through `env:` and quote (`"$TAG_NAME"`); add
  `ref: ${{ inputs.version || github.ref }}` to the build checkout. Effort: S.

---

## Architecture & Correctness — Asset Selection (`core/platform.rs`)

### PL-1 (High) Glibc/musl ordering ignores asset content, so a side-tool asset wins over the real binary — PROVEN
- Evidence: `Platform::possible_identifiers` (`src/core/platform.rs:~700-731`) always orders
  `linux-<arch>-gnu` before the bare and `-musl` keys on non-musl systems;
  `Platform::find_best_match` (`~742-783`) takes the first key that exists in the manifest,
  regardless of what asset is filed under it.
- Scenario: a release ships `-musl` builds of the real tool plus one unrelated `-gnu` side
  binary. On a glibc machine the `-gnu` key is tried first, finds that one asset, and stops —
  installing the wrong program under the package's name. Reproduced on the live bucket with
  `codex`: `add codex -p x86_64-unknown-linux-gnu` plans only
  `argument-comment-lint-x86_64-unknown-linux-gnu.tar.gz`, not the codex binary.
- Fix: build candidates from all matching libc keys and rank by asset-name match to the
  package/repo name first, libc preference second; at minimum skip a libc key whose asset
  names don't start with the package/repo name. Effort: M.

### PL-2 (High) OS detection has no denylist, so Android/BSD/Solaris/Haiku builds are filed as Linux — PROVEN
- Evidence: `ParsedAsset::detect_os` (`src/core/platform.rs:~565-630`) falls back to "Linux" for
  any `.tar.*`/bare-binary name with an architecture keyword and no recognized OS keyword.
  `aarch64-linux-android` matches the literal `linux` substring; `netbsd`, `openbsd`,
  `dragonfly`, `illumos`, `solaris`, `haiku`, `omnios` have no exclusion.
- Scenario: live bucket packages affected include `glow` (Linux build sits alongside NetBSD and
  OpenBSD builds all offered together), `fzf` (Android arm64 build and Linux arm64 build both
  offered under `linux-aarch64`) plus `crush`, `fastfetch`, `tuios`, `bun`, `chezmoi`, `bottom`,
  `aria2`, `picoclaw`, `N_m3u8DL-RE`.
  - PROVEN: `add fzf -p aarch64-unknown-linux-gnu` plans both the Android and the Linux tarball;
    `add glow -p x86_64-unknown-linux-gnu` plans Linux, NetBSD and OpenBSD tarballs together.
- Fix: add an explicit "non-Linux OS token" denylist (whole-token match) checked before the
  Linux fallback, mirroring the existing `UNSUPPORTED_ARCHS` pattern. Effort: S.

### PL-3 (Medium) Extension classification is a denylist, so unknown package-manager/update-artifact formats are treated as installable binaries — PROVEN
- Evidence: `FileExtension::is_likely_binary_without_extension` (`~lines 300-390`) classifies
  any file with a platform keyword and an unrecognized extension as a plain binary.
- Scenario: live bucket entries for `neovim`, `deno`, `codebase-memory-mcp`, `rustdesk`,
  `Termix`, `yazi`, `waveterm`, `dbx`, `terminal`, `codex` expose `.whl`, `.flatpak`, `.snap`,
  `.appimage.zsync`, `.bsdiff`, `.nupkg`, `.mcpb`, sigstore `.zip.bundle`, and macOS
  `.app.tar.gz` files as separate installable variants, so `add -y` can install several of them
  at once for one platform. PROVEN: `add neovim -p linux-x86_64` plans both
  `nvim-linux-x86_64.tar.gz` and the `.appimage.zsync` file; `add dbx -p linux-x86_64` plans
  `DBX_x64.app.tar.gz` (a macOS bundle) as a Linux asset.
- Fix: flip to an allowlist — treat extensionless or numeric/version-suffixed names as bare
  binaries, classify any other suffix as `Unsupported`. Effort: S.

### PL-4 (Medium) Arch-less and "win64"/"x86-64"/"ia32" assets are miscategorized or double-counted — PROVEN
- Evidence: `BinarySelector::score_parsed`'s `parsed.arch == None` branch
  (`~lines 1110-1125`) lets arch-less assets count as exact matches for every architecture;
  `Arch::keywords` (`~line 137`) doesn't recognize `win64`, `ia32`, or `x86-64`; `detect_arch`
  (`~line 633`) turns `x86-64` into `i686` because it checks `contains("x86")` before excluding
  `x86_64`.
- Scenario: `jq-win64.exe`/`nvim-win64.zip` and ffmpeg's `win64-*.zip` appear as exact matches
  under `windows-i686` and `windows-aarch64` too, skipping the 32-on-64/x64-on-arm confirmation
  prompt; Termix's `*_ia32_*` build sits next to its real x64 build under `windows-x86_64` so
  `-y` installs both. PROVEN against both the live bucket and a fixture server.
- Fix: map `win64`→x86_64, `ia32`→i686, `x86-64`→x86_64 before the generic substring checks;
  restrict arch-less assets to `os.default_arch()` and route other architectures through
  `fallback_identifiers` so the confirmation logic still runs. Effort: S-M.

### PL-5 (Medium) `macosx` isn't recognized as a macOS keyword — PROVEN
- Evidence: `Os::keywords` (`src/core/platform.rs:77`) lacks `macosx`; the whole-word check
  rejects it as a substring of `mac`/`macos`/`osx`. `core/manifest.rs`'s `PLATFORM_TOKENS`
  already includes `macosx`, so the two tables disagree with each other.
- Scenario: `*-macosx_11_0_arm64.whl`-style assets (seen on `codex` in the live bucket) are
  filed under `linux-aarch64` instead of macOS, and a macOS request for that package finds
  nothing. PROVEN with both live bucket and fixture.
- Fix: add `macosx` to `Os::keywords` for macOS. Effort: S.

### PL-6 (Medium) `src`/`source` and `.md`/`.txt` are matched as substrings anywhere in the name, dropping real binaries — PROVEN
- Evidence: `is_likely_binary_without_extension` and `BinarySelector::should_exclude`
  (`~line 920`) use `.contains("source")`/`.contains("src")` and treat `.md`/`.txt`/`checksum`
  as substrings rather than suffix/whole-token matches.
- Scenario: Sourcegraph `src-cli` ships `src_linux_amd64`/`src_darwin_arm64`; both get excluded
  as "source", leaving only the Windows `.exe`, so `add src-cli -p linux-x86_64` or
  `-p macos-aarch64` reports "does not support platform". Any package literally named with
  `resource` or `checksum` as a substring is excluded outright. PROVEN against a fixture
  mirroring `src-cli`'s real asset names.
- Fix: match `src`/`source` as a whole token constrained to name patterns like `*-src.tar.gz`
  / `source.tar.gz`; match `.md`/`.txt` as filename suffixes only. Effort: S.

### PL-7 (Medium) `sweep_residue` can restore a package the user already deleted — REASONED
- Evidence: `InstalledStore::sweep_residue` (`src/core/store.rs:~420-445`) restores any
  `X.old-<ts>` directory whenever `X` is currently missing, with no check for whether `X` was
  deliberately deleted versus left behind by a failed `staged.commit()` cleanup
  (`installer/staging.rs`, which explicitly defers cleanup to `repair`). `commands/delete.rs`
  never removes sibling `X.old-*` residue.
- Scenario: an interrupted/failed update leaves `foo.old-T`; the user deletes `foo`; the next
  `wenget repair` restores `foo.old-T`, resurrecting the deleted package (possibly a
  half-written old version). With two residues at different timestamps, directory-listing
  order — not recency — decides which one comes back. Not reproduced end-to-end this session
  (needs a forced partial-cleanup failure); read from the code.
- Fix: have `del` remove sibling `X.old-*` residue for the key being deleted; when restoring,
  prefer the highest timestamp and require a readable package record before restoring.
  Effort: S.

### PL-8 (Low) GitHub API error wrapping always says "version not found", hiding rate-limit/5xx causes — REASONED
- Evidence: `providers::github::GitHubProvider::fetch_package` (`~lines 141-148`) wraps every
  `fetch_release_by_tag` failure as "Version '{v}' not found…", regardless of cause;
  `fetch_release_by_tag` keeps only the last of two attempts' errors.
- Fix: only use the "not found" message when the underlying error is actually a 404 on both
  attempts; otherwise surface the real error (rate limit, 5xx). Effort: S.

### PL-9 (Low) Version tags with a non-numeric prefix are shown (and likely compared) with the prefix intact — PROVEN (display)
- Evidence: `providers::github::fetch_package`/`fetch_latest_version` only
  `trim_start_matches('v')`.
- Scenario: `codex`'s tag `rust-v0.179.0` is shown as `vrust-v0.179.0`
  (`add codex -p x86_64-unknown-linux-gnu` prints this). Whether update comparisons also
  mishandle it wasn't separately confirmed this round (see CM-4 below, same root issue surfaced
  independently from the `update.rs` side). Effort: S.

### PL-10 (Low) Duplicate install-key resolution is directory-order dependent — REASONED
- Evidence: `InstalledStore::load_scanned` (`~lines 75-88`) keeps the first `ScanEntry::Loaded`
  per key in `read_dir` order, with no tie-break.
- Fix: pick deterministically (newest `installed_at`, or the directory matching
  `sanitize(key)` exactly) and report which copy was kept. Effort: S.

---

## Commands

### CM-1 (High) `update` can replace an installed direct-URL package with an unrelated bucket package of the same name, including a downgrade — PROVEN
- Evidence: `package_resolver::resolve_from_cache` (`src/package_resolver.rs:116-158`) checks
  the manifest cache by name *before* consulting the installed package's own `DirectRepo`
  record; `commands/add.rs`'s update-mode resolution then trusts whatever the cache/bucket
  returned.
- Scenario: install `https://github.com/fx/demo` at 1.0.0; later a configured bucket lists an
  unrelated `demo` package from `other/demo` at 0.5.0. `wenget update -y` reports
  `demo 1.0.0 -> 2.0.0` (the real upstream's release) but actually installs the bucket's
  `other/demo` 0.5.0 binary under the `demo` name/record — a silent swap and downgrade, exit 0.
- Fix: in update mode, resolve each installed key by its recorded source —
  `DirectRepo{url}` → `resolve_from_url(url)`; `Bucket{name}` → only cache entries from that
  same bucket. Effort: S-M.

### CM-2 (High) First-time `wenget init` can delete the running binary if it's already on PATH — REASONED
- Evidence: `commands/init::run` calls `setup_wenget_executable` unconditionally on first init
  (`src/commands/init.rs:316`), which calls `installer::create_symlink(current_exe, bin/wenget)`
  (`init.rs:388`); `create_symlink` removes whatever exists at the link path before creating
  the new symlink.
- Scenario: README's "Method 3: Manual Installation" tells a user to place the binary
  somewhere on PATH (e.g. `~/.local/bin/wenget`) and then run `wenget init`. If that path
  happens to be (or resolve into) the computed bin dir, the real binary is deleted and
  replaced with a self-referential symlink. Not reproducible under `WENGET_ROOT` sandboxing
  (the root always "exists" there, so the vulnerable first-init branch isn't taken) —
  REASONED from the code path only; flag for verification on a real install.
- Fix: skip the symlink step when `canonicalize(current_exe) == canonicalize(link)`, or when
  the link path is a regular (non-symlink) file that isn't the shim being created. Effort: S.

### CM-3 (Medium) A broken `config.toml` locks every command, including the ones meant to fix it — PROVEN
- Evidence: `Config::new` (`src/core/config.rs:32`) propagates a TOML parse error with `?`;
  `main.rs` constructs `Config::new()` before dispatching to `Commands::Config` (main.rs:~90).
- Scenario: a malformed `download_connections = 4x` in `config.toml` makes every subsequent
  command — including `config` itself and `repair` — exit 1 with a raw TOML parse error,
  instead of the "ignored until fixed" warning the `config` subcommand's own code already
  prints for other validation failures.
- Fix: treat a parse failure the same as a validation failure (warn + defaults); at minimum
  let `Commands::Config` build its paths without requiring a parsed `Config`. Effort: S.

### CM-4 (Medium) Version comparison truncates to leading numeric dot-segments, missing real upgrades for tagged releases — PROVEN
- Evidence: `update::is_newer_version` (`src/commands/update.rs:99`) does
  `.filter_map(parse::<u64>)` over `.`-split segments, used by `should_update`,
  `filter_up_to_date_targets` and `handle_fetch_failure`.
- Scenario: 11 packages in the shipped bucket use non-trivial tags (`jq`, `bun`, `codex`,
  `mosh`, `Termix`, `basalt`, `aria2`, `N_m3u8DL-RE`, `tmux-builds`, others) — e.g.
  `jq-1.8.2`→`[8,2]` vs `jq-2.0.0`→`[0,0]` reads as "older"; `0.6.0-beta`→`[0,6]` misses the
  bump to `0.6.1-beta`. PROVEN with a fixture (`demo-1.0.0` installed, `demo-2.0.0`
  published): `update -y` reported "up to date".
- Fix: strip a non-digit prefix up to the first digit, compare digit runs as a sequence, fall
  back to "differs" on shape mismatch. Effort: S.

### CM-5 (Medium) Named `update <pkg>` can downgrade a direct-URL package (prior fix only covered bare `update`) — PROVEN
- Evidence: named updates of `DirectRepo` packages bypass `should_update`;
  `filter_up_to_date_targets` passes them straight through and `add::classify_package_plan`
  treats any version difference as an upgrade.
- Scenario: installed 1.0.0, upstream's "latest" is 0.9.0 (e.g. after a release rollback).
  `update -y` (bare) correctly says "up to date"; `update demo -y` installs 0.9.0 anyway.
  PROVEN.
- Fix: in update mode, skip the item when `!should_update(installed, target)` regardless of
  whether it was named explicitly. Effort: S.

### CM-6 (Medium, regression from `35c8087`) `update` permanently fails after `bucket del`, or when a package drops out of its bucket — PROVEN
- Evidence: `prepare_upgrade_jobs` (`src/commands/update.rs:425`) pushes a package to
  `unchecked` whenever it isn't found in the cache; `resolve_all_targets` (line ~155) bails
  with an error once anything is unchecked, even with nothing to upgrade.
- Scenario: install a package from bucket `fxb`, then `bucket del fxb`. Every later
  `update -y` prints `Error: Could not check 1 package(s) for updates: demo`, exit 1 — forever,
  until the package is manually removed. Before `35c8087` this path was a warning with exit 0.
- Fix: only mark a package "unchecked" when its configured bucket's fetch actually failed this
  run (track a per-source `fetch_failed` flag); a removed bucket/package should warn, not
  error. Effort: S.

### CM-7 (Medium) `add <bucket-script> -c NAME` installs files under one name but records them under another, so `del` can't fully clean up — PROVEN
- Evidence: `commands/add::install_script_from_bucket` installs files under `command_name`
  but calls `record_installed` with the script's original `name` (`add.rs:1674`).
- Scenario: `add greet -c hey -y` then `del hey -y` reports success, but
  `apps/greet/.wenget/package.json` remains and `list` still shows `hey` as installed.
- Fix: key the installed record by `command_name`, or keep the app dir under `name` and only
  rename the launcher (pick one and make record/launcher consistent). Effort: S.

### CM-8 (Medium) `rename X X` silently deletes the launcher while reporting success — PROVEN
- Evidence: `rename::validate_new_name` (`rename.rs:202`) exempts the package being renamed
  from the collision check; `rename_command` (`rename.rs:287`) recreates the launcher at the
  same path, then removes `old_shim` — which is now the just-created new one.
- Scenario: `rename hello hello` prints "✓ Successfully renamed command"; `bin/` ends up with
  no launcher for `hello`. The same removal-after-create ordering also clobbers a different
  command of the same package if renamed to that command's name.
- Fix: reject when new name equals old name, and check collisions against the package's own
  other commands too. Effort: S.

### CM-9 (Medium) A name present in two configured buckets installs twice into one app directory, picked by hash-map order — PROVEN
- Evidence: `package_resolver::resolve_from_cache` returns every exact-name cache match across
  buckets; `install_packages` installs each into the same `apps/<name>` directory sequentially.
- Scenario: `demo` exists in bucket `other` (0.5.0) and bucket `fxb` (2.0.0); `add demo -y`
  installs 0.5.0 then overwrites it with 2.0.0, printing `2 package(s) installed: demo demo`.
  Which version survives depends on `HashMap` iteration order, ignoring bucket priority.
- Fix: pick one match by configured bucket order/priority for an exact name, or prompt when
  ambiguous. Effort: S.

### CM-10 (Low) Rate-limit/5xx from the GitHub API is reported as "Not found" for installed direct-URL names — PROVEN
- Evidence: `info::run` falls back to a script lookup on any resolver error (`info.rs:55`);
  `add::resolve_inputs` does the same for installed `DirectRepo` names (`add.rs:966`).
- Scenario: with the API returning a rate-limit 403, `info https://github.com/fx/demo` and
  `update demo` (an installed direct-URL package) both print "Not found" instead of the real
  rate-limit error; a prior fix (`eb19b8b`) only covers fresh `add` of a URL, not these two
  paths. Effort: S.

### CM-11 (Low, introduced by `35c8087`) `bucket refresh` reports success for a bucket whose fetch actually failed — PROVEN
- Evidence: `carry_over_bucket` (`cache.rs:268`) copies the old `sources` entry forward
  unchanged; `run_refresh` (`bucket.rs:186-209`) prints every source with a ✓ regardless.
- Scenario: a bucket manifest URL returns 404; `bucket refresh` output is identical to a
  successful run (✓ for the stale bucket, "Cache refreshed successfully!", exit 0) — the only
  sign of trouble is a debug-level log line. Effort: S.

### CM-12 (Low, introduced by `35c8087`) A single permanently-unreachable bucket forces a full cache rebuild on every command — PROVEN
- Evidence: `build_cache_from_results` (`cache.rs:261`) sets `last_updated = now - ttl` whenever
  any source fails, so `get_or_rebuild_cache` always treats the whole cache as stale.
- Scenario: one unreachable bucket host adds the full fetch-all-buckets cost (measured here as
  several seconds per invocation with the fixture's intentional 404) to every `search`, `info`,
  `list -a` and `add`. Fix: retry only the failed source, or use a short (~1h) stale-retry TTL
  rather than invalidating the whole cache. Effort: S-M.

### CM-13 (Low) README's documented `update` failure behavior doesn't match the current exit-code logic — REASONED
- Evidence: README.md:301-304 describes `update` as erroring on packages it couldn't check;
  `resolve_all_targets` (`update.rs:155-158`) only warns (exit 0) when at least one other
  package did upgrade. Effort: S (doc or code, pick one).

### CM-14 (Low) Inconsistent exit codes for "nothing happened" outcomes — PROVEN
- Evidence: `update <missing-pkg>`, `bucket add` of a duplicate, `bucket del <missing>` all
  exit 0; `info`/`rename`/`add` of a missing name exit 1. Effort: S.

### CM-15 (Low) `bucket create`/CI manifest regeneration reorders the whole file on every run — PROVEN (git history)
- Evidence: `ManifestGenerator::generate` (`bucket.rs:689`) iterates `self.packages.values()`
  (a `HashMap`); `Package.platforms` (`manifest.rs:154`) is also a `HashMap`. Commit `c265506`
  changed one version but reordered 83 of 93 packages; `ddf3faa` shows +6474/-6491 lines for a
  routine update. Fix: sort packages/scripts by name and serialize platform maps via
  `BTreeMap`. Effort: S.

---

## Prioritized Action Plan

1. **Quick wins (< 1 day):** PL-2, PL-5, PL-6 (OS/extension/token matching fixes), IN-1, IN-3
   (symlink/dangling-link handling, same root cause across 3 call sites), CM-3, CM-4, CM-5,
   CM-6, CM-7, CM-8, CM-9, D-2 (`cargo update`), IN-9/IN-10 (workflow hardening).
2. **Medium-term (1-5 days):** PL-1, PL-3, PL-4 (asset-scoring overhaul — ranking instead of
   first-match), IN-2, CM-1 (source-aware update resolution), CM-12.
3. **Long-term/process:** stop the `cargo audit` CI gate from staying red unnoticed (treat a
   failing scheduled/PR job as actionable, not informational); add Windows-sandbox or CI-based
   verification for CM-2/IN-4/IN-5/IN-6 before trusting them beyond REASONED.

## Metrics

- Files analyzed: ~45 Rust modules (22,522 LOC in `src/`), `install.sh`, `install.ps1`, 5
  GitHub Actions workflows, `bucket/manifest.json` (93 packages) used as live scoring fixture.
- `cargo test`: 253 passed, 0 failed, 4 ignored (network).
- Coverage (`cargo llvm-cov`): 74.17% lines / 74.94% regions / 80.57% functions overall;
  weakest: `commands/search.rs` 8%, `utils/prompt.rs` 10%, `commands/config.rs` 32%,
  `commands/update.rs` 36%, `commands/bucket.rs` 42%.
- `cargo audit`: 4 vulnerabilities, 2 unmaintained, 4 yanked (up from 0 new since the
  2026-11-13 lockfile fix — see D-2).
- Findings: 6 High, 16 Medium, 14 Low (36 total, all new relative to prior audits).
