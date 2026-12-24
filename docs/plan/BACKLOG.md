# Backlog
Status: In progress

The one living record of open work. Rows move to Done with the commit that closed them and are
never deleted. Evidence is file + symbol, never a line number. `Verified` is the date the row was
last checked against the tree — not when it was opened.

## Open

| ID | Opened | Verified | Pri | Finding | Evidence | Effort | Acceptance |
|---|---|---|---|---|---|---|---|
| DL-1 | 2026-10-01 | 2026-10-01 | P3 | An out-of-range `download_connections` (not 1-16) fails `Preferences::validate`, so every preference falls back to its default (also `preferred_platform`, `custom_bin_path`) with only a warning. | `core::config::validated_or_default`; `Preferences::validate` | S | A bad `download_connections` alone is clamped or ignored with a warning; the other keys still apply; test covers it |
| LK-1 | 2026-11-14 | 2026-11-14 | P3 | No cross-process lock on the wenget root: concurrent `add`/`update`/`repair` race on `apps/`, `bin/`, the cache, and `sweep_residue` can remove a running install's staging dir. | `core::store::InstalledStore::sweep_residue`; `installer::staging::StagedInstall` | M | Mutating commands take an advisory lock under the root; a second process waits or fails clearly; test covers two holders |
| TS-1 | 2026-11-14 | 2026-11-14 | P3 | Thin tests relative to size and risk: URL install loop, self-update replacement, `info`, `migrate`. Coverage is unmeasured. | `commands::add`, `commands::update::download_and_extract_self`, `commands::info`, `core::migrate` | M | Each has offline tests for its main path and one failure path; CI reports `cargo llvm-cov` |
| AD-1 | 2026-11-14 | 2026-11-14 | P3 | The direct-URL install loop nests deeply and cleans up by hand instead of `CleanupGuard` like the other download sites. | `commands::add` URL loop | S | Loop split into a helper; the downloaded file is removed on every exit path |
| LA-1 | 2026-12-23 | 2026-12-23 | P3 | `repair` and `del self` do not recognize Python/PowerShell script launchers (wrapper files, not links), so leftover ones are never reported or removed. | `installer::launcher::points_into_apps` used by `commands::repair::provable_orphan_shims` and `commands::delete::remove_launchers`; `launches_into` already covers wrappers | S | An unowned script wrapper is listed by `repair` and removed by `del self` |
| LA-2 | 2026-12-23 | 2026-12-23 | P3 | Reinstalling a renamed local/URL script or file (`add x.py`, `rename x y`, `add x.py`) creates launcher `x` again and leaves `y` behind, tracked by no record. | `commands::add::install_single_script`; `installer::local::install_local_file` | S | After the reinstall the package has exactly one launcher, and `del x` leaves none |
| LA-3 | 2026-12-23 | 2026-12-23 | P3 | `bucket add` and `bucket del` delete the whole manifest cache, so the last good copy of another bucket that is down is lost. | `commands::bucket::run_add`, `run_del` call `Config::invalidate_cache` | S | With bucket `a` unreachable, `bucket add b` still leaves the packages of `a` searchable |
| LA-4 | 2026-12-23 | 2026-12-23 | P3 | REASONED: bare `update` compares only the first installed variant of a repo, so if variants are at different versions (one failed to update) the older one can be reported up to date. | `commands::update::prepare_upgrade_jobs` (`variants[0]`) | S | With `x` current and `x::v` outdated, `update` upgrades `x::v` whatever the record order |
| PL-11 | 2026-12-23 | 2026-12-23 | P3 | Zip assets whose name has no separate OS word are never offered: `Microsoft.WindowsTerminal_*_x64.zip` (so `terminal` has no installable asset), `fnm-arm64.zip`, `DBX_*_x64-portable.zip`. | `core::platform::ParsedAsset::detect_os` | S | `terminal` offers its x64, x86 and arm64 zips on Windows; the golden diff shows no wrong OS |
| LA-6 | 2026-12-23 | 2026-12-23 | P3 | REASONED: with `custom_bin_path` on another drive than wenget's data, package launchers on Windows are broken: they join `%~dp0` with an absolute path. `init` handles this case for `wenget.cmd`. | `installer::shim::create_shim`, `installer::script::create_script_launcher`; recognition in `installer::launcher::points_into_apps` | S | A package installed with the bin directory on another drive runs, and `update` and `del` still recognize its launcher |
| IN-11 | 2026-12-23 | 2026-12-23 | P3 | REASONED: `install.ps1` under `irm \| iex` leaves its functions (`Write-Warning` replaces the built-in one) and `$ErrorActionPreference = "Stop"` in the user's session. | `install.ps1` | S | After the one-liner, `$ErrorActionPreference` and `Write-Warning` are unchanged |
| PL-14 | 2026-12-24 | 2026-12-24 | P3 | `add <name> -p` without a value only gives clap's usage error and does not list the platforms the package has. PL-13 did this for `-v` only; an unknown `-p` value already lists them. | `cli::Commands::Add` (`platform: Option<String>`); `commands::add::resolve_inputs` | S | `add sshi -p` lists the platforms of `sshi` and installs nothing; `add sshi -p <platform>` is unchanged |
| RP-1 | 2026-12-23 | 2026-12-23 | P3 | `repair` reports `apps/wenget`, where the installers put wenget itself, as an untracked app directory and suggests `wenget add wenget`. | `commands::repair::print_installed_findings` | S | `repair` after `install.sh` reports no issue |

## Pending verification

| Item | Closed by | Verifies when | Fallback |
|---|---|---|---|
| IN-10 Workflow expression injection (`inputs.version`, `head_branch` interpolated into `run:`) and a missing `ref:` means `workflow_dispatch` can attach wrong-commit binaries to an old release. | 61ba1b6 | The next manual run of the release workflow builds the given tag in every job (the tag-triggered release v4.2.2 worked) | Fix the `ref:` expression |
| DL-2 bucket fetch failure swallowed as "All packages are up to date" (sandbox real-binary repro: 503 bucket → before `exit=0` "All packages are up to date", after `exit=1` "Could not check 1 package(s) for updates: foo"; cache kept its package) | 35c8087 | `wenget update` on ezpad with this build checks every bucket package and upgrades `oh-my-pi` past 18.12.6 | Reopen DL-2 with the ezpad output |

## Awaiting external

| Item | Blocked on | Ready when |
|---|---|---|
| S-4 + SI-5 user PATH via registry, `del self` cleans system PATH | Windows account name containing `'` | `init`/`del self` verify PATH addition/removal on that account |

## Watching

| Item | Why not now | Trigger | Re-read |
|---|---|---|---|
| Real `~/.wenget` state after IM-5 test | State is consistent (fd 10.5.0 from bucket wenget, launcher `~/.local/bin/fd`), prior state unknown | User reports fd issues | 2026-09-23 |
| `chrono` unmaintained (RUSTSEC-2026-0543), direct dependency | Warning only, no vulnerability; replacing it is outside the audit fixing plan | Advisory escalates | 2026-12-23 |
| `number_prefix` unmaintained (RUSTSEC-2025-0119), pulled in by `indicatif` | Warning only, no vulnerability; needs an `indicatif` upgrade | Advisory escalates or `indicatif` bump lands | 2026-09-23 |

## Done

| ID | Finding | Closed by |
|---|---|---|
| PL-13 | `add <name> -v` without a value only gives clap's usage error, and an unknown version gives an HTTP 404 after a plan that shows the latest release's link. Neither lists the versions that can be installed. | f9b3624 |
| PL-12 | `add codex -y` installs every variant: 8 packages, and two more archives that hold only debug symbols fail, so the command exits 1. Seen with v4.2.2 on Linux aarch64. | dea9162 |
| BK-1 | The bucket lists `superyngo/wenfo` and `superyngo/bkp`, which are private: other users cannot download them, and the manifest workflow cannot refresh them. | f4d1021 |
| IN-9 | Release workflow over-grants `contents: write`/`actions: write` workflow-wide; several actions are tag- not SHA-pinned (residual of S-4). | 61ba1b6 |
| UN-1 | On Windows with a non-ASCII user name, `del self` reports success but deletes nothing: the cleanup script holds the path as UTF-8, which cmd reads in another code page. Reproduced on a CI runner (user `Zoë王`). The cleanup script of a self-update is written the same way, so `wenget.exe.old` stays until the next update (REASONED). | 7a72a30 |
| UN-2 | On Windows, `del self` leaves a minimized command window open: `start` runs a script with `cmd /K`. Reproduced on a CI runner. | 7a72a30 |
| IN-4 | `install.ps1` ignores wenget's exit code on install/uninstall, reporting success on failure. | 1f152e1 |
| IN-5 | `wenget.cmd` written by `install.ps1` corrupts to `?` characters under a non-ASCII user profile path. | 1f152e1 |
| IN-6 | `exit` in `install.ps1` closes the caller's shell under the documented `irm \| iex` usage, hiding error output. | 1f152e1 |
| LA-5 | While `config.toml` is unreadable or invalid, `custom_bin_path` is ignored too: `add` and `repair` write launchers to the default bin directory, and `del` leaves the ones in the custom directory behind. Related to DL-1. | c587c72 |
| CM-3 | A malformed `config.toml` makes every command, including `config` and `repair`, fail with a raw TOML error instead of the usual "ignored until fixed" warning. | 1b8ba86 |
| CM-10 | Rate-limit/5xx errors are shown as "Not found" for `info`/`update` on installed direct-URL names (prior fix `eb19b8b` only covers fresh `add`). | f24d2dc |
| PL-8 | GitHub API errors (rate limit, 5xx) on a versioned fetch are always reported as "version not found". | f24d2dc |
| PL-7 | `sweep_residue` can restore an `X.old-<ts>` directory after the user deliberately deleted `X`, and picks by directory order, not recency. | c6649da |
| PL-10 | Duplicate install-key resolution (`load_scanned`) is `read_dir`-order dependent with no tie-break. | c6649da |
| IN-7 | Version-fallback URL substitution (`derive_versioned_package`) does a bare string replace, not scoped to the version tag/asset name. | 67535e9 |
| IN-8 | Interpreter detection accepts a failing stub (e.g. Windows Store Python/WSL stub) as "available". | 04c6003 |
| PL-9 | Release tags with a non-numeric prefix (e.g. `rust-v0.179.0`) keep the prefix after `trim_start_matches('v')`, shown as `vrust-v0.179.0`. | 7c32b87 |
| CM-14 | Inconsistent exit codes: some "nothing happened" outcomes exit 0 (`update <missing>`, duplicate `bucket add`, `bucket del <missing>`), others exit 1 (`info`/`rename`/`add` of a missing name). | 924eb2e |
| PL-2 | OS detection has no denylist for Android/BSD/Solaris/Haiku/OmniOS, so these are filed as Linux and offered/installed alongside or instead of the real Linux build (proven: `glow`, `fzf`, others). | b9fbb03, 41aa559 |
| PL-5 | `macosx` isn't a recognized macOS keyword in `Os::keywords`, though `manifest.rs`'s `PLATFORM_TOKENS` already has it — the two disagree. | 0780183 |
| PL-4 | Arch-less assets count as exact matches for every architecture; `win64`/`ia32`/`x86-64` aren't recognized arch keywords, causing wrong or duplicate installs. | 0b7f590 |
| PL-3 | Extension classification is a denylist; unknown package-manager/update-artifact formats (`.whl`, `.flatpak`, `.appimage.zsync`, `.app.tar.gz`, etc.) are treated as installable binaries and can all install at once. | ac66283 |
| PL-6 | `src`/`source`/`.md`/`.txt`/`checksum` matched as substrings anywhere in the name, dropping real binaries (proven: `src-cli`). | 1cccf44 |
| PL-1 | Glibc/musl key ordering in `possible_identifiers`/`find_best_match` ignores asset content, so a side-tool asset under the preferred libc key wins over the real binary (proven on live bucket: `codex`). | 2dad779, 1cfa962 |
| CM-15 | `bucket create`/manifest regeneration reorders the whole file on every run because packages and platforms are `HashMap`s. | 8a185fc |
| CM-4 | `is_newer_version` truncates versions to leading numeric dot-segments, missing real upgrades for 11+ bucket packages with tagged releases (`jq-1.8.2`, `0.6.0-beta`, etc). | d01ccb7 |
| CM-1 | `update` resolves an installed direct-URL package by cache name first, so a bucket package of the same name silently replaces (and can downgrade) it. | dbc08af |
| CM-9 | A name present in two configured buckets installs twice into one app directory; which version survives depends on HashMap order. | dbc08af |
| CM-5 | Named `update <pkg>` can downgrade a direct-URL package; the prior downgrade fix (IM-8) only covered bare `update`. | 6c4aebf |
| CM-6 | Regression from 35c8087: `update` errors permanently after `bucket del`, or when a package drops out of its bucket, even with nothing left to upgrade. | 3975b19 |
| CM-11 | Regression from 35c8087: `bucket refresh` reports a ✓ for a bucket whose fetch actually failed. | 3975b19 |
| CM-12 | Regression from 35c8087: one permanently-unreachable bucket forces a full cache rebuild (refetch of every bucket) on every command. | 3975b19 |
| CM-13 | README's documented `update` failure behavior (errors on unchecked packages) doesn't match the current exit-0-with-partial-success logic. | 3975b19 |
| D-2 | `cargo audit` failed on serde_json (3 advisories) and url (1); CI `audit` job green on 2026-12-23 | df457a5 |
| IN-1 | Script launchers on Unix write through an existing symlink, overwriting its target (another package's binary or arbitrary user data). | 37f6303 |
| IN-2 | Local/script installs can replace a launcher another installed package still owns, with no check or confirmation. | 37f6303 |
| IN-3 | `update`/`del`/script-uninstall use `.exists()` (follows symlinks) instead of `symlink_metadata`, so dangling launchers from dropped executables are never removed. | 7be9be9 |
| CM-2 | First-time `wenget init` can delete the running binary if it is already placed on PATH at the computed bin-dir path. | 0e2476f |
| CM-8 | `rename X X` deletes the launcher while reporting success; renaming to another command of the same package has the same bug. | 001a686 |
| CM-7 | `add <bucket-script> -c NAME` installs files under `command_name` but records them under the script's original name, so `del` can't fully clean up. | 6f20c60 |
| S-1 | Tar path traversal arbitrary file write vulnerability (Zip Slip) | 67c0bb9 |
| S-2 | 7z path traversal arbitrary file write vulnerability | 67c0bb9 |
| S-3 | Unvalidated package names allowing path traversal during deletion | fb2d2e3 |
| T-1 | `cargo test` overwriting user's live `~/.wenget/installed.json` | fb2d2e3 |
| A-1 | Non-atomic writes to `installed.json` | 82a21ee |
| A-2 | Unused `tokio` dependency with `full` features in `Cargo.toml` | fb2d2e3 |
| Q-1 | Byte-offset vs character-index panic on non-ASCII asset names | fb2d2e3 |
| Q-2 | Unchecked `unwrap()` on empty platform binaries in `search` | fb2d2e3 |
| M-1 | Absence of CI workflow running fmt, clippy, and tests across OSes | fb2d2e3 |
| M-3 | Structure map in `AGENTS.md` omitting modules | before 2026-09-23 (see audit status table) |
| M-6 | README documenting incorrect bin directory | before 2026-09-23 (see audit status table) |
| M-7 | Architectural rationale buried in changelog rather than `docs/` | before 2026-09-23 (see audit status table) |
| IM-1 | Failed installs exiting with status code 0 | fbfbef0 |
| IM-2 | Error reporting dropping underlying root cause chain | 4038c74 |
| IM-3 | `--verbose` and `RUST_LOG` ignored; INFO logs leaking into output | 5da4d1d |
| IM-4 | `rename` failing on non-bash script packages on Unix; Windows script shim recreation verified on 2026-09-29 | 563c5fc |
| IM-5 | Package record written after staged swap risking untracked installs | a923375 |
| SI-1 (Q-4) | Duplicate asset scoring engines in `platform.rs` | 6e5279a |
| SI-2 | Duplicated `fetch_package` and `fetch_package_by_version` methods | 3f56915 |
| OP-1 (P-1) | Excessive GitHub API calls per package (4–8 calls reduced to 1) | 3f56915 |
| Rate limit reported as "Not found" | Unfetchable GitHub URLs reporting "Not found" instead of rate limit error | eb19b8b |
| GITHUB_TOKEN support | `add`, `update`, `info` support for `GITHUB_TOKEN` authentication | d787223 |
| DEP-1 | Dependabot alerts #1–#10 (`tar`, `rustls-webpki`, `quinn-proto`, `rand`) plus `rustls` RUSTSEC-2026-0285 | bf4bfc5 |
| DEP-2 | `sevenz-rust` abandoned with unpatched path traversal (RUSTSEC-2026-0245); `extract_7z` let rooted/drive-prefixed names through on Windows | 582aa40 |
| A-4 | Vestigial `SourceProvider` trait | 3f56915 (verified 2026-09-23) |
| M-4 | `AGENTS.md`/`CLAUDE.md` redundancy — `CLAUDE.md` is a 5-line pointer | before 2026-09-23 (verified 2026-09-23) |
| Q-7 | `.to_str().unwrap()` in Windows self-update/uninstall | merged into S-8 (2026-09-23) |
| P-4 | Linear name lookup in resolver | dropped 2026-09-23: 68 packages, µs-scale scan |
| P-5 | `bucket create` 1 s sleep per package | dropped 2026-09-23: intentional guard against GitHub secondary rate limits on maintainer-only command |
| IM-13 | `wenget config` fails when `$EDITOR` has arguments; `$VISUAL` ignored | db83e37 |
| IM-7 | Invalid `config.toml` preferences used despite "using defaults" warning | 5a6748a |
| IM-6 | Package record save failure reported as success | e7839a2 |
| B-1 | `repair` treats a directory or dangling symlink at launcher path as healthy | 60c9dfe |
| IM-10 | "Removed obsolete command" printed when removal failed | eed670d |
| IM-14 | GitHub repo URLs classified by substring (source archives kept as repo URLs on purpose) | f761851 |
| CL-4 | `config.toml` template documents wrong user bin dir | c3fa271 |
| CL-7 / CL-2 | Unused `thiserror`; `#[allow(dead_code)]` on live items | d1cc80d |
| B-5 | `add`/`delete` ignore `custom_bin_path` (`del self` split out as B-6) | d201b7a |
| S-9 | Plaintext `http://` accepted silently — now warns (warn variant, not reject) | ed6bd77 |
| T-4 | `delete.rs` test re-implemented dedup logic | f099e1c |
| T-5 | No adversarial archive tests (zip, corrupt tar/7z) | 3cae2b4 |
| M-2 | 4.5 MB `bucket/wenget` committed each release (history not rewritten) | c8b8115 |
| M-5 | `zip 0.6`, duplicate `bzip2`, unmaintained `is_elevated` | d5cdbfe |
| IM-8 | API update path offered downgrades | 7258539 |
| IM-9 | Downloads leaked on error paths | 495271b |
| IM-12 | `repair` could not recreate missing launchers | 7abe3dc |
| SI-3 | Resolver used a hand-rolled glob (`add 'x[12]*'` failed) | 01287ac |
| SI-4 | `init` copied `installer::create_symlink` | b842c67 |
| SI-8 | Bucket subcommand enum mapped by hand | b842c67 |
| SI-9 | Numeric-suffix loop copied three times | b842c67 |
| SI-11 | Five batch tally/summary blocks in `add.rs` | bae251a |
| B-2 | `update` restored original script name after `wenget rename` | f16063e |
| B-4 | `update self` warned "'self' is not installed" | 34a8258 |
| B-7 | `init`/`del self` under `WENGET_ROOT` edited the real rc files/registry PATH | 248afa2 |
| B-8 | `del self` under `WENGET_ROOT` deleted an executable outside the root | 33315ef |
| B-10 | Empty `apps/.staging/` left behind after install | df5be2e |
| T-2 | No end-to-end integration tests (added `tests/lifecycle.rs`, 6 offline scenarios; `update` split into T-3) | 205ab40 |
| Q-6 | `bin_dir()` `expect` on missing home (unreachable in practice; user bin dir now resolved at construction) | 9fc727e |
| CL-1 (A-3, Q-3) | Positional flags from `update` into `add` (`InstallOptions` in aca10c9; internals now take `&InstallOptions`, unused `_parent_package` dropped; Installer split moved to CL-8) | 4583858 |
| T-3 | `update` untested end to end (`tests/update.rs` runs it against a local HTTP fixture via the `WENGET_GITHUB_API` test hook: upgrade, up-to-date, API-failure fallback) | f7f809e |
| CL-8 | No headless `Installer` (`installer::package`: `target_package`, `filter_binaries`, `PackageInstaller::install` + `select_executables` behind the `InstallUi` trait; `install_package` and its 9-param allow gone; the plan/render phase of `install_packages` stays in CL-6) | b94e499 |
| T-6 | Untested `init`/`bucket`/`info`/`list` (unit tests for `ManifestGenerator` helpers, `merge_manifests`, `truncate_desc`, `detect_shell_configs`, `update_shell_config`; `tests/cli.rs` runs bucket add/list/del, `list --all`, `info`, and idempotent `init -y` offline) | 230f01c |
| SI-12 (A-5) | Divergent HTTP clients (`utils::http::shared_client` is the one process-wide client; `HttpClient` and checksum probes use it with per-request timeouts, while the downloader relies only on the client-level 30 s timeout, which bounds headers and each read rather than the whole body; token stays `HttpClient`-only by design so asset hosts never see it) | 105d9dc |
| SI-7 (Q-8) | Dead items masked by `#[allow(dead_code)]` (dead helpers, enum variants, `is_exact`, `RateLimit`, non-Windows registry stubs removed; test-fixture accessors kept as `#[cfg(test)]`; remaining allows are platform- or test-scoped `cfg_attr`) | 21b5b67 |
| OP-2 (P-2) | Cache and Installed set re-read during `update`/`add` (`add::run_with` takes the caller's `InstalledSet` and `ManifestCache`; `update_cache_with_packages` updates the in-memory cache; `update` now loads the cache 0 extra times and the Installed set once, `add` loads the cache once) | d1a58be |
| P-3 | Whole cache cloned to display `list --all` (`list_all_packages` borrows from `ManifestCache`; clone helpers removed) | 32ba581 |
| BUG (info) | `info <missing>` exited 0 (`info::run` now fails when any name is not found) | 66f9afa |
| BUG (variant) | `extract_variant_from_asset` turned `x86_64` into variant `64` (patterns normalized like the name) | f112c57 |
| BUG (list order) | `list --all` printed scripts in random HashMap order (now sorted by name) | e8dfe08 |
| OP-3 | `repair` scanned `apps/` three times (`InstalledStore::load_scanned` returns set and entries; `duplicate_keys` takes the entries) | 8cb3ed3 |
| OP-5 | Candidate executables opened up to three times (`probe_file` reads permission and head bytes through one handle) | c763b1f |
| OP-4 (P-6) | Asset names lowercased repeatedly, keyword arrays rebuilt per call (`ParsedAsset::from_lower`; helpers take lowercase; `const` tables) | 1b24ee2 |
| IM-11 | Self-update skipped permission/magic-byte checks (`find_executable` takes the extraction dir) | 375da56 |
| IM-15 | Download filename parsed from the URL (`sanitize_path_component(asset_name)` in `PackageInstaller::install` and self-update) | 6d9d97d |
| Q-9 | Backup failure swallowed before resetting `buckets.json` (`repair_buckets` errors, `BucketConfig::load` warns and leaves the file) | 3766ba6 |
| S-7 | Launcher paths interpolated unescaped (`sh_single_quote` for Unix wrappers; `escape_cmd_quoted` doubles `%` in `.cmd` shims) | 289ea13 |
| B-3 | Dead `FallbackType` variants (already removed by the dead-code sweep; only `Arch32On64`/`X64OnArm` remain) | 21b5b67 |
| CL-3 | `meta_version` glossary drift and `get_or_create_installed` alias (field is `schema_version` in code, serialized as `meta_version` so older builds keep their version gate; alias removed) | 902deb0 |
| CL-5 | Deprecated `parent_package` threaded through constructors (field removed; `InstalledSet::migrate` takes legacy parents read from raw JSON) | c2a9cb8 |
| SI-6 | Launcher creation `cfg` switches duplicated across install/rename/repair (unified in `installer::create_launcher`) | a273e99 |
| S-5 | Best-effort checksum downgraded on probe failure; `PlatformBinary.checksum` unused (probe failure aborts unless `--skip-checksum`; mismatch never overridable; manifest checksum verified first) | ecaea8e |
| B-6 | `del self` removed the default bin dir from PATH, not `custom_bin_path`, and could strip user-owned entries (`init` records each PATH entry it adds in `path.json` via `core::path_record`; `del self` removes exactly those, otherwise leaves PATH alone) | 351b704 |
| A-6 | Data model spawned processes and performed disk I/O (interpreter probing now `installer::script::is_interpreter_available`/`installable_script`; legacy migration in `core/migrate.rs`) | 629967c |
| A-7 | `core/` modules depended upward on root-level `bucket`/`cache` (both moved into `core/`; they only depended on `core` themselves) | 3e65ac9 |
| SI-10 | `extract_variant_from_asset` used a substring replacement cascade (now tokenized on `-`/`_`/`.` with `PLATFORM_TOKENS`; golden fixture `core/testdata/variant_golden.tsv` over all bucket assets; no new sibling-variant collisions vs the old parser) | 4087167 |
| CL-6 | Oversized functions without compute/render separation (`install_packages` → `resolve_inputs`/`plan_packages`/`install_plan_item`/`install_bucket_scripts` with a `Session`; `PackageInstaller::install` → `plan_launchers`/`remove_obsolete_commands`; `delete::run` → `match_installed`/`print_delete_plan`/`choose_variants`; `info` → `print_platforms`/`binary_status`; real-binary output identical to 934eede) | 9a5e7e4, 17a97ef, 41dcc85 |
| B-11 | `del` plan order and group label changed between runs (HashMap order; label was the first matched key) | cf8b107 |
| CL-9 | 13 functions still over clippy `too_many_lines` after CL-6 (split per file group; `cargo clippy -- -W clippy::too_many_lines` reports none; real-binary add/search/list/info/update/repair/bucket create/del/del self output identical to f5cb25e) | 35f91f2, c971601, ec23ae6, 1a8744a |
| LINT | Enforce clippy `too_many_lines` crate-wide (`#![warn]` in main.rs) | 8c0cea4 |
| B-12 | `list`/`info` command names in random HashMap order (`InstalledPackage::get_command_names` now sorts) | 506e4e5 |
| B-13 | `add -y` installed same-variant builds in two archive formats twice under one key (`add::dedupe_same_variant`) | a8a031b |
| B-14 | `del self` left the `wenget` and package launchers dangling in the bin dir (`delete::remove_launchers`) | 3e9c1da |
| B-9 | Local archive without platform keywords split payload and record across two app dirs | a92ed79 |
| S-10 | Bootstrap scripts verify `SHA256SUMS`; native Windows `install.ps1` verified the v3.9.0 release on 2026-09-29 | c46f16c |
| S-6 | Admin `init` and `del self` preserve system PATH `REG_EXPAND_SZ` and `%SystemRoot%` expansion | a155341 |
| S-8 + Q-7 | Detached self-update and `del self` verified from a spaced Program Files path on native Windows | bc1b7bd |
