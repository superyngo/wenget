# Reference

Current behavior only. Anything historical — a superseded design, a shipped plan, a resolved
investigation — lives in `../spec/`, `../plan/`, `../debug/`, or `../audit/`, not here.

- **[glossary.md](glossary.md)** — canonical vocabulary; read first.
- **[RESOURCE_FILTERING_RULES.md](RESOURCE_FILTERING_RULES.md)** — single source of truth for how
  release assets are filtered/scored into platform buckets, how the current platform is matched,
  and how the executable is selected from an extracted archive.
- **[ARCHITECTURE.md](ARCHITECTURE.md)** — config and paths, manifest cache TTL, per-package
  records and auto-repair, launchers, `del self`.
- **[development.md](development.md)** — build, test and lint commands; where module structure
  lives; the GitHub rate limit during multi-package testing.
- **[code-style.md](code-style.md)** — imports, error handling, naming, documentation, struct
  patterns, tests, clap arguments, platform-specific code, logging.
- **[releasing.md](releasing.md)** — the release runbook, from the quality gate and version bump
  to the tag, the push, and the `docs/tmp/` sweep.
- **[changelog/](changelog/README.md)** — archived changelog series (v0.x–v3.x).

Machine-checked: none. No test asserts the claims in these documents; re-check them against
the code when the code changes.

See also [`../adr/`](../adr/README.md) for decision records.
