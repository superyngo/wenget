# Backlog
Status: In progress

The one living record of open work. Rows move to Done with the commit that closed them and are
never deleted. Evidence is file + symbol, never a line number. `Verified` is the date the row was
last checked against the tree — not when it was opened.

## Open

| ID | Opened | Verified | Pri | Finding | Evidence | Effort | Acceptance |
|---|---|---|---|---|---|---|---|
| RW-1 | 2026-12-25 | 2026-12-25 | P3 | Release workflow, behind `create-release-workflow` 1.4.0: the gnu builds run on `ubuntu-latest` and ask for glibc 2.39, so they do not start on Debian 12 or Ubuntu 22.04; the musl files do not have this limit; no test job before publishing | `.github/workflows/release.yml`; the published v4.3.0 x86_64 gnu binary asks for `GLIBC_2.39` (`readelf --version-info`), which Debian 12 (2.36) and Ubuntu 22.04 (2.35) lack; start failure seen with another tool built the same way | S | gnu legs name their image and check their glibc; the release text names the musl file first; publishing needs a test job |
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
| RP-1 | 2026-12-23 | 2026-12-23 | P3 | `repair` reports `apps/wenget`, where the installers put wenget itself, as an untracked app directory and suggests `wenget add wenget`. | `commands::repair::print_installed_findings` | S | `repair` after `install.sh` reports no issue |
| PL-15 | 2026-12-27 | 2026-12-27 | P3 | A zip that holds a macOS `.app` bundle is installed as loose executables: `add https://github.com/microsoft/FreeHand -v 0.2.0 -y` on macOS made 80 launchers (`CodeResources`, `METADATA`, `Current`, ...). `.app.tar.gz` is rejected by name, but a zip's name does not show the bundle. | `installer::extractor::find_executable_candidates`; `installer::package` `select_executables_multi` | M | The same command gives only the app's own command(s), or a clear "app bundle not supported" error |
| PL-16 | 2026-12-27 | 2026-12-27 | P3 | Single-file `.gz` binaries (one gzipped executable, no tar) are classified unsupported, so a release that ships only those for a platform loses it: `context-dot-dev/blood-browser` v0.1.8 has linux x64/arm64 and macOS arm64 as `.gz` and lists only `windows-x86_64`. Deliberate since e1b4011, because the extractor cannot unpack them; the owner asked for a plan to support them (2026-12-27), not approved yet. The manifest workflow runs the latest released wenget, so the bucket changes only after a release; wenget 4.3.0 then sees the new entries but stops at `Unsupported archive format`. | `core::platform::FileExtension::from_filename`; `installer::extractor::extract_archive` | S | If supported: `add https://github.com/context-dot-dev/blood-browser` on macOS arm64 installs a command that runs, and the golden diff shows no other change |
| PL-17 | 2026-12-27 | 2026-12-27 | P3 | Command names lose part of a hyphenated repo name when the file name has a platform word: `blood-browser-macos-arm64` gives `blood`, `kube-linter-darwin` gives `kube`. Simulated on the golden assets that are not archives (173 assets, 34 packages): keeping the repo name when the file name starts with it changes `kube-linter`, `nexus-terminal` and `youtube-tui` only; cutting at the first platform or version word instead doubles variant words (`fresh-gui-gui-setup`). | `installer::extractor::normalize_command_name`, called by `installer::package` | S | `add` of `blood-browser` gives the command `blood-browser`; an existing `kube` install keeps its name on `update` |
| PL-18 | 2026-12-27 | 2026-12-27 | P3 | On Unix a bare binary with a dotted version in its name fails with "Failed to find executable" (seen with a local `vertool-macos-arm64-v1.2.3`): the dot is read as an extension. Asset selection accepts such names. | `installer::extractor::could_be_executable`, `is_excluded_file` | S | The same file installs and runs; single-file `.gz` assets with a version in the name (`mihomo-darwin-amd64-v1.19.36.gz`) install too |

## Pending verification

| Item | Closed by | Verifies when | Fallback |
|---|---|---|---|
| IN-10 Workflow expression injection (`inputs.version`, `head_branch` interpolated into `run:`) and a missing `ref:` means `workflow_dispatch` can attach wrong-commit binaries to an old release. | 61ba1b6 | The next manual run of the release workflow builds the given tag in every job (the tag-triggered release v4.2.2 worked) | Fix the `ref:` expression |
| DL-2 bucket fetch failure swallowed as "All packages are up to date" (sandbox real-binary repro: 503 bucket → before `exit=0` "All packages are up to date", after `exit=1` "Could not check 1 package(s) for updates: foo"; cache kept its package) | 35c8087 | `wenget update` on ezpad with this build checks every bucket package and upgrades `oh-my-pi` past 18.12.6 | Reopen DL-2 with the ezpad output |
| Release workflow on `upload-artifact` v7, `download-artifact` v8 and `action-gh-release` v3; CI does not run it | the commit that replaces Dependabot PRs #17 to #20 | The next tag-triggered release publishes the notes, `SHA256SUMS` and all 13 binaries | Revert that commit and rerun the release |

## Awaiting external

| Item | Blocked on | Ready when |
|---|---|---|
| S-4 + SI-5 user PATH via registry, `del self` cleans system PATH | Windows account name containing `'` | `init`/`del self` verify PATH addition/removal on that account |

## Watching

| Item | Why not now | Trigger | Re-read |
|---|---|---|---|
| Real `~/.wenget` state after IM-5 test | State is consistent (fd 10.5.0 from bucket wenget, launcher `~/.local/bin/fd`), prior state unknown | User reports fd issues | 2026-09-23 |
| CI does not test on macOS (`.github/workflows/ci.yml`, `test` matrix); the release workflow still builds and publishes macOS binaries | Turned off by the owner; run 51889550173 failed because no macOS runner was assigned. Until then run `cargo test --all-targets` on a Mac before a release | The owner wants it back, or macOS runners are available again | 2026-12-27 |
| `chrono` unmaintained (RUSTSEC-2026-0543), direct dependency | Warning only, no vulnerability; replacing it is outside the audit fixing plan | Advisory escalates | 2026-12-23 |

## Done

Older rows: [BACKLOG-done.md](BACKLOG-done.md).

| ID | Finding | Closed by |
|---|---|---|
| BK-2 | A repository with only prereleases never enters the bucket: `/releases/latest` gives 404 and `bucket create` prints "no releases". Seen with `microsoft/FreeHand` (8 releases, all prereleases). `update` and `add <url>` without `-v` use the same endpoint. Any other fetch error also prints "no releases". Decided: prereleases stay out of the bucket and only the messages change. | the commit "fix(bucket): tell why a repository has no release" |
| DEP-3 | `number_prefix` unmaintained (RUSTSEC-2025-0119), pulled in by `indicatif` | 3a31547 |
| PL-14 | `add <name> -p` without a value only gives clap's usage error and does not list the platforms the package has. PL-13 did this for `-v` only; an unknown `-p` value already lists them. | 281e4e3 |
| PL-13 | `add <name> -v` without a value only gives clap's usage error, and an unknown version gives an HTTP 404 after a plan that shows the latest release's link. Neither lists the versions that can be installed. | f9b3624 |
| PL-12 | `add codex -y` installs every variant: 8 packages, and two more archives that hold only debug symbols fail, so the command exits 1. Seen with v4.2.2 on Linux aarch64. | dea9162 |
| BK-1 | The bucket lists `superyngo/wenfo` and `superyngo/bkp`, which are private: other users cannot download them, and the manifest workflow cannot refresh them. | f4d1021 |
| IN-9 | Release workflow over-grants `contents: write`/`actions: write` workflow-wide; several actions are tag- not SHA-pinned (residual of S-4). | 61ba1b6 |
| UN-1 | On Windows with a non-ASCII user name, `del self` reports success but deletes nothing: the cleanup script holds the path as UTF-8, which cmd reads in another code page. Reproduced on a CI runner (user `Zoë王`). The cleanup script of a self-update is written the same way, so `wenget.exe.old` stays until the next update (REASONED). | 7a72a30 |
| UN-2 | On Windows, `del self` leaves a minimized command window open: `start` runs a script with `cmd /K`. Reproduced on a CI runner. | 7a72a30 |
| IN-4 | `install.ps1` ignores wenget's exit code on install/uninstall, reporting success on failure. | 1f152e1 |
| IN-5 | `wenget.cmd` written by `install.ps1` corrupts to `?` characters under a non-ASCII user profile path. | 1f152e1 |
