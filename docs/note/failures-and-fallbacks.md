# Failures and fallbacks

What a program says and keeps when a request fails or a file cannot be read.

### 1. Only a definite "not there" answer is reported as not found

Rate limits and server errors were shown as "Not found" or "Version not found". `eb19b8b` fixed one
path; `info`, `update` and versioned fetches still did it until `f24d2dc` (audit CM-10, PL-8). A
checksum probe answered 403, 429 or 5xx had likewise counted as "no checksum published" (2026-11-13
audit). Only a 404 means that something does not exist; any other failure is shown as what it is, and
is not worked around with guessed values.

- Sent (2026-12-25) → wens-dev-principles: new `cli` rule, a failed lookup is not an absent result

### 2. Data kept after a failed fetch needs the failure recorded per source

A fix that kept a failed source's last good data (`35c8087`) marked the whole cache as expired and did
not record which source had failed. It brought three regressions: `update` failed forever after a
source was removed, `bucket refresh` showed a check mark for a source that had failed, and one
unreachable source made every command fetch all sources again (audit CM-6, CM-11, CM-12). Record the
failure per source, retry only that one, after a delay, never report carried-over data as refreshed,
and treat a removed source as a warning (`3975b19`, `136e6cd`). Test a permanently failing and a
removed source, not only a passing error.

Reproduced through the real binary against a local HTTP fixture.

- Sent (2026-12-25) → wens-dev-principles: `sync` rule for a copy kept from several sources, near `sync.absence-is-not-deletion`

### 3. A broken config file must not stop the program or move its files

A parse error in `config.toml` stopped every command, including `config` and `repair` (audit CM-3).
The first fix used defaults for everything (`1b8ba86`), so while the file was broken `add` and
`repair` wrote launchers to the default directory instead of the custom one. Fall back setting by
setting, keep a setting that says where files are as long as its own line is valid, and leave the file
as it is (`c587c72`).

A broken `custom_bin_path` line itself still falls back to the default. An out-of-range value in
another key still resets every preference (backlog DL-1).

- Sent (2026-12-25) → wens-dev-principles: new `cli` rule on reading a broken config

## Cases

- [2026-12-19 audit](../audit/2026-12-19-full-codebase-audit.md): CM-3, CM-6, CM-10, CM-11, CM-12, PL-8
- [2026-11-13 audit](../audit/2026-11-13-full-codebase-audit.md): checksum probe
- [Backlog](../plan/BACKLOG.md): DL-1, DL-2
- [Backlog, done archive](../plan/BACKLOG-done.md): LA-5
