# Backlog
Status: In progress

The one living record of open work. Rows move to Done with the commit that closed them and are
never deleted. Evidence is file + symbol, never a line number. `Verified` is the date the row was
last checked against the tree — not when it was opened.

## Open

| ID | Opened | Verified | Pri | Finding | Evidence | Effort | Acceptance |
|---|---|---|---|---|---|---|---|
| LK-1 | 2026-11-14 | 2026-11-14 | P3 | No cross-process lock on the wenget root: concurrent `add`/`update`/`repair` race on `apps/`, `bin/`, the cache, and `sweep_residue` can remove a running install's staging dir. | `core::store::InstalledStore::sweep_residue`; `installer::staging::StagedInstall` | M | Mutating commands take an advisory lock under the root; a second process waits or fails clearly; test covers two holders |
| TS-1 | 2026-11-14 | 2026-11-14 | P3 | Thin tests relative to size and risk: URL install loop, self-update replacement, `info`, `migrate`. Coverage is unmeasured. | `commands::add`, `commands::update::download_and_extract_self`, `commands::info`, `core::migrate` | M | Each has offline tests for its main path and one failure path; CI reports `cargo llvm-cov` |
| AD-1 | 2026-11-14 | 2026-12-27 | P3 | The direct-URL install loop nests deeply and cleans up by hand instead of `CleanupGuard` like the other download sites. Re-read 2026-12-27: the ordinary branches already remove the downloaded file, so only the restructuring is left. | `commands::add` URL loop | S | Loop split into a helper; the downloaded file is removed on every exit path |
| PL-15 | 2026-12-27 | 2026-12-27 | P3 | A zip that holds a macOS `.app` bundle is installed as loose executables: `add https://github.com/microsoft/FreeHand -v 0.2.0 -y` on macOS made 80 launchers (`CodeResources`, `METADATA`, `Current`, ...). `.app.tar.gz` is rejected by name, but a zip's name does not show the bundle. | `installer::extractor::find_executable_candidates`; `installer::package` `select_executables_multi` | M | The same command gives only the app's own command(s), or a clear "app bundle not supported" error |
| CI-1 | 2026-12-27 | 2026-12-27 | P3 | `cargo clippy --all-targets -- -D warnings` fails on Windows: `create_symlink` has an unused non-Unix placeholder. CI runs clippy on Linux only, so lint findings in `#[cfg(windows)]` code are never seen there. | `installer::symlink::create_symlink`; `.github/workflows/ci.yml` `clippy` job | S | The command passes on Windows; CI runs it there too, or the owner decides not to |
| TS-2 | 2026-12-27 | 2026-12-27 | P3 | `test_detect_editor` fails now and then on Windows: `test_detect_editor_with_env` sets `EDITOR` for the whole process while both run in parallel. Seen in 3 of 6 runs of the unit test binary. `test_single_stream_resumes_next_run` failed once in 9 runs on Linux (WSL), cause unknown. | `commands::config::tests`; `downloader::tests` | S | 20 runs in a row pass on Windows |

## Pending verification

| Item | Closed by | Verifies when | Fallback |
|---|---|---|---|
| IN-10 Workflow expression injection (`inputs.version`, `head_branch` interpolated into `run:`) and a missing `ref:` means `workflow_dispatch` can attach wrong-commit binaries to an old release. | 61ba1b6 | The next manual run of the release workflow builds the given tag in every job (the tag-triggered release v4.2.2 worked) | Fix the `ref:` expression |
| DL-2 bucket fetch failure swallowed as "All packages are up to date" (sandbox real-binary repro: 503 bucket → before `exit=0` "All packages are up to date", after `exit=1` "Could not check 1 package(s) for updates: foo"; cache kept its package) | 35c8087 | `wenget update` on ezpad with this build checks every bucket package and upgrades `oh-my-pi` past 18.12.6 | Reopen DL-2 with the ezpad output |
| Release workflow on `upload-artifact` v7, `download-artifact` v8 and `action-gh-release` v3; CI does not run it | the commit that replaces Dependabot PRs #17 to #20 | The next tag-triggered release publishes the notes, `SHA256SUMS` and all 13 binaries | Revert that commit and rerun the release |
| PL-16 in the bucket: the manifest workflow runs the latest released wenget, so single-file `.gz` assets appear only after a release | b50ccf1 | After the next release, `bucket/manifest.json` lists linux and macOS files of `blood-browser` | None needed: `add <repo URL>` already offers them |
| RW-1 the changed release workflow; CI does not run it. Checked locally: `actionlint`; all four gnu targets built in an `ubuntu:22.04` container need `GLIBC_2.34`; the check step refuses the published 4.3.0 file | 33d70f8 | The next tag-triggered release runs the `Test` jobs, passes the glibc step in the four gnu jobs, and its page names the musl files first | Fix the failing step and move the tag; nothing is published when a job fails |
| PL-11 in the bucket: the manifest workflow runs the latest released wenget | the commit "feat(add,bucket): offer Windows zips that name no separate OS word (PL-11)" | After the next release, `bucket/manifest.json` lists the x64, x86 and arm64 zips of `terminal` for Windows | None needed: `add <repo URL>` already offers them |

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
| PL-11 | Zip assets whose name has no separate OS word are never offered: `Microsoft.WindowsTerminal_*_x64.zip` (so `terminal` has no installable asset), `DBX_*_x64-portable.zip`. A zip without any Windows hint stays unknown on purpose: `fnm-arm64.zip` and `fastfetch-musl-amd64.zip` are for Linux. | the commit "feat(add,bucket): offer Windows zips that name no separate OS word (PL-11)" |
| PL-19 | A command name set by `rename` or `-c`, or the shorter name an older version gave, is lost on `update` when the executable's file name has the version in it (`mihomo-darwin-arm64-v1.19.36`): the old name is found by path or file name only. With several executables, `update -y` drops the command. | the commit "fix(update): keep the command name when the file name has a version (PL-19)" |
| LA-6 | With `custom_bin_path` on another drive than wenget's data, package launchers on Windows are broken: they join `%~dp0` with an absolute path. `init` handles this case for `wenget.cmd`. Checked 2026-12-27 with hand-written `.cmd` files, not yet with an installed package: `"%~dp0C:\..."` exits 1 with a path syntax error, the absolute path alone works. | the commit "fix(add): launchers work when the bin directory is on another drive (LA-6)" |
| IN-11 | `install.ps1` under `irm \| iex` leaves its functions (`Write-Warning` replaces the built-in one) and `$ErrorActionPreference = "Stop"` in the user's session. Reproduced 2026-12-27 in Windows PowerShell by running the script's definitions through `iex`. | the commit "fix(installer): install.ps1 leaves the PowerShell session unchanged (IN-11)" |
| RW-1 | Release workflow: gnu builds on `ubuntu-latest` asked for glibc 2.39, no test job before publishing, release text did not name the musl files. Correction: on Debian 12 the published 4.3.0 x86_64 gnu file does start; it prints a `GLIBC_2.39 not found` warning, because that symbol version is weak | 33d70f8 |
| DL-1 | An out-of-range `download_connections` (not 1-16) fails `Preferences::validate`, so every preference falls back to its default (also `preferred_platform`, `custom_bin_path`) with only a warning. | 8b84c1f |
| LA-1 | `repair` and `del self` do not recognize Python/PowerShell script launchers (wrapper files, not links), so leftover ones are never reported or removed. | 7d602f8 |
| LA-2 | Reinstalling a renamed local/URL script or file (`add x.py`, `rename x y`, `add x.py`) creates launcher `x` again and leaves `y` behind, tracked by no record. | 6b95e09 |
| LA-3 | `bucket add` and `bucket del` delete the whole manifest cache, so the last good copy of another bucket that is down is lost. | 4ea6533 |
| LA-4 | REASONED: bare `update` compares only the first installed variant of a repo, so if variants are at different versions (one failed to update) the older one can be reported up to date. | e1c03a6 |
| RP-1 | `repair` reports `apps/wenget`, where the installers put wenget itself, as an untracked app directory and suggests `wenget add wenget`. | 08f00f1 |
| PL-16 | Single-file `.gz` binaries (one gzipped executable, no tar) are classified unsupported, so a release that ships only those for a platform loses it: `context-dot-dev/blood-browser` v0.1.8 has linux x64/arm64 and macOS arm64 as `.gz` and lists only `windows-x86_64`. Deliberate since e1b4011, because the extractor cannot unpack them; the owner asked for a plan to support them (2026-12-27), not approved yet. The manifest workflow runs the latest released wenget, so the bucket changes only after a release; wenget 4.3.0 then sees the new entries but stops at `Unsupported archive format`. | b50ccf1 |
| PL-17 | Command names lose part of a hyphenated repo name when the file name has a platform word: `blood-browser-macos-arm64` gives `blood`, `kube-linter-darwin` gives `kube`. Simulated on the golden assets that are not archives (173 assets, 34 packages): keeping the repo name when the file name starts with it changes `kube-linter`, `nexus-terminal` and `youtube-tui` only; cutting at the first platform or version word instead doubles variant words (`fresh-gui-gui-setup`). | e65cee5 |
| PL-18 | On Unix a bare binary with a dotted version in its name fails with "Failed to find executable" (seen with a local `vertool-macos-arm64-v1.2.3`): the dot is read as an extension. Asset selection accepts such names. | 97ea396 |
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
