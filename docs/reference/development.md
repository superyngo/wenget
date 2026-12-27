# Development

Moved here from `AGENTS.md` when the repo adopted repo-guides 4.0.0.

## Build & Test Commands

```bash
# Build
cargo build              # Development build
cargo build --release    # Release build (optimized for size)

# Check without building
cargo check

# Run all tests
cargo test

# Run single test by name
cargo test test_config_creation

# Run tests in a specific module
cargo test bucket::tests
cargo test core::repair::tests

# Run tests with stdout/stderr visible
cargo test -- --nocapture

# Run specific test with output visible
cargo test test_add_bucket -- --nocapture

# Code quality
cargo fmt                # Format code
cargo fmt --check        # Check formatting without changing
cargo clippy --all-targets -- -D warnings  # Run linter (as CI does)

# Coverage per file, as the CI job `coverage` reports it (needs cargo-llvm-cov)
cargo llvm-cov --all-targets --summary-only

# Run development build
cargo run -- <command> [args]
cargo run -- add ripgrep
cargo run -- list --all
```

## Project Structure

See [`CONTEXT.md`](../../CONTEXT.md) for the documentation index. [`docs/reference/`](README.md) holds the glossary, the asset-filtering rules, and [`ARCHITECTURE.md`](ARCHITECTURE.md) (config, cache, package records, launchers); read each module's `//!` docs for structure.

## Gotchas

- **GitHub rate limits**: Unauthenticated requests are limited to 60/hr. Set `GITHUB_TOKEN` in the environment to raise the limit to 5000/hr during multi-package testing.
