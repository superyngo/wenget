# Fixes for the 2026-12-19 audit
Status: Shipped (2026-12-23)

Source: [2026-12-19 audit](../audit/2026-12-19-full-codebase-audit.md). Open items and acceptance
criteria: [BACKLOG.md](BACKLOG.md). This plan sets the order, groups findings that share a cause,
and corrects the audit where its proposed fix does not hold up against the code.

## Goal

Close all 36 findings, worst user harm first: lost files, then wrong program installed, then wrong
update decisions, then messages and hygiene.

Non-goals: new dependencies, replacing `chrono`/`number_prefix` (unmaintained, not vulnerable),
the older BACKLOG rows (DL-1, LK-1, AD-1 and others).

## Corrections to the audit

| Item | Audit says | Code shows |
|---|---|---|
| Totals | 33: 4 High, 17 Medium, 12 Low | 36: 6 High, 16 Medium, 14 Low |
| D-2 | `cargo update -p serde_json -p url` | That only moves `serde_json`; `url` needs `--precise 2.5.9` (dry run) |
| IN-1 | `fs::remove_file` follows symlinks | It unlinks the link. Only the `fs::write` arm overwrites the target; the Bash arm just fails on a dangling link |
| IN-5 | `install.ps1` only | `commands::init::create_wenget_shim` also embeds an absolute path, so it needs the same fix |
| IN-9 | Dependabot covers only `cargo` | `github-actions` is already covered; drop that step |
| CM-2 | Cannot be reproduced in a sandbox | It can, in a container or with a throwaway `HOME` |
| CM-4 | Compare all digit runs | Would rank `1.0.0-rc.1` above `1.0.0`; see 2.1 |
| PL-1 | Rank by package-name prefix | `codex-npm-linux-x64` also has the prefix and would win; see 3.6 |
| PL-9 | Strip the tag prefix from the version | `add jq@…` looks releases up by tag, so the stored value must keep it; change display only |

## Working rules

- One commit per numbered step, with a regression test, CHANGELOG line and BACKLOG update.
- Each step: reproduce on the real binary, fix, repeat the same reproduction. Sandbox with
  `WENGET_ROOT=/tmp/wg-fix-*`.
- REASONED findings (CM-2, CM-13, PL-7, PL-8, PL-10, IN-4 to IN-8) are reproduced first. If one does
  not reproduce, stop and report instead of patching.
- After each phase: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.

## Phase 0: records and CI

1. Pull `origin/main` (one manifest commit ahead), then correct the audit, its README row and the
   CHANGELOG using the table above.
2. **D-2** Update `serde_json` to 1.0.157 and `url` to 2.5.9; re-pin the yanked crates if compatible
   versions exist. Check: `cargo audit` reports 0 vulnerabilities and the CI audit job is green.

## Phase 1: stop losing files

1. **IN-1, IN-2** One launcher guard, used by `create_launcher` and
   `create_script_launcher`. It inspects the path with `symlink_metadata`, never writes through a
   link, and replaces only launchers wenget owns (decision A). Local and script installs also use
   `resolve_command_name`, so a taken name becomes `name-1` as bucket installs already do.
   Check: the `rgx`, `mine` and `multi` reproductions leave the other files intact.
2. **CM-2** `init` skips the link when it already is, or resolves to, the running binary.
   Check: container with the binary at `~/.local/bin/wenget`; it still runs after `init`.
3. **IN-3** Use `symlink_metadata` in `remove_obsolete_commands` and all three checks in
   `delete_package`. Check: v1 to v2 update leaves no dangling `multihelper`.
4. **CM-8** `rename` rejects the current name and the package's other commands.
5. **CM-7** Keep a bucket script's files and record under its own name; `-c` changes only the
   launcher, which is how `rename` already works. Check: `add greet -c hey`, then `del greet`, leaves
   nothing behind. Also check a record written by the old version.

Outcome (2026-12-23): all six reproduced on the old binary and gone on the new one, CM-2 in a Linux
container. Changes from the plan: `del` takes package names, not command names, so the CM-7 check is
`del greet`; `del` also had to check launcher ownership, or deleting a package named `multi` would
remove the `multi` launcher of another package; `wenget` is a reserved command name. Two related gaps
found on the way are open as LA-1 and LA-2 in [BACKLOG.md](BACKLOG.md).

## Phase 2: correct update decisions

1. **CM-4** Compare versions as: numeric core after any tag prefix, then suffix. `alpha`, `beta`,
   `rc`, `pre` and `dev` sort before the plain release; other suffixes sort after (`3.8a` > `3.8`).
   No numeric core falls back to "differs". Test with all 11 odd tags in the live bucket
   (`jq-1.8.2`, `RELEASE_7_5`, `basalt/v0.14.0`, `release-1.10.0-tag`, `latest` and so on) plus
   `rc.1` to final.
2. **CM-1, CM-9** One lookup by name and source, replacing `packages_by_name` in `update` and the
   exact-name path in the resolver. Direct-URL installs resolve by their URL, bucket installs by
   their own bucket, and new installs take the first configured bucket.
3. **CM-5** Named updates go through `should_update` too. Depends on 2.1.
4. **CM-6, CM-11, CM-12, CM-13** Record fetch failure per source in the cache (`serde(default)`, so
   old caches still load).
   - `update` errors only if a configured bucket failed; a removed bucket or package is a warning.
   - `bucket refresh` marks stale buckets instead of printing ✓.
   - Only the failed bucket is retried (decision B).
   - README describes the result. Re-run the DL-2 reproduction so that fix does not regress.

Outcome (2026-12-23): all eight reproduced through the real binary in `tests/update.rs`, then fixed;
DL-2 reproduction still errors as intended. Beyond the plan's wording: `update -y` also replaced
local-file installs with a bucket package of the same name, so files without a GitHub source are now
skipped; cache entries are keyed per bucket, because two buckets listing one repo hid each other;
bucket `priority`, when set by hand, goes before the configured order. `bucket refresh` exits 1 when a
bucket failed (approved 2026-12-23, after the phase). Related gaps are open as LA-3 and LA-4 in [BACKLOG.md](BACKLOG.md).

## Phase 3: install the right asset

Before starting, save the asset names of all 93 bucket packages as a test fixture and record the
current classification. Review the before/after diff at every step: a package that loses its only
asset for a platform blocks the step.

1. **PL-2** Reject Android, BSD, Solaris, illumos, Haiku and OmniOS tokens before OS matching;
   FreeBSD stays supported. 12 bucket packages affected.
2. **PL-5** Add `macosx` to the macOS keywords.
3. **PL-4** Recognize `win64`, `ia32` and `x86-64`. Assets with no architecture count only for the
   OS default; others use the existing fallback prompt.
4. **PL-6** Match `src`/`source` as whole tokens in archive names, and `.md`/`.txt` as suffixes.
   `src_linux_amd64` must stay installable.
5. **PL-3** Accept bare binaries only when the name has no extension or ends in a version. 12 bucket
   packages affected.
6. **PL-1** Prefer the libc key holding the *main* asset: one where `extract_variant_from_asset`
   finds no variant. Libc order breaks ties, and a libc named explicitly with `-p` is still honored.
   `find_best_match` needs the package name, so `add` and self-update callers change.
   Check in a glibc container: `add codex` offers the real `codex` asset.
7. **CM-15** Sort packages and scripts, and write platforms in key order. Check: two runs over the
   same input give identical files.

Outcome (2026-12-23): all seven fixed; every step reviewed against `core/testdata/asset_platforms.tsv`
(2269 assets of all 93 bucket packages). Steps 4 and 5 swapped, since PL-6 relies on PL-3. Beyond the
wording above:

- PL-2 also covers iOS, tvOS, watchOS and visionOS. `aria2` loses ARM Linux: its only asset is an
  Android build that cannot start there.
- PL-4 keeps macOS assets without an architecture on both CPUs (they are universal or Intel builds),
  and offers the others elsewhere through a new confirmation (`FallbackType::UnknownArch`).
- PL-1 also looks a named or installed variant up in the libc that has it. A variant that is no
  longer published warns instead of failing every `update`.
- Checked in a glibc ARM container against 4.2.1: `add codex` offers codex, and `update` repairs a
  wrong codex install.

For phase 6: `wincdu` has no release and `terminal` no installable asset (PL-11), so both drop out of
a regenerated bucket. The bucket still holds the old filing until then, so wrong entries can still be
listed, but installs read the release from GitHub first.

## Phase 4: errors and robustness

1. **CM-3** A `config.toml` parse error warns and uses defaults, so `config` and `repair` run.
   Nothing may write defaults over the broken file.
2. **CM-10, PL-8** Report "not found" only for a real 404; show rate limits and 5xx as they are.
3. **PL-7, PL-10** `del` clears that package's `.old-*` leftovers. Restore picks the newest copy with
   a readable record, and duplicate keys resolve the same way every time.
4. **IN-7** Rewrite only the release tag and file name in derived URLs.
5. **IN-8** Require a successful exit when detecting interpreters, and launch the one that was found.
6. **PL-9** Clean up the displayed version only.
7. **CM-14** Apply one exit-code rule (decision C).

Outcome (2026-12-23): all nine fixed, and compared with the previous build on real packages. Beyond
the wording above:

- CM-3 also drops `custom_bin_path` while the file is broken, as an invalid value already did (LA-5).
- PL-8: a version that GitHub answers 404 for is no longer tried through guessed links.
- PL-7: when no copy has a readable record, the newest is still restored, since it may be the only one.
- PL-9: `info` shows the full tag next to the version, because `add -v` needs it.
- CM-14: `bucket add` of a known name with another URL is an error, and so is a failed `del`. The rule
  is in the README. `search` without results stays 0.
- IN-8 changes Windows-only launcher code, which only CI compiles.

## Phase 5: Windows installer and workflows

1. **IN-4, IN-5, IN-6** Check `$LASTEXITCODE`, write relative shims in both `install.ps1` and
   `init.rs`, and stop calling `exit` under `irm | iex`. Needs a real Windows check, on a CI runner
   or the owner's machine; until then these go to "Pending verification".
2. **IN-9, IN-10** Give `contents: write` only to the job that needs it, drop `actions: write`, pin
   actions by SHA, pass inputs through `env:`, and check out the tag being released.

Outcome (2026-12-23): fixed.

- IN-4 to IN-6 were compared with the previous `install.ps1` on a Windows CI runner, as a user without
  administrator rights named `Zoë王`, in Windows PowerShell 5.1 and PowerShell 7 (run 51220999396).
  The old one shows all three bugs, the new one none.
- `wenget.cmd` is now a relative launcher that wenget recognizes, so `del self` also removes it on
  Windows; it used to stay behind.
- That made a bug of `repair --force` matter on Windows too: it removed the `wenget` command after an
  `install.sh` install. Fixed first, in d3d6ad8.
- IN-9 and IN-10 can only be proven by a release, so they wait in "Pending verification".
- LA-5 was added to this phase by the owner. If the `custom_bin_path` line itself is broken, the
  default directory is still used.
- The Windows check found UN-1 and UN-2 (`del self`). Fixed in 7a72a30 with the owner's approval and checked
  the same way, against v4.2.1, as an ASCII and a non-ASCII user (run 51224726221).

## Phase 6: release and regenerate the bucket

`update-manifest.yml` generates the bucket with the latest *released* wenget. PL-2 to PL-6 therefore
do not reach bucket users until a release ships and the manifest is regenerated.

1. Release following the runbook, with the owner's go-ahead.
2. Run the workflow and review the manifest diff. The normal incremental mode is enough:
   `merge_manifests` replaces each refetched package whole. A package whose fetch fails keeps its
   old entry, so check the run log for failures.
3. Check `fzf`, `glow`, `neovim` and `codex` against the live bucket, then close the BACKLOG rows.

Outcome (2026-12-23): v4.2.2 released and the bucket regenerated with it.

- The published macOS build updated itself from v4.2.1 with a verified checksum. On Linux aarch64,
  `install.sh`, `add fzf glow neovim codex`, `update` and `repair --force` worked against the live bucket.
- The manifest was previewed first. No package disappeared; 13 lost platforms, all wrong matches
  (64-bit files listed for other CPUs, flatpaks, snaps, Android) or files upstream dropped.
- The publish gate and the winget submission ran with the reduced permissions (IN-9).
- Still open: IN-10 for a manual release run; PL-12 and BK-1 were found during these checks.

## Decisions (approved 2026-12-23: the recommended column)

| | Question | Recommended | Alternative |
|---|---|---|---|
| A | A launcher path holds a file wenget did not create | Refuse and suggest `-c NAME`; the bin directory may be shared with the user's own programs | Replace the entry but never its target, close to today's behavior |
| B | How often to retry an unreachable bucket | Hourly, and always on `bucket refresh` | Every command, but only the failed bucket |
| C | Exit code when a named item does not exist | 1 for a missing name, 0 when already in the requested state (duplicate `bucket add`) | Keep current codes and document them |
| D | Release timing | Patch release after phase 3, the rest in a second one (changed by the owner on 2026-12-23: hold the release until all fixes are done) | **One release at the end** |
