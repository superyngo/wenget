# Changelog

All notable changes to wenget will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### 2026-12-30

- docs: update to repo-guides 5.13.0 (instructions v10: the pins name the pace the owner may set, `conduct.pace`; no new MUST; new SHOULD `docs.working-preferences`, `conduct.pace`)

### 2026-12-29

- docs: update to repo-guides 5.11.0 (version stamps only; no new MUST, no template hunk applies; new SHOULD `conduct.route-work`)
- docs: the three lessons sent on 2026-12-28 are absorbed by the skills; the file lock lesson also holds on macOS

### 2026-12-28

- docs: harvest three lessons into `docs/note/` (locks on a shared folder, launchers across drives) and move the scan point to `c4d82cc`
- docs: verified DL-2 on Windows with 4.4.0 (all 11 bucket packages checked, oh-my-pi 19.8.12 to 19.8.15 offered); drop it from Pending verification
- docs: the bucket manifest built with v4.4.0 verified PL-16 and PL-11; drop both from Pending verification
- docs: the v4.4.0 release run verified the RW-1 and Node 24 action changes; drop both from Pending verification

## [4.4.0] - 2026-12-28

### 2026-12-27

- ci: turn off the macOS test job for now: its runners are often not available; release builds for macOS stay
- fix(bucket): tell why a repository has no release: `bucket create` shows "only prereleases", "no releases" or "failed to fetch release", and its log gives the HTTP status (BK-2); open PL-15 (`.app` zips)
- chore(bucket): comment out `microsoft/FreeHand`: a desktop app that has only prereleases, so it never entered the manifest
- fix(repair): `repair` no longer reports `apps/wenget`, where the installers put wenget itself, as an untracked app (RP-1)
- fix(repair,delete): `repair` and `del self` also find leftover Python and PowerShell script launchers, which are files and not links (LA-1)
- fix(add): installing a renamed script or local file again keeps the new command name and leaves no second launcher; `-c NAME` still sets another name (LA-2)
- fix(add): a program with a version or platform after a dot in its file name (`tool-macos-arm64-v1.2.3`) installs on Linux and macOS; before, it failed with "Failed to find executable" (PL-18)
- fix(add): the command of a single binary keeps the whole package name (`blood-browser-macos-arm64` gives `blood-browser`, not `blood`); on `update` an installed command keeps its name while the file name stays the same (PL-17)
- feat(add,bucket): single programs published as `.gz` without tar (`tool-linux-amd64.gz`) are offered and installed; the bucket lists them once a release with this change builds the manifest, and wenget 4.3.0 or older cannot install those entries (PL-16)
- fix(config): a `download_connections` outside 1-16 resets only itself; before, `preferred_platform` was lost too (DL-1)
- fix(bucket): `bucket add` and `bucket del` keep the last good copy of a bucket that is down; a copy from another URL under the same name is not used (LA-3)
- fix(update): bare `update` compares the oldest installed variant of a package, so one that failed to update earlier is no longer hidden by the others (LA-4)
- docs: close LA-1 to LA-4, RP-1, PL-16 to PL-18 and DL-1; open PL-19 (command name lost on `update` when the file name has a version)
- ci(release): publish only after the tests pass on Linux and Windows; build the gnu files on `ubuntu-22.04` and fail if one needs a glibc newer than 2.35 (4.3.0 asked for 2.39); the release text names the musl files first (RW-1)
- docs: close RW-1 in the backlog and add its release check to Pending verification
- fix(installer): `install.ps1` under `irm | iex` no longer leaves its functions, its variables and `$ErrorActionPreference = "Stop"` in the user's session; before, the built-in `Write-Warning` stayed replaced (IN-11)
- fix(add): on Windows with `custom_bin_path` on another drive, package and script launchers use an absolute path and run; before, they failed with a path syntax error. `update` and `del` recognize them. Existing ones are repaired by the next `update` or reinstall (LA-6)
- fix(update): a command name set by `rename` or `-c`, or given by an older version, stays on `update` when the executable's file name has the version in it (`mihomo-darwin-arm64-v1.19.36`); with several executables, `update -y` no longer drops such a command (PL-19)
- feat(add,bucket): a `.zip` with an architecture and a Windows hint in its name (`Microsoft.WindowsTerminal_*_x64.zip`, `DBX_*_x64-portable.zip`) is offered on Windows; the bucket lists them once a release with this change builds the manifest. `fnm-arm64.zip` has no hint and stays out (PL-11)
- fix(add): files of a macOS app bundle (`X.app/Contents/`) in an archive get no launcher; an archive that holds nothing else fails with "app bundles are not supported". Before, FreeHand v0.2.0 made 80 launchers. In the bucket this concerns only the macOS zips of `waveterm` and `opencode::desktop`, which are desktop apps (PL-15)
- test: offline tests for installing from URLs, replacing wenget by `update`, `info` for a local install and the migration of old package records (TS-1)
- ci: a `coverage` job reports line coverage per file with `cargo llvm-cov`; it has no threshold (TS-1)
- refactor(add): installing from a URL is one helper per URL, with `CleanupGuard` for the downloaded file; what it does and prints stays the same (AD-1)
- feat: `add`, `update`, `del`, `rename`, `repair`, `init` and the `bucket` commands that change something lock the wenget root; a second one says so and waits. Before, `repair` could remove the files of an `add` that was still running. `list`, `info`, `search` and `config` never wait (LK-1)
- ci: clippy also runs on Windows, so `#[cfg(windows)]` code is linted; the unused Windows placeholder of `create_symlink` that made it fail is gone (CI-1)
- test: the two `detect_editor` tests are one, as both used the process-wide `EDITOR` and failed at random on Windows; open TS-3 (a downloader test that rarely fails on Linux) (TS-2)
- fix(downloader): the lock on a `.part` file is released explicitly; on Linux and macOS a child process being started could keep it for a moment, so the next download of the file was refused and a test failed at random (TS-3)

### 2026-12-26

- docs: update to repo-guides 5.7.1 (version stamps only; `docs.rewrite-compare` and `docs.adapted-source` apply to later changes)
- docs: update to repo-guides 5.6.1 (instructions v9): facts about the host or another repo are found through the host index
- docs: a session start reads the three most recent changelog days, not the whole file (`CONTEXT.md` §Reading order)

### 2026-12-25

- docs: the six lessons are absorbed by the skills repo; open RW-1 (glibc of the gnu builds, tests before publishing)
- docs: update to repo-guides 5.4.0 (instructions v8: `conduct.approve-change` exempts records `conduct.record-now` requires; no new MUST, no skipped hunks); `docs.backlog-archive`: 129 older Done rows moved verbatim to `docs/plan/BACKLOG-done.md`
- docs: add `docs/note/` with six lessons harvested from `2026-11-25..50d0d4f` and the harvest scan point; `CONTEXT.md` lists the folder

### 2026-12-24

- build(deps): update `indicatif` to 0.18, `console` to 0.16, `toml` to 1.2, `dirs` to 7 and `sevenz-rust2` to 0.25, which rejects more malformed 7z archives instead of panicking; the unmaintained `number_prefix` is gone
- ci: update `checkout` to v7, `upload-artifact` to v7, `download-artifact` to v8 and `action-gh-release` to v3, which run on Node 24
- docs: AGENTS — sandbox `WENGET_ROOT` moves from `/tmp` to the repo's `docs/tmp/<agent>-scratch/`, off the small system disk

## [4.3.0] - 2026-12-24

### 2026-12-24

- feat(add): `add <name> -p` without a value lists the platforms the package can be installed for; with `-v <version>`, those of that version (PL-14)
- docs: close PL-14

### 2026-12-23

- docs: close the 2026-12-19 audit and its plan after the v4.2.2 release; open PL-12 and BK-1
- chore: drop `wenfo` and `bkp` from the bucket; their repositories are private, so nobody else could install them (BK-1)
- docs: close BK-1 and record the PL-12 diagnosis
- fix(add): `add -y` installs only a package's main program when it has one, and says how many variants it skipped; before, `add codex -y` installed 8 programs and failed on 2 more. To get the others, name them (`codex::app-server`) (PL-12)
- docs: close PL-12; open PL-13 (list versions for `add -v`)
- feat(add): `add <name> -v` without a value lists the latest versions, and an unknown version lists them too instead of showing a plan with another version's link; `-v` also works for a GitHub URL with only prereleases (PL-13)
- docs: close PL-13

## [4.2.2] - 2026-12-23

### 2026-12-23

- docs: close UN-1 and UN-2 in `BACKLOG.md`
- fix(delete,update): on Windows, `del self` removes wenget under a non-ASCII user name and leaves no command window open; the cleanup after a self-update uses the same script (UN-1, UN-2)
- docs: close phase 5 of the audit fixes in `BACKLOG.md`; open UN-1, UN-2, LA-6, IN-11 and RP-1
- ci: only the release job can write to the repository, actions are pinned by commit, and a manual release run builds the tag it releases (audit IN-9, IN-10)
- fix(install.ps1,init): a failed `init` or `del self` is reported, `wenget.cmd` works under a non-ASCII user name, and an error no longer closes the PowerShell window (audit IN-4, IN-5, IN-6)
- fix(repair): `repair --force` no longer removes the `wenget` command itself after an install with `install.sh`
- fix(config): a broken `config.toml` no longer drops `custom_bin_path`, as long as that line itself is valid; `add`, `repair` and `del` keep using that directory (LA-5)
- docs: close phase 4 of the audit fixes (CM-3, CM-10, CM-14, PL-7 to PL-10, IN-7, IN-8) in `BACKLOG.md`, open LA-5
- fix(update,del,bucket): `update`, `del` and `bucket del` exit with an error for a name that does not exist, after handling the others; `bucket add` succeeds when the same bucket is already there and fails when the name is taken by another URL; a failed `del` is an error (audit CM-14)
- fix(list,info,add,update,del): versions are shown without the release tag prefix (`v0.179.0`, not `vrust-v0.179.0`); `info` also shows the full tag, which `add -v` needs (audit PL-9)
- fix(script): an interpreter counts as available only if it really runs, and Python launchers use the command that works (`python3` or `python`) (audit IN-8)
- fix(add): `add -v` without access to GitHub changes only the release tag and file name in the link, not the owner or repo name (audit IN-7)
- fix(del,repair): `del` also removes leftovers of interrupted updates, so `repair` cannot bring a deleted package back; restores and duplicate records always pick the same copy (audit PL-7, PL-10)
- fix(add,update,info): a rate limit or server error is shown as such; only a real 404 is reported as "not found" (audit CM-10, PL-8)
- fix(config): a `config.toml` that cannot be parsed gives a warning and default settings instead of stopping every command, including `config` and `repair` (audit CM-3)
- docs: the audit fixes ship in one release at the end (decision D changed)
- docs: close phase 3 of the audit fixes (PL-1 to PL-6, CM-15) in `BACKLOG.md`, open PL-11
- fix(platform): Apple TV, watch and Vision builds are no longer offered on Linux (audit PL-2)
- fix(update): an installed variant that is no longer published only gives a warning, with the command to remove it, instead of failing every `update`
- fix(bucket): `bucket create` writes entries in a fixed order and keeps the timestamp when nothing changed, so a regenerated manifest only shows real changes (audit CM-15)
- fix(platform,add): on glibc Linux `add codex` offers codex itself instead of a side tool, and an existing wrong install is corrected by its next update (audit PL-1)
- fix(platform): programs with `src` or `source` in their name, such as `src-cli`, can be installed (audit PL-6)
- fix(platform): Python wheels, flatpaks, snaps, `.bundle`, `.zsync` and other unknown formats are no longer installed as programs (audit PL-3)
- fix(platform): `win64`, `ia32`, `x86-64` and similar names select the right architecture; a Windows or Linux asset that names none is no longer installed on other CPUs without asking (audit PL-4)
- fix(platform): assets named `macosx` are filed as macOS, not Linux (audit PL-5)
- fix(platform): Android, iOS, OpenBSD, NetBSD, Solaris, illumos, OmniOS and Haiku builds are no longer offered or installed on Linux (audit PL-2)
- test: golden fixture of the platforms every bucket asset is filed under
- fix(bucket): `bucket refresh` exits with an error when a bucket could not be fetched
- docs: close phase 2 of the audit fixes (CM-1, CM-4, CM-5, CM-6, CM-9, CM-11, CM-12, CM-13) in `BACKLOG.md`, open LA-3 and LA-4
- fix(update,bucket): `update` no longer fails forever after a bucket or package is removed; `bucket refresh` reports buckets it could not fetch; an unreachable bucket no longer makes every command refetch all buckets, it is retried on its own after an hour (audit CM-6, CM-11, CM-12, CM-13)
- fix(update): `update <name>` no longer installs an older release over a newer direct-URL install (audit CM-5)
- fix(update,add): an installed package is only updated from where it came from, so a bucket package of the same name no longer replaces or downgrades it; a name listed by several buckets installs once, from the first one (audit CM-1, CM-9)
- fix(update): new releases behind tags such as `jq-1.8.2`, `RELEASE_7_5` or `0.6.0-beta` are detected; `1.0.0-rc.1` updates to `1.0.0` (audit CM-4)
- docs: close D-2 and phase 1 of the audit fixes (IN-1, IN-2, IN-3, CM-2, CM-7, CM-8) in `BACKLOG.md`, open LA-1 and LA-2; README describes command-name conflicts
- fix(add): `add <bucket script> -c NAME` keeps files and record under the script's own name, so `del <script>` removes everything; scripts installed with `-c` by older versions are cleaned up by `del NAME` (audit CM-7)
- fix(rename): `rename X X`, or renaming to another command of the same package, is refused instead of deleting the launcher; `wenget` is reserved (audit CM-8)
- fix(init): first-time `init` no longer deletes the wenget binary when it already sits in the bin directory (README Method 3), nor another program of that name (audit CM-2)
- fix(delete,update): launchers whose target is already gone are now removed, and `del` no longer removes a launcher that belongs to another package or a file of yours under the same name (audit IN-3)
- fix(install): launchers no longer overwrite files wenget did not create, or write through a symlink into its target; the install stops first and suggests `-c NAME`. Local, URL and script installs use `name-1` when another package already owns the command, as bucket installs do (audit IN-1, IN-2)
- build(deps): update `serde_json` to 1.0.157 and `url` to 2.5.9 for four RustSec advisories (RUSTSEC-2026-0649, -0650, -0659, -0592), and replace the yanked `serde` 1.0.229 and `pin-project-lite` 0.2.17 (audit D-2)
- docs: plan the 2026-12-19 audit fixes (`docs/plan/2026-12-21-audit-fixes.md`) and correct that audit: totals are 6 High, 16 Medium, 14 Low (36), and eight findings carried a wrong or incomplete statement or fix

### 2026-12-19

- docs: full codebase audit of v4.2.1, targeting modules the 2026-11-13 audit missed (`core/platform.rs` scoring, `core/store.rs`, `core/registry.rs`, `commands/{add,rename,bucket,init,info,list,search,update,config}.rs`, `installer/script.rs`, `install.sh`, `install.ps1`) plus a lighter re-check elsewhere — 6 High, 16 Medium, 14 Low; opened in `BACKLOG.md` as D-2, IN-1..IN-10, PL-1..PL-10, CM-1..CM-15 (`docs/audit/2026-12-19-full-codebase-audit.md`)

### 2026-12-17

- docs: re-pin to repo-guides 5.2.0 (5.1.2 nest-only, 5.1.3 work-only, 5.2.0 new SHOULDs conduct.sync-on-touch/conduct.backup-ledger — none apply here, no new MUST, no template change)

### 2026-12-16

- docs: re-pin to repo-guides 5.1.1 (5.1.0 new SHOULDs docs.backlog-archive/docs.changelog-window/docs.summary-line; 5.1.1 procedure wording fix): no new MUST, instructions stays v7; thresholds: no BACKLOG, releases cut so changelog-window n/a

### 2026-12-11

- docs: re-pin to repo-guides 5.0.0 (instructions v7; 5.0.0 changes only the work profile): CONTEXT gains `VCS: git`. Skipped instructions v7 hunks: H1 (work MUST rules in the precedence line), H2/H3 (`VCS: none` readings)

### 2026-12-10

- docs: adopt repo-guides 4.0.0, replacing the frozen repo-docs: `Guide: repo-guides 4.0.0` above
  `Profile: dev` in `CONTEXT.md`; `AGENTS.md` rewritten as an index (instructions template v6)
  with every MUST conduct rule of the dev profile pinned; build/test/lint commands and the GitHub
  rate-limit note moved to `docs/reference/development.md`, the code style guidelines to
  `docs/reference/code-style.md`, and the release workflow with its `docs/tmp/` sweep to
  `docs/reference/releasing.md`, each indexed in `docs/reference/README.md`; the `docs/memo/` rule
  and the sandboxed manual-run rule (`WENGET_ROOT`) stay as This-repo lines; no `Overrides:` line,
  no new ADR; `CONTEXT.md` points its `docs/tmp/` row at the runbook and lists the new reference
  files; `CLAUDE.md` stays the single line `@AGENTS.md`

### 2026-12-09

- docs: agent instruction file is `AGENTS.md`; `CLAUDE.md` is the single line `@AGENTS.md` (repo-guides `docs.instruction-file`, wensdev T11)

### 2026-11-20

- docs: repo-docs wave B — AGENTS.md behavior notes moved to `docs/reference/ARCHITECTURE.md`;
  scratch-only repro fixtures committed beside their records (`docs/debug/2026-11-18-windows-update-hang/`,
  `docs/audit/2026-11-13-full-codebase-audit/`) with path repair; BACKLOG `Closed by` cells carry
  commit hashes.

### 2026-11-19

- docs: align with repo-docs rules — `Profile: dev` in `CONTEXT.md`; the 2026-11-18 debug
  record's `Status: In progress` moved to line 2 with its explanation as a paragraph below; the
  resolved 2026-11-13 audit moved from "In progress" to "Landed" in `docs/audit/README.md`; the
  debug index entry shows its status.

## [4.2.1] - 2026-11-18

### 2026-11-18

- fix(update): a bucket that fails to fetch keeps its last good packages in the manifest cache
  (the cache is marked expired so the next command retries); `wenget update` exits non-zero and
  names packages it could not check instead of printing "All packages are up to date"; metadata
  GETs (`HttpClient::get_text`/`get_json`) retry a 5xx or non-rate-limit 429 twice (1 s, 2 s).
  Direct-URL installs (version `local`) with no update source are still skipped silently (DL-2).
- debug(update): a transient HTTP 503 from one `raw.githubusercontent.com` edge made the bucket
  fetch fail; the rebuilt manifest cache dropped the bucket, `update` skipped every bucket package
  and still printed "All packages are up to date" (exit 0). The first-suspected segmented-download
  hang was refuted (the `.part` is preallocated to full size). Tracked as BACKLOG DL-2
  ([debug/2026-11-18-windows-update-hang.md](docs/debug/2026-11-18-windows-update-hang.md)).

## [4.2.0] - 2026-11-14

### 2026-11-14

- docs: add `docs/memo/` (the human's free space, not canonical, agent-edited only on request) and a release-time `docs/tmp/` sweep (`AGENTS.md` release step 8: triage, report, approve, archive or trash); `CONTEXT.md` lists both.

- fix(add): a direct-URL file name is sanitized and an empty one rejected, so it cannot leave the downloads dir.
- fix(update self): a failed self-update download keeps its `.part` so rerunning resumes it.
- chore: declare `rust-version = "1.93"` (highest dependency requirement, `sevenz-rust2`).
- docs(audit): 2026-11-13 audit resolved; LK-1, TS-1, AD-1 opened in the backlog.

- fix(platform): `.zst`, `.tar.zst`, plain `.tar`, single-file `.gz`/`.xz`/`.bz2` and similar assets wenget cannot extract are classified unsupported instead of being offered as "uncompressed binaries"; the extractor matches formats case-insensitively and reports unsupported ones clearly.

- feat(checksum): use GitHub's per-asset `sha256:` digest from the releases API as the expected checksum, avoiding the checksum-file probes.
- fix(http): the `GITHUB_TOKEN` is sent only to GitHub hosts and loopback, not to a redirected `WENGET_GITHUB_API` or bucket source URL.

- chore(deps): `cargo update` plus `zip` 9 clears all 14 RustSec vulnerabilities; CI gains a `cargo audit` job and Dependabot (cargo, actions).
- ci(release): pin `cross` to v0.2.5 and the third-party release/winget actions to commit SHAs (`action-gh-release` v1 → v2.6.2).

- fix(checksum): a checksum probe answered 403/429/5xx is a lookup failure (aborts unless `--skip-checksum`), no longer "No checksum published"; only 404/410 mean not published.
- fix(repair): `repair` restores `apps/X.old-<ts>` to `X` when the install is missing (interrupted swap) instead of deleting the only copy.
- fix(prompt): `confirm` treats closed stdin (EOF) as "no", so `repair </dev/null` no longer deletes.
- fix(downloader): a segmented resume record without its `.part` data is discarded instead of reporting a finished download.
- fix(del self): the Unix uninstall script is created exclusively (0700, per-process name) and quotes paths with single quotes.

## [4.1.0] - 2026-10-01

### 2026-10-01

- docs: translate the remaining Chinese docs to English: `RESOURCE_FILTERING_RULES.md` (section
  numbers unchanged), the downloader resume / segmented plan, and one line of the archived
  `changelog/v0.x.md`. Only the language changed; the content is the same.
- docs: audit every doc against the code after the downloader work
  (`docs/audit/2026-10-01-documentation-audit.md`). The README examples now use packages in the
  default bucket, multi-package installs are described as continuing past a failed package, and
  resumable and segmented downloads are listed under Features and How It Works. Also fixed: the
  stale `FallbackType` note in the filtering rules, the archived changelog range, and the
  downloader plan's `Status:` line. Opened backlog DL-1 (an invalid `download_connections` resets
  every preference).
- feat(downloader): interrupted downloads resume across runs. A failed or Ctrl-C'd download keeps
  `<file>.part` and a `<file>.part.json` record (URL, validator, size, completed segments);
  running the same command again continues where it stopped when the remote file is unchanged.
  The `.part` file is locked so two wenget processes cannot write it at once, and leftovers older
  than 7 days are deleted. Self-update still starts over (its scratch directory is removed).
- feat(downloader): segmented multi-connection downloads. Files of 16 MiB or more on servers that
  honour `Range` are fetched as 8 MiB segments over `download_connections` parallel connections
  (new `config.toml` key, 1-16, default 4; `1` disables it). Servers without range support,
  small files, or a file that changes mid-download fall back to one stream; the probe response is
  reused, so small files cost no extra request.
- feat(downloader): downloads stream into `<file>.part` and are renamed only after the byte count
  matches. Dropped connections, stalls, 5xx and 429 are retried (1 s/2 s/4 s backoff) and resume
  with `Range` + `If-Range` from where they stopped; a server that ignores the range or a changed
  file restarts from 0. Gives up after 3 consecutive attempts without progress. The shared HTTP
  client's 30 s stall timeout is now explicit and documented.

## [4.0.0] - 2026-09-29

### 2026-09-29

- test(windows): native Windows smoke checks verified system PATH type preservation, self-update
  and `del self` from a spaced Program Files path, script shim recreation through `repair -f`, and
  `install.ps1` SHA256SUMS verification against v3.9.0. S-4/SI-5's apostrophe-account check remains
  tracked in `docs/plan/BACKLOG.md`.
- docs(agents): prompt audit of the agent instruction files. The AGENTS.md release steps now state
  each gate once, in plain wording with its reason, and drop the duplicated "Important Notes"
  block. Every command and gate is unchanged. The audit is recorded in
  `docs/audit/2026-09-29-prompt-audit.md`.

### 2026-09-24

- fix(delete): `del self` removes the launchers in the bin directory that point into the wenget
  root (package launchers and the `wenget` launcher) before deleting the root, and honours
  `custom_bin_path`. Other files in the bin directory are left alone. Closes B-14.
- docs: documentation audit fixes. README: `bucket refresh` (not `update`) refreshes package
  metadata, `info <name>` costs 1 API call, `del -f` / `repair -f` / `del self` described as they
  behave, Windows system `bin\` holds `.cmd` shims, `path.json` and `RUST_LOG` documented, the
  v0.3.0 migration notice removed. `bucket/README.md` drops the removed binary and release
  trigger. AGENTS.md release steps commit the version bump before tagging and run `cargo test`.
  CHANGELOG: `3.2.0` placed above `3.1.0`, compare links sorted, `[Unreleased]` link added.
  Reference: `RESOURCE_FILTERING_RULES.md` describes the token-based variant extraction and the
  filter / dedupe / select step between platform matching and extraction; the glossary gains
  Format score, Staged swap and Script. Audit record: `docs/audit/2026-09-24-documentation-audit.md`.
- fix(add): when a release ships the same build in several archive formats (fastfetch: `.tar.gz`
  and `.zip`), `add -y` installs one (preferred format) instead of installing twice under the same
  name, and the interactive picker lists it once.
- fix(list): a package's command names are shown sorted in `list`, `info`, `rename` and the `add`
  summary instead of in random order per run.
- build: `src/main.rs` enables `clippy::too_many_lines`, so CI (clippy `-D warnings`) rejects any
  new function over 100 lines.
- refactor: the 13 remaining functions over 100 lines (clippy `too_many_lines`) are split into
  phase helpers: `add` (`install_scripts`, `plan_packages`, `install_plan_item`), `update` (`run`,
  `find_upgradeable`, `upgrade_self_with_provider`), `installer` (`install`, `select_executables`,
  `find_executable_candidates`), `del self`, `bucket create`, `repair` and `search`. Real-binary
  output is unchanged (CL-9).
- fix(add): when the GitHub API lookup fails and the bucket's cached download links are used,
  `add`/`update` now say so ("⚠ Using cached download links (GitHub API unavailable)") and no longer
  write the stale package back into the cache. Before 158afd5 this fallback was silent.
- fix(delete): `del` lists and deletes matches in a stable sorted order and labels each group
  with its repo (`regclient`), instead of a random variant key (`regclient::regbot`) that changed
  between runs (B-11).
- fix(add): the upgrade plan preview (`add`/`update`) now prints only the binary URL matching the
  previously installed asset (variant-filtered), instead of every release asset for the platform.
  A repo that ships many components per platform (e.g. `codex`: `codex`, `codex-app-server`,
  `codex-npm-darwin-arm64`, ...) no longer floods the upgrade line for one package with every
  other component's download URL; the new-install preview still lists all variants so `add` users
  can see what they're choosing between.

### 2026-09-23

- refactor(delete, info): `delete::run` split into `match_installed`, `print_delete_plan` and
  `choose_variants`; the platform list of `info` moved to `print_platforms` with a pure
  `binary_status` helper. Output is unchanged (CL-6).
- refactor(installer): command-name planning and obsolete-launcher cleanup moved out of
  `PackageInstaller::install` into `plan_launchers` and `remove_obsolete_commands` (CL-6).
- refactor(add): `install_packages` (~650 lines) split into phases: `resolve_inputs`,
  `plan_packages`, `print_script_plan`, `install_plan_item`, `install_bucket_scripts`, with a
  shared `Session` for platform matching. Output is unchanged (CL-6).
- refactor(manifest): `extract_variant_from_asset` is now a token parser instead of a substring
  replacement cascade: platform words no longer eat parts of other words (`winget`, `denort`),
  platform words match case-insensitively (`Linux`, `Darwin`), and extensions like `.tar.zst` no
  longer leak into names. Some variant names change (e.g. `codex::apple` → `codex`). Packages
  installed under an old variant name may need a reinstall to update. Golden test covers all 1178
  bucket assets (SI-10).
- refactor(core): `bucket` and `cache` modules moved under `core/`, so `core::config` no longer
  depends upward on root-level modules (A-7).
- refactor(core): interpreter probing moved from `core/manifest.rs` to `installer::script`
  (`is_interpreter_available`, `installable_script`); legacy `InstalledSet::migrate` moved to
  `core/migrate.rs`, so the manifest data definitions no longer spawn processes or touch disk (A-6).
- fix(delete): `del self` now removes only the PATH entries `wenget init` actually added, recorded
  in `~/.wenget/path.json` (shell rc block or Windows registry entry). It no longer removes the
  default bin dir when `custom_bin_path` is set, and no longer strips user-owned lines that mention
  the bin dir. Installs initialized by older versions have no record, so PATH is left untouched with
  a hint to remove it manually (B-6).
- fix(checksum): a checksum lookup that fails on the network now aborts the install instead of
  proceeding unverified; `add`/`update --skip-checksum` installs anyway (a mismatch still always
  aborts). A manifest `PlatformBinary.checksum` (`<hex>` or `sha256:<hex>`) is now verified and takes
  precedence over probing release checksum files (S-5).
- refactor(installer): one `installer::create_launcher` replaces the per-platform symlink/shim
  `cfg` switches in install, local install, rename and repair (SI-6).
- refactor(manifest): the deprecated `parent_package` field is gone from `InstalledPackage`; legacy
  `installed.json` migration reads it from the raw JSON, and new records no longer write it (CL-5).
- refactor(manifest): `InstalledPackage::meta_version` is now `schema_version` in code (the on-disk
  key stays `meta_version` for older builds); the `get_or_create_installed` alias is removed (CL-3).
- fix(launcher): Unix script wrappers single-quote the script path (no `$`/backtick expansion);
  Windows `.cmd` shims only double `%` inside the quoted path, and package shims now escape it too.
  The old `^` escapes were kept literally inside quotes and broke such paths (S-7).
- fix(repair): a corrupt `buckets.json` is never reset without a backup; if the backup fails,
  `repair` stops with an error and normal commands warn and leave the file untouched (Q-9).
- fix(download): downloads are saved under the sanitized release asset name instead of the last
  URL path segment (IM-15).
- fix(update): self-update picks the new wenget executable with on-disk permission and magic-byte
  checks, like package installs (IM-11).
- perf(platform): asset names are lowercased once per asset and the arch/exclude keyword tables
  are `const` slices (OP-4).
- perf(extractor): executable candidates are opened once; permission, magic bytes and shebang
  come from one handle and one 128-byte read (OP-5).
- perf(repair): `repair` scans `apps/` once (`InstalledStore::load_scanned`) instead of three times;
  `duplicate_keys` now works on that scan (OP-3).
- fix(list): `list --all` sorts scripts by name, so their order no longer changes between runs.
- perf(list): `list --all` borrows packages from the cache instead of cloning it; removed the
  now-unused `Config::get_packages_from_cache` and `ManifestCache::{to_source_manifest,get_packages,get_scripts}` (P-3).
- fix(variant): asset names containing `x86_64` no longer yield bogus variants (confy on
  windows-x86_64 gave `desktop-64`/`64`; now `desktop`/none). Installs recorded under the old names
  need a reinstall.
- fix(info): `wenget info` exits non-zero when any requested name is not found (it still prints the
  names that were found).
- perf(update): `update` hands its loaded Installed set and synced cache to the install step, and
  `add` reuses its in-memory cache when recording new versions, so neither is re-read from disk (OP-2).
- refactor: remove dead code previously hidden by `#[allow(dead_code)]`; the remaining allows are
  scoped to the platform or test build that needs them (SI-7).
- refactor(http): one process-wide `reqwest` client shared by `HttpClient`, downloads, and checksum
  probes, with per-request timeouts; checksum probes now send the `wenget/<version>` User-Agent (SI-12).
- test: cover `init`, `bucket`, `info`, and `list` with unit tests and offline end-to-end tests
  in `tests/cli.rs` (T-6).
- refactor(add): `install_package` becomes `installer::package::PackageInstaller::install`, taking
  an `InstallRequest`; executable selection is its own method with scripted-UI tests (CL-8, 3/3).
- refactor(add): the install flow asks and reports through an `InstallUi` trait
  (`utils::prompt::TerminalUi` in the terminal), so its prompts can be scripted in tests (CL-8, 2/3).
- refactor(add): release selection and binary filtering move to headless
  `installer::package` (`target_package`, `filter_binaries`); the release is chosen once during
  planning instead of twice, so install time no longer re-queries the GitHub API (CL-8, 1/3).
- test(update): end-to-end `update` tests against a local HTTP fixture (bucket + GitHub API), with
  the API base overridable via the `WENGET_GITHUB_API` test hook (T-3).
- refactor(add): `install_packages`/`install_package` take `&InstallOptions` instead of positional
  flags, and the unused `_parent_package` argument is gone (CL-1; Installer split tracked as CL-8).
- refactor(paths): resolve `~/.local/bin` when `WenPaths` is built, removing the `expect` in
  `bin_dir()` (Q-6; the panic was unreachable, no behavior change).
- test: add `tests/lifecycle.rs`, offline end-to-end tests that run the real binary in a
  `WENGET_ROOT` sandbox (script and archive install, rename, repair, failed install, reinstall,
  delete); `assert_cmd` dev-dependency (T-2; T-3 narrowed to `update`).
- fix(staging): remove the empty `apps/.staging/` root after an install commits or aborts (B-10).
- fix(add): local archives strip their extension when naming the app, and the record is keyed by the app dir, so `repair`/`del` see one package (B-9).
- fix(delete): `del self` under `WENGET_ROOT` keeps an executable that lives outside the root (B-8).
- fix(init): with `WENGET_ROOT` set, `init` no longer edits the real shell rc files or registry
  PATH (prints the PATH line instead), and `del self` no longer strips PATH entries (B-7).
- docs(backlog): close 20 rows from waves A–D (Windows fixes S-4/S-6/S-8/SI-5/S-10 sit in
  Pending verification until tested on real Windows); open B-7 (`init` edits real rc files under
  `WENGET_ROOT`). CI workflow re-enabled on GitHub.
- chore(deps): `zip` 0.6 → 8.6 (deflate, bzip2, zstd), `bzip2` 0.5 → 0.6 (one copy in the tree),
  and the unmaintained `is_elevated` replaced by a `windows-sys` token check (M-5).
- test(extractor): zip extraction (contents, exec bit, `../` rejection) and corrupt/truncated
  zip, tar.gz, tar.xz, tar.bz2 and 7z archives are covered; zip paths use `/` on Windows (T-5).
- test(delete): variant grouping moved into `group_delete_candidates`; tests call it instead of a
  copied loop (T-4).
- refactor(add): one `BatchReport` replaces five hand-rolled success/failure tallies and summary
  blocks; failed packages are now always named in the summary (SI-11).
- refactor: `bucket` subcommands consume the clap `BucketCommands` enum directly (SI-8); one
  `first_free` helper replaces three numeric-suffix loops (SI-9); `init` reuses
  `installer::create_symlink` (SI-4).
- ci: stop committing the 4.5 MB `bucket/wenget` binary on every release; `update-manifest.yml`
  now downloads the latest release asset and checks it against `SHA256SUMS` (M-2). Existing
  history is not rewritten.
- feat(install): `install.sh` and `install.ps1` verify the downloaded release asset against the
  release's `SHA256SUMS` and abort on mismatch; `install.ps1` downloads to a temp file first
  (S-10).
- feat(add): downloads over plain `http://` print a warning (S-9; the cheap "warn" variant, not a
  hard reject).
- fix(update): `wenget update self` no longer warns "'self' is not installed"; it says wenget is
  checked on every update (B-4).
- fix: legacy record migration writes `/`-separated executable keys on Windows too.
- feat(repair): `repair` offers to recreate missing launchers from the package record (`--force`
  recreates them without prompting); a directory blocking the path is reported, never removed
  (IM-12).
- fix(update): updating a bucket script keeps the command name set by `wenget rename` instead of
  recreating the original launcher and leaving the renamed one stale (B-2).
- fix(add): package name patterns use `glob::Pattern` like `del`, so `?` and `[...]` work
  (`add 'f[d]'`) (SI-3).
- fix: 7z extraction records `/`-separated paths on Windows like tar/zip; tests fixed for Windows
  paths; code updated for the latest clippy lints (CI green on all platforms).
- fix(add,update): downloaded archives and the self-update scratch directory are removed on every
  error path, not only after success (IM-9).
- fix(update): the GitHub API update path and self-update only offer strictly newer numeric
  versions, matching the cache path; they no longer offer downgrades (IM-8).
- fix(windows): user PATH is edited in the registry instead of generated PowerShell source, so
  usernames containing `'` work and entries match exactly; PATH changes are broadcast
  (`WM_SETTINGCHANGE`); `del self` also removes the system PATH entry for system installs
  (S-4, SI-5).
- fix(windows): self-update cleanup and `del self` scripts now run when the path contains spaces
  (`start` got the quoted path as its window title); non-UTF-8 paths no longer panic (S-8, Q-7).
- fix(windows): admin `init` keeps the system `Path` value type (`REG_EXPAND_SZ`) when adding to
  PATH, so `%SystemRoot%`-style entries keep expanding (S-6).
- docs(backlog): close B-5; open B-6 (`del self` PATH cleanup with `custom_bin_path`).
- fix(add,delete): `add` and `delete` honor `custom_bin_path`, creating and removing launchers in
  the configured bin directory like `repair`/`rename`/`init` (B-5).
- docs(backlog): close IM-6/IM-7/IM-10/IM-13/IM-14/B-1/CL-2/CL-4/CL-7; open B-5 (`add`/`delete`
  ignore `custom_bin_path`).
- chore: drop unused `thiserror` dependency and stale `#[allow(dead_code)]` on live items
  (`Config::preferences`, `WenPaths::staging_dir`, `ScanEntry`) (CL-7, CL-2).
- docs(config): the generated `config.toml` now documents the real default user bin directory
  `~/.local/bin` (CL-4).
- fix(add): URLs are treated as GitHub repos only when the host is github.com; other URLs that
  merely contain "github.com" are downloaded directly (IM-14).
- fix(add): "Removed obsolete command" is printed only when removal succeeds; failures now
  show a warning with the reason (IM-10).
- fix(repair): a directory or dangling symlink at a launcher path is reported instead of
  counting as a healthy launcher (B-1).
- fix(add): a failed package-record save now counts the install as failed (non-zero exit)
  instead of reporting success (IM-6).
- fix(config): invalid `config.toml` preferences now really fall back to defaults instead of
  being used after the "using defaults" warning (IM-7).
- fix(config): `wenget config` honours `$VISUAL` and editor commands with arguments such as
  `code --wait` (IM-13).
- docs(backlog): re-verify all open rows; close A-4/M-4, merge Q-7 into S-8, drop P-4/P-5,
  re-prioritise S-5/S-6/S-7 and fix stale evidence symbols.
- fix(deps): replace abandoned `sevenz-rust` (unpatched path traversal RUSTSEC-2026-0245) with
  `sevenz-rust2` 0.23; `extract_7z` also rejects rooted and drive-prefixed entry names, which
  could escape the extraction directory on Windows. Adds 7z extraction tests.

- fix(deps): bump locked crates past security advisories — `tar` 0.4.46, `rustls` 0.23.45,
  `rustls-webpki` 0.103.15, `quinn-proto` 0.11.18 (`rand` 0.10.3), `anyhow` 1.0.104. Closes
  Dependabot alerts #1–#10 and RUSTSEC-2026-0285/-0190.

- docs: close the 2026-09-23 documentation audit (Resolved) and its plan (Shipped).

- docs(readme): `del` replaces the nonexistent `delete`; only `--verbose` is global; bucket
  manifest examples now parse; `update self` is gone (`update` always checks wenget first);
  `apps`, `manifest-cache.json` and bin-dir paths, the `GITHUB_TOKEN` rate-limit text and Windows
  ARM64 are corrected; aliases, `add`/`del`/`repair` flags, `WENGET_ROOT`, exit status, checksum
  verification and stage-and-swap installs are documented (documentation audit DA-1–DA-10).

- docs(reference): `RESOURCE_FILTERING_RULES.md` describes the single scoring engine
  `score_parsed`, the fallbacks `fallback_identifiers` actually produces, and multi-executable
  selection; the glossary drops the removed `SourceProvider`, fixes **Manifest**, and adds
  **Launcher**, **Staging** and **Manifest cache** (documentation audit DA-11–DA-18).

- docs: `CLAUDE.md` is now a pointer that imports `AGENTS.md`; `AGENTS.md` drops its project
  tree and the removed `SourceProvider` example, adds a Gotchas section, and its release steps
  match the `[Unreleased]` convention, the `v*.*.*` tag trigger and the changelog archive rule
  (documentation audit DS-13, DA-19–DA-22).

- docs: add `docs/plan/BACKLOG.md`, the one living tracker of open work, seeded with every
  still-open finding from the 2026-09-03 and 2026-09-23 audits (documentation audit DS-1).

- docs: the 0.x, 1.x and 2.x changelog series move verbatim to `docs/reference/changelog/`;
  the root file keeps `[Unreleased]` and 3.x. A stray empty `[Unreleased]` heading and broken
  compare links are fixed (documentation audit DS-11, DS-12).

- docs: the 2026-09-23 audit's repro script moves beside its audit, the `search` evaluation
  becomes `docs/audit/2026-09-23-search-evaluation.md`, the rest of `docs/tmp/claude-scratch/`
  is archived to `docs/tmp/archive/2026-09.tar.gz`, and `docs/tmp/*-scratch/` is gitignored
  (documentation audit DS-7–DS-9).

- docs: records put `Status:` on line 2 with values from the fixed set; ADR 0001 is
  `Implemented`; spec/plan pairs share a basename (`2026-03-18-update-scripts-and-self-check`,
  `2026-04-10-update-default-binary-asset-matching`, `2026-09-03-per-package-records`);
  `CONTEXT.md` lists `docs/tmp/` and the backlog (documentation audit DS-2–DS-6, DS-10).

- docs(audit): add the 2026-09-23 documentation audit and its fix plan.

- fix(cli): error messages now include the full cause chain (e.g. `Failed to create wenget root
  directory: Not a directory`) instead of only the outermost context (audit IM-2).

- fix(cli): `--verbose` now shows wenget's debug logs and `RUST_LOG` is honored; they were
  previously overridden by a hard-coded Info filter. Default level is now Warn, so INFO lines that
  duplicated normal output are no longer printed (audit IM-3).

- fix(add): `add` and `update` now exit 1 when any install fails, including inputs that are not
  found or do not support the platform. All inputs in a batch are still attempted before the
  failure is reported; a user cancellation or "already up to date" still exits 0 (audit IM-1).

- fix(rename): renaming a Python/PowerShell script package no longer fails with "Failed to read
  symlink" on Unix; script launchers are rebuilt from the package record. The new launcher is now
  created before the old one is removed, so a failed rename keeps the old command (audit IM-4).

- fix(add): a launcher failure after the staged swap no longer erases the package. Command names
  are resolved and executables checked before the swap; after it, launcher errors are collected,
  the new package record is still written, and the install then fails with the list of launchers
  that could not be created (audit IM-5).

- fix(add): a GitHub URL that cannot be fetched now reports the real cause (network error, HTTP
  404, …) instead of "Not found", and an exhausted GitHub API rate limit is named as such with its
  reset time: `GitHub API rate limit exceeded (resets at HH:MM)`.

- feat: `add`, `update` and `info` use `GITHUB_TOKEN` when set, raising the GitHub API limit from
  60 to 5000 requests per hour.

- perf: fewer GitHub API calls (audit OP-1). Installing a bucket package takes 1 request,
  a GitHub URL 2, and each `update` check 1 (the audit counted 4, 6 and 2): repository description/license are
  fetched only for a URL's first resolution, and a just-resolved URL is not fetched again.
  `fetch_package` and `fetch_package_by_version` are merged, and the single-implementor
  `SourceProvider` trait is removed (SI-2).

- refactor(platform): one asset-scoring engine (audit SI-1). The unused `score_asset`,
  `select_all_for_platform` and `detect_compiler_from_filename` are removed; the test helper
  `select_for_platform` now scores through production's `score_parsed`, and every existing
  platform test passes unchanged against it.

- refactor(add): `add::run` takes an `InstallOptions` struct instead of seven positional flags
  (audit CL-1, narrow part).

- feat(search): fuzzy, ranked, case-insensitive search. Terms match names by tier (exact >
  prefix > word-boundary substring > substring > subsequence such as `rgp` → ripgrep > typo
  tolerance for 4+ char terms), then word prefixes in descriptions and repo URLs (e.g. `json`,
  `burntsushi`). Terms containing `*`, `?`, or `[` keep glob matching, now case-insensitive.
  Results are sorted by relevance instead of random order, and the output reports how many
  matches are hidden because they are unavailable on this platform.
- feat(add): an unknown name now prints `Did you mean: …?` suggestions from bucket packages and
  scripts.
- fix(search): truncating descriptions no longer panics on multi-byte (CJK/emoji) text.

[Unreleased]: https://github.com/superyngo/wenget/compare/v4.4.0...HEAD
[4.4.0]: https://github.com/superyngo/wenget/compare/v4.3.0...v4.4.0
[4.3.0]: https://github.com/superyngo/wenget/compare/v4.2.2...v4.3.0
[4.2.2]: https://github.com/superyngo/wenget/compare/v4.2.1...v4.2.2
[4.2.1]: https://github.com/superyngo/wenget/compare/v4.2.0...v4.2.1
[4.2.0]: https://github.com/superyngo/wenget/compare/v4.1.0...v4.2.0
[4.1.0]: https://github.com/superyngo/wenget/compare/v4.0.0...v4.1.0
[4.0.0]: https://github.com/superyngo/wenget/compare/v3.9.0...v4.0.0
