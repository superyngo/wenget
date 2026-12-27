# Release Workflow

Moved here from `AGENTS.md` when the repo adopted repo-guides 4.0.0.

When releasing a new version, follow these steps:

## 1. Code Quality Checks

Stop the release unless all of these pass: `cargo fmt --check` shows no differences, clippy
reports no warnings, and `cargo test` has no failures. `release.yml` runs the
tests again before it publishes, but not the formatting check or clippy.

```bash
cargo fmt
cargo fmt --check
cargo clippy --all-targets -- -D warnings  # same invocation as CI
cargo test
```

## 2. Commit All Updates

Commit every outstanding change before starting, so the release commits contain only the
version bump:

```bash
# Check for uncommitted changes
git status

# If there are uncommitted changes:
# 1. Review all changes carefully
git diff

# 2. Stage and commit all changes
git add .
git commit -m "descriptive message"

# 3. Verify working directory is clean
git status  # Should show "nothing to commit, working tree clean"
```

Stop the release if `git status` still shows modified, staged, or untracked files.

## 3. Determine Version Number
- Review changes to suggest appropriate version bump:
  - **PATCH** (x.x.+1): Bug fixes, minor improvements
  - **MINOR** (x.+1.0): New features, backward compatible
  - **MAJOR** (+1.0.0): Breaking changes
- Ask user to confirm the new version number

## 4. Collect Version Changes
- Review accumulated entries under `## [Unreleased]` in `CHANGELOG.md`
- Categorize changes clearly into user-facing descriptions

## 5. Update Documentation and Changelog
- Update `Cargo.toml` version field
- Update `README.md` version badge:
  - Change `[![Version](https://img.shields.io/badge/version-X.X.X-blue.svg)]` to new version
  - Update usage examples if new features added
  - Update feature descriptions if behavior changed
- Update `CHANGELOG.md`:
  - During development, entries accumulate under `## [Unreleased]` → `### YYYY-MM-DD`.
  - At release, move **every** entry under `## [Unreleased]` (all of its `### YYYY-MM-DD` day
    headings) into one new section directly below it:
    ```markdown
    ## [X.Y.Z] - YYYY-MM-DD
    ```
    (Ensure an empty `## [Unreleased]` heading remains at the top for future development).
  - Add the version comparison link at the bottom of `CHANGELOG.md` (newest first, below the
    `[Unreleased]` link) and point `[Unreleased]` at `compare/vX.Y.Z...HEAD`:
    ```markdown
    [X.Y.Z]: https://github.com/superyngo/wenget/compare/vPREV...vX.Y.Z
    ```
- **Changelog archiving**: follow [`docs/reference/changelog/README.md`](changelog/README.md) (keep `[Unreleased]` plus the current major series; archive the previous series on the first release of a new major).

## 5b. Commit the Version Bump
The tag must point at the commit that contains the new version:

```bash
git add Cargo.toml Cargo.lock README.md CHANGELOG.md
git commit -m "chore: release vX.Y.Z"
git status  # Must be clean before tagging
```

## 6. Create Tag and Release
```bash
# Create annotated tag with release notes
git tag -a vX.X.X -m "Release vX.X.X

- Feature 1
- Fix 1
"
```

**Note on release notes**: `.github/workflows/release.yml` extracts release notes directly from the tag annotation message (`git tag -l --format='%(contents)' "$TAG_NAME"`) and does **not** read `CHANGELOG.md`. Always provide descriptive notes in the annotated tag.

## 7. Push and Publish
```bash
# Push commits and tags
git push origin main
git push origin vX.X.X

# GitHub Actions will automatically build and create release
```

The `.github/workflows/release.yml` workflow will:
- Trigger on version tags matching `v*.*.*`
- Run the tests on Linux and Windows; a failure there or in any build publishes nothing
- Build binaries for all platforms; the gnu ones on `ubuntu-22.04`, and the build fails if one needs a
  newer glibc than `GLIBC_FLOOR`. When GitHub removes that image, raise both together
- Create GitHub Release with artifacts and tag annotation notes

## 8. Sweep `docs/tmp/`

Run after the tag is pushed. `docs/tmp/` accumulates scratch, so it is swept at every release
rather than "when it grows stale". Triage before removing, and report before moving anything.

1. **Inventory**: list each top-level entry of `docs/tmp/` and `docs/tmp/*-scratch/` with size,
   last-modified date, and tracked/untracked (`git ls-files`). Build output (`target/`,
   `node_modules/`, `.venv/`, `dist/`, `build/`) is listed separately.
2. **Classify** each entry into exactly one class:
   - **Promote**: someone will want to cite or re-run it, or it holds an open follow-up. Write
     the `docs/audit/` record, `docs/plan/BACKLOG.md` row, or `docs/reference/` section first;
     a forming idea the human wants kept goes to `docs/memo/`. The scratch copy then becomes Stale.
   - **Regenerable**: build output. Trash the directory, keep its sources.
   - **Stale**: not modified for 30 days **and** not referenced from a living document or open
     working record. Tracked files are archived; untracked files are trashed.
   - **Live**: everything else. Leave it.
3. **Report and stop**: show the table (entry, size, date, class, proposed action) and wait for
   approval. Ask every sweep; an earlier approval does not carry over.
4. **Execute** only what was approved. Never use `rm`, and never archive `archive/` or build output.

```bash
# Stale, tracked: archive in one commit
mkdir -p docs/tmp/archive
tar -czf docs/tmp/archive/$(date +%Y-%m).tar.gz -C docs/tmp <files and dirs to archive>
git rm -r docs/tmp/<those same files and dirs>
git add docs/tmp/archive
git commit -m "docs: archive tmp/ scratch to tmp/archive/$(date +%Y-%m).tar.gz"

# Stale untracked, and Regenerable: OS trash (macOS `trash`; Linux `gio trash`)
trash <paths>
```

Check that `git check-ignore docs/tmp/<agent>-scratch` succeeds; if not, add
`docs/tmp/*-scratch/` to `.gitignore`.
