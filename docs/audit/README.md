# Audits

Point-in-time sweeps for bugs, dead code, and inconsistency. Every file here is a historical
record: frozen once findings are addressed, dated by when it was written, never rewritten.
Current behavior lives in [`../reference/`](../reference/README.md).

## In progress

| Date | Document | Status |
|---|---|---|
| 2026-12-19 | [2026-12-19-full-codebase-audit.md](2026-12-19-full-codebase-audit.md) — six-dimension sweep of v4.2.1, targeting modules the 2026-11-13 audit missed (4 High, 17 Medium, 12 Low) | In progress |

Findings still awaiting real-machine verification or newly opened are tracked in
[`../plan/BACKLOG.md`](../plan/BACKLOG.md).

## Landed

| Date | Document | Status |
|---|---|---|
| 2026-11-13 | [2026-11-13-full-codebase-audit.md](2026-11-13-full-codebase-audit.md) — six-dimension sweep of v4.1.0 (1 High, 6 Medium; partial coverage) | Resolved (2026-11-14) |
| 2026-10-01 | [2026-10-01-documentation-audit.md](2026-10-01-documentation-audit.md) — docs vs code after the downloader resume / segmented work (8 findings, 1 High; opened DL-1) | Resolved (2026-10-01) |
| 2026-09-29 | [2026-09-29-prompt-audit.md](2026-09-29-prompt-audit.md) — agent instruction files for dated prompting, stale facts, and conflicts (5 findings: 1 High flag, 2 Medium) | Resolved (2026-09-29) |
| 2026-09-24 | [2026-09-24-documentation-audit.md](2026-09-24-documentation-audit.md) — docs vs code after the backlog emptied (18 findings, 7 High) | Resolved (2026-09-24) |
| 2026-09-23 | [2026-09-23-implementation-simplicity-audit.md](2026-09-23-implementation-simplicity-audit.md) — implementation, clarity, simplicity, and optimization sweep of v3.9.0 (39 findings, 7 High) | Resolved (2026-09-24) |
| 2026-09-23 | [2026-09-23-documentation-audit.md](2026-09-23-documentation-audit.md) | Resolved (2026-09-23) |
| 2026-09-23 | [2026-09-23-search-evaluation.md](2026-09-23-search-evaluation.md) | Resolved (2026-09-23) |
| 2026-09-03 | [2026-09-03-full-codebase-audit.md](2026-09-03-full-codebase-audit.md) — six-dimension sweep of v3.8.7 (2 Critical, 8 High) | Resolved (2026-09-24) |

The 2026-11-13 audit's Range/ETag fixture is committed at
[`2026-11-13-full-codebase-audit/range_server.py`](2026-11-13-full-codebase-audit/range_server.py).
