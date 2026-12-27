//! Manifest cache management for wenget
//!
//! The cache fetches and merges bucket sources into a unified view.
//! This reduces GitHub API calls and improves performance.

use crate::core::bucket::Bucket;
use crate::core::manifest::{Package, PackageSource, ScriptItem, SourceManifest};
use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;

/// Package with source information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedPackage {
    /// The package data
    #[serde(flatten)]
    pub package: Package,

    /// Source origin
    pub source: PackageSource,
}

/// Script with source information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedScript {
    /// The script data
    #[serde(flatten)]
    pub script: ScriptItem,

    /// Source origin
    pub source: PackageSource,
}

/// Source information in cache
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedSourceInfo {
    /// Source type
    #[serde(flatten)]
    pub source: PackageSource,

    /// Position among the configured buckets; the lowest wins when a name is in several
    #[serde(default)]
    pub rank: usize,

    /// Number of packages from this source
    pub package_count: usize,

    /// Last fetch time (for buckets)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_fetched: Option<DateTime<Utc>>,

    /// When the latest fetch failed; the packages, if any, are then from `last_fetched`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed_at: Option<DateTime<Utc>>,

    /// Bucket URL (for buckets)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// Manifest cache view
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestCache {
    /// Cache format version
    pub version: String,

    /// Last update timestamp
    pub last_updated: DateTime<Utc>,

    /// Time-to-live in seconds
    #[serde(default = "default_ttl")]
    pub ttl_seconds: i64,

    /// Source information
    pub sources: HashMap<String, CachedSourceInfo>,

    /// Cached packages (key: `entry_key` of bucket and repo URL)
    pub packages: HashMap<String, CachedPackage>,

    /// Cached scripts (key: `entry_key` of bucket and script name)
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub scripts: HashMap<String, CachedScript>,
}

/// Map key of a cache entry: the same repo or script may be listed by several buckets
fn entry_key(source: &PackageSource, id: &str) -> String {
    format!("{}|{}", source.bucket_name().unwrap_or_default(), id)
}

/// How long to wait before asking an unreachable bucket again
const FAILED_RETRY_SECONDS: i64 = 3600;

impl CachedSourceInfo {
    /// Whether the last fetch failed long enough ago to try again
    pub fn retry_due(&self) -> bool {
        self.failed_at
            .is_some_and(|at| (Utc::now() - at).num_seconds() >= FAILED_RETRY_SECONDS)
    }
}

fn default_ttl() -> i64 {
    86400 // 24 hours
}

impl ManifestCache {
    /// Create a new empty cache
    pub fn new() -> Self {
        Self {
            version: "1.0".to_string(),
            last_updated: Utc::now(),
            ttl_seconds: default_ttl(),
            sources: HashMap::new(),
            packages: HashMap::new(),
            scripts: HashMap::new(),
        }
    }

    /// Load cache from file with automatic repair on parse errors
    pub fn load(path: &PathBuf) -> Result<Self> {
        use crate::core::repair::{
            print_repair_warning, try_parse_json, RepairAction, RepairSeverity,
        };

        // Handle missing file (existing behavior)
        if !path.exists() {
            return Ok(Self::new());
        }

        // Read file content
        let content = fs::read_to_string(path)
            .with_context(|| format!("Failed to read cache: {}", path.display()))?;

        // Try to parse JSON
        match try_parse_json::<Self>(&content, path) {
            Ok(mut cache) => {
                // Caches written by older versions use the bare repo URL or script name as key
                cache.packages = (cache.packages.into_values())
                    .map(|c| (entry_key(&c.source, &c.package.repo), c))
                    .collect();
                cache.scripts = (cache.scripts.into_values())
                    .map(|c| (entry_key(&c.source, &c.script.name), c))
                    .collect();
                Ok(cache)
            }
            Err(parse_error) => {
                log::warn!("Failed to parse manifest-cache.json: {}", parse_error);

                // Delete corrupted cache file
                let _ = fs::remove_file(path);

                // Notify user (informational - cache will be rebuilt automatically)
                let action = RepairAction::Rebuilt {
                    source: "configured buckets".to_string(),
                };
                print_repair_warning(
                    "manifest-cache.json",
                    &action,
                    RepairSeverity::Info,
                    Some("Cache will be rebuilt from buckets on next operation."),
                );

                // Return empty cache (will trigger rebuild)
                Ok(Self::new())
            }
        }
    }

    /// Save cache to file
    pub fn save(&self, path: &PathBuf) -> Result<()> {
        // Ensure parent directory exists
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).with_context(|| {
                format!("Failed to create cache directory: {}", parent.display())
            })?;
        }

        let content = serde_json::to_string(self).context("Failed to serialize cache")?;

        fs::write(path, content)
            .with_context(|| format!("Failed to write cache: {}", path.display()))
    }

    /// Check if cache is valid (not expired)
    pub fn is_valid(&self) -> bool {
        let age = Utc::now() - self.last_updated;
        age.num_seconds() < self.ttl_seconds
    }

    /// The cached state of a configured bucket; None when it is not configured (or disabled)
    pub fn bucket_info(&self, bucket: &str) -> Option<&CachedSourceInfo> {
        self.sources.get(&format!("bucket:{bucket}"))
    }

    /// Whether `bucket` is configured but its last fetch failed
    pub fn bucket_failed(&self, bucket: &str) -> bool {
        self.bucket_info(bucket)
            .is_some_and(|info| info.failed_at.is_some())
    }

    /// Add a package to cache
    pub fn add_package(&mut self, package: Package, source: PackageSource) {
        let key = entry_key(&source, &package.repo);
        self.packages.insert(key, CachedPackage { package, source });
    }

    /// Add a script to cache
    pub fn add_script(&mut self, script: ScriptItem, source: PackageSource) {
        let key = entry_key(&source, &script.name);
        self.scripts.insert(key, CachedScript { script, source });
    }

    /// Find a package by exact name, in `bucket` only when given, else in the bucket that
    /// comes first
    pub fn find_package(&self, name: &str, bucket: Option<&str>) -> Option<&CachedPackage> {
        self.packages
            .values()
            .filter(|c| c.package.name == name)
            .filter(|c| bucket.is_none() || c.source.bucket_name() == bucket)
            .min_by_key(|c| self.precedence(&c.source, &c.package.repo))
    }

    /// Find a script by name, with the same bucket rules as `find_package`
    pub fn find_script(&self, name: &str, bucket: Option<&str>) -> Option<&CachedScript> {
        self.scripts
            .values()
            .filter(|c| c.script.name == name)
            .filter(|c| bucket.is_none() || c.source.bucket_name() == bucket)
            .min_by_key(|c| self.precedence(&c.source, &c.script.name))
    }

    /// Packages for listings: a repo listed by several buckets appears once
    pub fn unique_packages(&self) -> Vec<&CachedPackage> {
        let mut packages: Vec<_> = self.packages.values().collect();
        packages.sort_by_key(|c| self.precedence(&c.source, &c.package.repo));
        let mut seen = HashSet::new();
        packages.retain(|c| seen.insert(c.package.repo.as_str()));
        packages
    }

    /// Scripts for listings: a name listed by several buckets appears once
    pub fn unique_scripts(&self) -> Vec<&CachedScript> {
        let mut scripts: Vec<_> = self.scripts.values().collect();
        scripts.sort_by_key(|c| self.precedence(&c.source, &c.script.name));
        let mut seen = HashSet::new();
        scripts.retain(|c| seen.insert(c.script.name.as_str()));
        scripts
    }

    /// Sort key putting the first configured bucket first; bucket name and `id` break ties
    fn precedence<'a>(&self, source: &'a PackageSource, id: &'a str) -> (usize, &'a str, &'a str) {
        let bucket = source.bucket_name().unwrap_or_default();
        let rank = self.bucket_info(bucket).map_or(usize::MAX, |i| i.rank);
        (rank, bucket, id)
    }
}

impl Default for ManifestCache {
    fn default() -> Self {
        Self::new()
    }
}

/// Build a cache from per-bucket fetch results, given in order of precedence
///
/// A bucket whose fetch failed keeps its packages and scripts from `previous` (the last good
/// copy) instead of vanishing, and is marked with `failed_at`; a copy fetched from another URL
/// belongs to another bucket that had this name, and is dropped. A bucket that was not fetched
/// (`None`) keeps everything from `previous`.
pub fn build_cache_from_results(
    buckets_with_results: Vec<(Bucket, Option<Result<SourceManifest>>)>,
    previous: Option<&ManifestCache>,
) -> ManifestCache {
    let mut cache = ManifestCache::new();
    cache.last_updated = Utc::now();

    for (rank, (bucket, result)) in buckets_with_results.into_iter().enumerate() {
        let source_key = format!("bucket:{}", bucket.name);
        let now = Utc::now();

        match result {
            Some(Ok(manifest)) => {
                let package_count = manifest.packages.len();
                let script_count = manifest.scripts.len();
                let total_count = package_count + script_count;

                for package in manifest.packages {
                    cache.add_package(
                        package,
                        PackageSource::Bucket {
                            name: bucket.name.clone(),
                        },
                    );
                }

                for script in manifest.scripts {
                    cache.add_script(
                        script,
                        PackageSource::Bucket {
                            name: bucket.name.clone(),
                        },
                    );
                }

                cache.sources.insert(
                    source_key,
                    CachedSourceInfo {
                        source: PackageSource::Bucket {
                            name: bucket.name.clone(),
                        },
                        rank,
                        package_count: total_count,
                        last_fetched: Some(now),
                        failed_at: None,
                        url: Some(bucket.url.clone()),
                    },
                );
            }
            unfetched => {
                let same_url = |prev: &&ManifestCache| {
                    let url = prev.bucket_info(&bucket.name).and_then(|i| i.url.as_ref());
                    url.is_none_or(|url| *url == bucket.url)
                };
                if let Some(prev) = previous.filter(same_url) {
                    carry_over_bucket(&mut cache, prev, &bucket.name);
                }
                let info = cache
                    .sources
                    .entry(source_key)
                    .or_insert_with(|| CachedSourceInfo {
                        source: PackageSource::Bucket {
                            name: bucket.name.clone(),
                        },
                        rank,
                        package_count: 0,
                        last_fetched: None,
                        failed_at: None,
                        url: Some(bucket.url.clone()),
                    });
                info.rank = rank;
                if let Some(Err(e)) = unfetched {
                    log::warn!("Failed to fetch bucket '{}': {}", bucket.name, e);
                    info.failed_at = Some(now);
                }
            }
        }
    }

    cache
}

/// Copy one bucket's entries from `prev` into `cache`
fn carry_over_bucket(cache: &mut ManifestCache, prev: &ManifestCache, name: &str) {
    for (key, cp) in &prev.packages {
        if cp.source.bucket_name() == Some(name) {
            cache.packages.insert(key.clone(), cp.clone());
        }
    }
    for (key, cs) in &prev.scripts {
        if cs.source.bucket_name() == Some(name) {
            cache.scripts.insert(key.clone(), cs.clone());
        }
    }
    if let Some(info) = prev.bucket_info(name) {
        cache.sources.insert(format!("bucket:{name}"), info.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn test_cache_new() {
        let cache = ManifestCache::new();
        assert_eq!(cache.version, "1.0");
        assert_eq!(cache.packages.len(), 0);
        assert_eq!(cache.sources.len(), 0);
    }

    #[test]
    fn test_add_package() {
        let mut cache = ManifestCache::new();

        let package = Package {
            name: "test".to_string(),
            description: "Test package".to_string(),
            repo: "https://github.com/test/test".to_string(),
            homepage: None,
            license: None,
            version: None,
            platforms: HashMap::new(),
        };

        let source = PackageSource::Bucket {
            name: "test-bucket".to_string(),
        };
        cache.add_package(package.clone(), source.clone());
        assert_eq!(cache.packages.len(), 1);

        let cached = cache.find_package("test", None).unwrap();
        assert_eq!(cached.package.name, "test");
        assert_eq!(cached.source, source);
    }

    #[test]
    fn test_is_valid() {
        let mut cache = ManifestCache::new();

        // Fresh cache should be valid
        assert!(cache.is_valid());

        // Expired cache should be invalid
        cache.last_updated = Utc::now() - chrono::Duration::days(2);
        assert!(!cache.is_valid());
    }

    fn bucket(name: &str) -> Bucket {
        Bucket {
            name: name.to_string(),
            url: format!("https://example.com/{name}.json"),
            enabled: true,
            priority: 0,
        }
    }

    fn manifest(names: &[&str]) -> SourceManifest {
        serde_json::from_value(serde_json::json!({
            "packages": names.iter().map(|n| serde_json::json!({
                "name": n, "description": "", "repo": format!("https://github.com/t/{n}"),
                "platforms": {}
            })).collect::<Vec<_>>()
        }))
        .unwrap()
    }

    #[test]
    fn failed_bucket_keeps_previous_packages_and_is_marked() {
        let good = build_cache_from_results(
            vec![
                (bucket("a"), Some(Ok(manifest(&["x"])))),
                (bucket("b"), Some(Ok(manifest(&["y"])))),
            ],
            None,
        );
        assert!(good.is_valid());

        let next = build_cache_from_results(
            vec![
                (bucket("a"), Some(Err(anyhow::anyhow!("HTTP 503")))),
                (bucket("b"), Some(Ok(manifest(&["y", "z"])))),
            ],
            Some(&good),
        );
        assert!(
            next.find_package("x", Some("a")).is_some(),
            "failed bucket a keeps its last good copy"
        );
        assert!(next.find_package("z", None).is_some());
        assert!(next.bucket_failed("a") && !next.bucket_failed("b"));
        assert!(next.bucket_info("a").unwrap().last_fetched.is_some());
        assert!(next.is_valid(), "the other buckets stay usable");
        assert!(!next.bucket_info("a").unwrap().retry_due(), "just tried");
    }

    #[test]
    fn failed_bucket_without_previous_is_empty() {
        let next =
            build_cache_from_results(vec![(bucket("a"), Some(Err(anyhow::anyhow!("503"))))], None);
        assert!(next.packages.is_empty());
        assert!(next.bucket_failed("a"));
    }

    #[test]
    fn first_bucket_wins_unless_one_is_named() {
        let named = |version: &str| {
            let mut m = manifest(&["x"]);
            m.packages[0].version = Some(version.to_string());
            m
        };
        let cache = build_cache_from_results(
            vec![
                (bucket("zeta"), Some(Ok(named("1")))),
                (bucket("alpha"), Some(Ok(named("2")))),
            ],
            None,
        );
        let version = |b| {
            let found = cache.find_package("x", b)?;
            found.package.version.as_deref()
        };
        assert_eq!(version(None), Some("1"));
        assert_eq!(version(Some("alpha")), Some("2"));
        assert_eq!(version(Some("gone")), None);
        assert_eq!(cache.unique_packages().len(), 1);
    }

    #[test]
    fn cache_keyed_by_repo_from_an_older_version_still_loads() {
        let mut cache =
            build_cache_from_results(vec![(bucket("a"), Some(Ok(manifest(&["x"]))))], None);
        let entry = cache.packages.drain().next().unwrap().1;
        let (package, source) = (entry.package.clone(), entry.source.clone());
        cache.packages.insert(package.repo.clone(), entry);
        let mut json = serde_json::to_value(&cache).unwrap();
        let info = json["sources"]["bucket:a"].as_object_mut().unwrap();
        info.remove("rank").unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cache.json");
        fs::write(&path, json.to_string()).unwrap();

        let mut loaded = ManifestCache::load(&path).unwrap();
        assert!(loaded.find_package("x", Some("a")).is_some());
        loaded.add_package(package, source);
        assert_eq!(loaded.packages.len(), 1, "refreshed in place");
    }
}
