//! Package resolver - Smart detection and resolution of package inputs
//!
//! This module provides utilities for:
//! - Detecting whether an input is a package name or GitHub URL
//! - Fetching package information from cache or GitHub
//! - Determining the bucket source of cached packages

use crate::core::cache::ManifestCache;
use crate::core::manifest::{InstalledSet, Package, PackageSource};
use crate::providers::GitHubProvider;
use crate::utils::http::is_not_found;
use anyhow::{anyhow, Context, Result};
use std::collections::BTreeSet;

/// Represents the type of package input
#[derive(Debug, Clone)]
pub enum PackageInput {
    /// Package name from cache (supports glob patterns)
    CacheName(String),
    /// Direct GitHub repository URL
    DirectUrl(String),
}

impl PackageInput {
    /// Parse an input string and detect if it's a URL or package name
    pub fn parse(input: &str) -> Self {
        // Check if input looks like a URL
        if input.starts_with("http://")
            || input.starts_with("https://")
            || input.starts_with("github.com/")
        {
            Self::DirectUrl(normalize_github_url(input))
        } else {
            Self::CacheName(input.to_string())
        }
    }
}

/// Normalize GitHub URL to standard format
fn normalize_github_url(url: &str) -> String {
    let mut url = url.trim().to_string();

    // Upgrade http:// to https://
    if url.starts_with("http://github.com/") {
        url = url.replacen("http://", "https://", 1);
    }

    // Add https:// if missing
    if url.starts_with("github.com/") {
        url = format!("https://{}", url);
    }

    // Remove trailing slash
    while url.ends_with('/') {
        url.pop();
    }

    // Remove .git suffix
    if url.ends_with(".git") {
        url.truncate(url.len() - 4);
    }

    url
}

/// Result of package resolution with source information
#[derive(Debug, Clone)]
pub struct ResolvedPackage {
    /// The package information
    pub package: Package,
    /// The source of this package
    pub source: PackageSource,
}

impl ResolvedPackage {
    /// Create a new resolved package
    pub fn new(package: Package, source: PackageSource) -> Self {
        Self { package, source }
    }
}

/// Context of an error that came from asking GitHub, unlike a name that nothing lists
#[derive(Debug)]
pub struct FetchFailed(String);

impl std::fmt::Display for FetchFailed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Failed to fetch package from: {}", self.0)
    }
}

/// Package resolver for fetching package information
pub struct PackageResolver<'a> {
    installed: &'a InstalledSet,
    cache: &'a ManifestCache,
    github: GitHubProvider,
    /// The version asked for: a repository may have it without having a latest release
    version: Option<&'a str>,
}

impl<'a> PackageResolver<'a> {
    /// Create a new package resolver with pre-loaded cache
    pub fn new(installed: &'a InstalledSet, cache: &'a ManifestCache) -> Result<Self> {
        let github = GitHubProvider::new()?;
        Ok(Self {
            installed,
            cache,
            github,
            version: None,
        })
    }

    /// Resolve for the installation of `version`
    pub fn with_version(mut self, version: Option<&'a str>) -> Self {
        self.version = version;
        self
    }

    /// Resolve package(s) from input
    ///
    /// Returns a list of resolved packages with their sources.
    /// For cache names, supports glob patterns and may return multiple matches.
    /// For URLs, returns a single package.
    pub fn resolve(&self, input: &PackageInput) -> Result<Vec<ResolvedPackage>> {
        match input {
            PackageInput::CacheName(name) => self.resolve_from_cache(name),
            PackageInput::DirectUrl(url) => {
                let pkg = self.resolve_from_url(url)?;
                Ok(vec![pkg])
            }
        }
    }

    /// Resolve package from cache (supports glob patterns)
    fn resolve_from_cache(&self, name: &str) -> Result<Vec<ResolvedPackage>> {
        // Handle repo::variant format - extract base name for cache lookup
        let base_name = if let Some(pos) = name.find("::") {
            &name[..pos]
        } else {
            name
        };

        if is_glob(base_name) {
            let names: BTreeSet<&str> = self
                .cache
                .packages
                .values()
                .map(|cached| cached.package.name.as_str())
                .filter(|n| glob_match(n, base_name))
                .collect();
            if !names.is_empty() {
                let found = names
                    .into_iter()
                    .filter_map(|n| self.resolve_name(n, n).transpose());
                return found.collect();
            }
        } else if let Some(found) = self.resolve_name(name, base_name)? {
            return Ok(vec![found]);
        }

        // Provide more detailed error message
        let cache_pkg_count = self.cache.packages.len();
        let bucket_count = self.cache.sources.len();

        if cache_pkg_count == 0 {
            if bucket_count == 0 {
                Err(anyhow!(
                    "No packages found matching '{}'. No buckets configured. Run 'wenget bucket add' to add a bucket.",
                    name
                ))
            } else {
                Err(anyhow!(
                    "No packages found matching '{}'. Cache is empty. Run 'wenget bucket refresh' to rebuild cache.",
                    name
                ))
            }
        } else if is_glob(name) {
            Err(anyhow!(
                "No packages found matching pattern '{}'. {} packages available in cache.",
                name,
                cache_pkg_count
            ))
        } else {
            let suggestions = crate::core::fuzzy::suggest(
                base_name,
                self.cache
                    .packages
                    .values()
                    .map(|c| c.package.name.as_str()),
                3,
            );
            if suggestions.is_empty() {
                Err(anyhow!(
                    "Package '{}' not found. Use 'wenget search {}' to find similar packages.",
                    name,
                    name
                ))
            } else {
                Err(anyhow!(
                    "Package '{}' not found. Did you mean: {}?",
                    name,
                    suggestions.join(", ")
                ))
            }
        }
    }

    /// Resolve one exact name (`key` is the full `repo::variant`, `name` its repo part)
    ///
    /// An installed package stays with its source: its own GitHub repo, or its own bucket.
    /// Everything else comes from the first configured bucket that has the name.
    fn resolve_name(&self, key: &str, name: &str) -> Result<Option<ResolvedPackage>> {
        let installed = self
            .installed
            .get_package(key)
            .or_else(|| Some(self.installed.find_by_repo(name).first()?.1));
        if let Some(url) = installed.and_then(|p| p.source.github_url()) {
            return self.resolve_from_url(url).map(Some);
        }

        let own_bucket = installed.and_then(|p| p.source.bucket_name());
        let is_script = installed.is_some_and(|p| matches!(p.source, PackageSource::Script { .. }));
        if is_script && own_bucket.is_some() && self.cache.find_script(name, own_bucket).is_some() {
            return Ok(None); // left to the caller's script lookup
        }
        let cached = own_bucket
            .and_then(|b| self.cache.find_package(name, Some(b)))
            .or_else(|| self.cache.find_package(name, None));
        Ok(cached.map(|c| ResolvedPackage::new(c.package.clone(), c.source.clone())))
    }

    /// Resolve package from GitHub URL
    fn resolve_from_url(&self, url: &str) -> Result<ResolvedPackage> {
        let package = self
            .github
            .fetch_package(url, None, None)
            .or_else(|e| match self.version {
                // GitHub has no "latest" for a repository with only prereleases
                Some(v) if is_not_found(&e) => self.github.fetch_package(url, Some(v), None),
                _ => Err(e),
            })
            .with_context(|| FetchFailed(url.to_string()))?;

        let source = PackageSource::DirectRepo {
            url: url.to_string(),
        };

        Ok(ResolvedPackage::new(package, source))
    }

    /// Get the latest version from GitHub for a package
    pub fn fetch_latest_version(&self, repo_url: &str) -> Result<String> {
        self.github.fetch_latest_version(repo_url)
    }
}

/// Glob pattern matching (`*`, `?`, `[...]`) via `glob::Pattern`
///
/// Examples:
/// - `glob_match("ripgrep", "rip*")` -> true
/// - `glob_match("ripgrep", "*grep")` -> true
/// - `glob_match("ripgrep", "r*g*p")` -> true
/// - `glob_match("ripgrep", "*")` -> true
/// - `glob_match("ab", "a*b*")` -> true
fn glob_match(text: &str, pattern: &str) -> bool {
    // Same matcher as `wenget del`, so `?` and `[...]` work too
    match glob::Pattern::new(pattern) {
        Ok(p) => p.matches(text),
        Err(_) => text == pattern,
    }
}

/// Whether `name` uses glob syntax (`*`, `?` or `[...]`)
fn is_glob(name: &str) -> bool {
    name.contains(['*', '?', '['])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_package_input() {
        assert!(matches!(
            PackageInput::parse("ripgrep"),
            PackageInput::CacheName(_)
        ));
        assert!(matches!(
            PackageInput::parse("https://github.com/user/repo"),
            PackageInput::DirectUrl(_)
        ));
        assert!(matches!(
            PackageInput::parse("github.com/user/repo"),
            PackageInput::DirectUrl(_)
        ));
        assert!(matches!(
            PackageInput::parse("http://github.com/user/repo"),
            PackageInput::DirectUrl(_)
        ));
    }

    #[test]
    fn test_normalize_github_url() {
        // Basic cases
        assert_eq!(
            normalize_github_url("github.com/user/repo"),
            "https://github.com/user/repo"
        );
        assert_eq!(
            normalize_github_url("https://github.com/user/repo"),
            "https://github.com/user/repo"
        );

        // HTTP upgrade to HTTPS
        assert_eq!(
            normalize_github_url("http://github.com/user/repo"),
            "https://github.com/user/repo"
        );

        // Trailing slash removal
        assert_eq!(
            normalize_github_url("https://github.com/user/repo/"),
            "https://github.com/user/repo"
        );
        assert_eq!(
            normalize_github_url("https://github.com/user/repo///"),
            "https://github.com/user/repo"
        );

        // .git suffix removal
        assert_eq!(
            normalize_github_url("https://github.com/user/repo.git"),
            "https://github.com/user/repo"
        );

        // Combined: trailing slash and .git
        assert_eq!(
            normalize_github_url("github.com/user/repo.git"),
            "https://github.com/user/repo"
        );

        // Whitespace trimming
        assert_eq!(
            normalize_github_url("  https://github.com/user/repo  "),
            "https://github.com/user/repo"
        );
    }

    #[test]
    fn test_glob_match() {
        // Exact match
        assert!(glob_match("ripgrep", "ripgrep"));

        // Trailing wildcard
        assert!(glob_match("ripgrep", "rip*"));
        assert!(glob_match("ripgrep", "ripgrep*"));
        assert!(glob_match("ab", "a*"));

        // Leading wildcard
        assert!(glob_match("ripgrep", "*grep"));
        assert!(glob_match("ripgrep", "*ripgrep"));
        assert!(glob_match("ab", "*b"));

        // Middle wildcard
        assert!(glob_match("ripgrep", "r*p"));
        assert!(glob_match("ripgrep", "rip*rep"));

        // Multiple wildcards
        assert!(glob_match("ripgrep", "r*p*p"));
        assert!(glob_match("ripgrep", "*i*g*"));
        assert!(glob_match("ab", "a*b*"));
        assert!(glob_match("abc", "a*b*c"));
        assert!(glob_match("aXbYc", "a*b*c"));

        // Character classes and single-char wildcards (as in `wenget del`)
        assert!(glob_match("x1tool", "x[12]*"));
        assert!(!glob_match("x3tool", "x[12]*"));
        assert!(glob_match("bat", "b?t"));
        assert!(is_glob("x[12]*") && is_glob("b?t") && !is_glob("ripgrep"));

        // Match all
        assert!(glob_match("ripgrep", "*"));
        assert!(glob_match("", "*"));

        // No match cases
        assert!(!glob_match("ripgrep", "rip"));
        assert!(!glob_match("ripgrep", "grep"));
        assert!(!glob_match("ripgrep", "bat*"));
        assert!(!glob_match("ripgrep", "*bat"));
        assert!(!glob_match("abc", "a*d*c"));

        // Edge cases
        assert!(glob_match("aaa", "a*a"));
        assert!(glob_match("abab", "*ab"));
        assert!(glob_match("abab", "ab*"));
    }
}
