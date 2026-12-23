# Glossary

Canonical vocabulary for wenget. Code identifiers, UI strings, commit messages, and every other
document use these terms.

**Bucket**:
A remote or local **Manifest** source added to wenget's config, identified by name. Buckets supply
`manifest.json` entries that map **Package** names to release sources.
_Avoid_: Repo (when referring to the bucket concept, not the underlying GitHub repository).

**Manifest**:
The `manifest.json` produced by a **Bucket**, mapping **Package** names and bucket scripts (**Script**
/ `ScriptItem`) to release metadata, binaries, or script sources. Installed packages record their
origin via `PackageSource` source kinds (`Bucket`, `DirectRepo`, or `Script`). Backed by
`src/core/manifest.rs`.
_Avoid_: Registry, index.

**Manifest cache**:
The local cache file (`{root}/manifest-cache.json`, `WenPaths::manifest_cache_json`) that merges
**Bucket** sources into a unified catalog with a 24-hour TTL (`src/core/cache.rs`). Rebuilt
automatically from configured **Bucket**s when expired or corrupted.
_Avoid_: Index, registry.

**Package**:
A named, installable piece of software resolved from a **Bucket** or a direct GitHub URL. May
have zero or more **Variant**s.
_Avoid_: App, tool (when referring to the resolved package specifically).

**Script**:
A standalone executable script cataloged in a **Manifest** (`ScriptItem` in `src/core/manifest.rs`)
or installed from a URL or local file. Recorded as an **Installed package** with
`PackageSource::Script` and executed through a dedicated script **Launcher** created by
`installer::script::create_script_launcher`.
_Avoid_: Binary, standalone tool (when referring to a script package specifically).

**Variant**:
A named alternate build of the same **Package** released under one repo (e.g. `bun-baseline`,
`bun-profile`). Extracted from **Asset** filenames by `extract_variant_from_asset`. When the same
variant ships in multiple archive formats, duplicates are collapsed to the highest **Format score**
by `dedupe_same_variant`. **Installed key** is `{repo_name}::{variant}`.
_Avoid_: Flavor, edition.

**Asset**:
A single downloadable file attached to a GitHub release. Assets are scored and filtered per
**Platform** in `src/core/platform.rs`; see `docs/reference/RESOURCE_FILTERING_RULES.md`.
_Avoid_: Artifact, binary (an asset may be an archive, not just a binary).

**Platform**:
An `{os}-{arch}` (or `{os}-{arch}-{compiler}`) identifier used to bucket **Asset**s and to match
the current machine to the best bucket. See `Platform::possible_identifiers` /
`Platform::find_best_match`.
_Avoid_: Target (reserved for Rust target triples specifically).

**Format score**:
An integer preference score (`FileExtension::format_score` in `src/core/platform.rs`) assigned to
an archive or binary format. Used during **Platform** asset scoring and to pick the preferred archive
format when the same **Variant** ships in several formats (e.g. `.tar.gz` over `.zip`).
_Avoid_: —

**Installed package**:
A **Package** wenget has installed, described by its **Package record**: source, version,
resolved **Variant**, and installed command name(s).
_Avoid_: —

**Package record**:
The `{app_dir}/.wenget/package.json` file in an **App directory**. The authoritative statement that
a **Package** is installed, holding its version, **Platform**, source, and executable map. Written
by `InstalledStore::save_package` in `src/core/store.rs`. There is no global index.
_Avoid_: Meta, meta file, ledger, registry, index, install record, `installed.json`.

**App directory**:
`{root}/apps/<sanitized-name>/` — the directory holding one **Package**'s files and its **Package
record**. Named by `sanitize_path_component`, which is lossy, so the directory name is never
parsed for identity.
_Avoid_: Payload, install dir.

**Untracked app directory**:
A directory under `{root}/apps/` with no readable **Package record**. `wenget repair` reports it
and otherwise leaves it alone; wenget never fabricates a record for it.
_Avoid_: Orphan (reserved for **Launcher**s in the bin directory).

**Staging**:
The temporary directory (`{root}/apps/.staging/`, `WenPaths::staging_dir`) where a **Package** is
extracted and its **Package record** written before atomically swapping into place via directory
rename (`src/installer/staging.rs`). Ensures an install or update either fully succeeds or leaves
the previous state untouched.
_Avoid_: Temp dir, install dir.

**Staged swap**:
The atomic installation mechanism (`StagedInstall` in `src/installer/staging.rs`) that prepares an
install inside `{root}/apps/.staging/` before moving any existing **App directory** aside (as
`*.old-<timestamp>`) and renaming the staged directory into place. On success, the retired directory is
removed; any interrupted `*.old-*` residue is cleaned up by `wenget repair` (`InstalledStore::sweep_residue`),
which puts the newest readable copy back when the **App directory** is missing, and by `wenget del`.
_Avoid_: In-place install, dirty write.

**Partial download**:
A download in progress or interrupted: `<file>.part` plus its `<file>.part.json` resume record
(URL, `ETag`/`Last-Modified` validator, total size, completed segments) next to the target file
(`src/downloader/resume.rs`). Rerunning the same command for the same URL and unchanged remote
file continues it; files untouched for 7 days are deleted when a download starts.
_Avoid_: Temp file, cache file.

**Segmented download**:
Fetching one file as fixed-size byte ranges over several parallel connections
(`src/downloader/segmented.rs`), sized by the `download_connections` preference.
_Avoid_: Parallel download (reserved for downloading several packages at once).

**Installed key**:
`{repo_name}` or `{repo_name}::{variant}` — the identity of an **Installed package**, produced by
`generate_installed_key`. Reconstructed from **Package record** content on load, never parsed
from the **App directory** name.
_Avoid_: Package id, slug.

**Installed set**:
The in-memory collection of every loaded **Package record** (`InstalledSet`). Rebuilt on each
command from a scan of `{root}/apps/`; never serialized as a whole.
_Avoid_: Installed manifest, installed.json.

**Provider**:
`GitHubProvider`, the concrete type that fetches release and **Asset** data for a **Package** from
GitHub releases (there is no trait). Backed by `src/providers/github.rs`.
_Avoid_: Backend, source (source is used for the resolved input kind, see below).

**Package input**:
The parsed form of what the user typed on the CLI: `DirectUrl` (a GitHub URL) or `CacheName` (a
**Bucket**-relative package name, optionally with `::variant` or glob patterns using `*`, `?`,
and `[...]`). See `PackageInput::parse` in `src/package_resolver.rs`.
_Avoid_: Query, spec.

**Launcher**:
The symlink or shim in the bin directory (`WenPaths::bin_dir`) that runs an installed
**Package**'s executable. Created via `installer::create_launcher` (`src/installer/mod.rs`) as the
single entry point for binaries (dispatching to a **Symlink** on Unix or a `.cmd` **Shim** on
Windows), or via `installer::script::create_script_launcher` (`src/installer/script.rs`) for a **Script**.
_Avoid_: Wrapper.

**Shim**:
The Windows implementation of a **Launcher**: a `.cmd` batch wrapper that forwards to an
installed binary, created by `src/installer/shim.rs`.
_Avoid_: Symlink (Windows uses **Shim**, not **Symlink**), wrapper.

**Symlink**:
The Unix implementation of a **Launcher**: a symbolic link from the wenget bin directory to an
installed binary, created by `src/installer/symlink.rs`.
_Avoid_: Shim (Unix uses **Symlink**, not **Shim**).
