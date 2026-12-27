//! Configuration management for wenget
//!
//! This module handles:
//! - Loading the installed set from per-package records
//! - Loading and saving buckets.json
//! - Loading and saving manifest-cache.json
//! - Directory initialization

use super::manifest::{InstalledSet, SourceManifest};
use super::paths::WenPaths;
use super::preferences::Preferences;
use super::store::InstalledStore;
use crate::core::bucket::BucketConfig;
use crate::core::cache::ManifestCache;
use anyhow::{Context, Result};

/// Configuration manager
pub struct Config {
    paths: WenPaths,
    preferences: Preferences,
}

impl Config {
    /// Create a new Config instance
    pub fn new() -> Result<Self> {
        // First, create a temporary WenPaths to get the config file path
        let temp_paths = WenPaths::new()?;
        let config_path = temp_paths.config_toml();

        // Load preferences, falling back to defaults when they are unreadable or invalid, so that
        // `config` and `repair` still run. The bin directory is kept if it can be: launchers of
        // installed packages are there
        let preferences = Preferences::load(&config_path).unwrap_or_else(|e| {
            log::warn!("{e:#}");
            log::warn!("Using default preferences until config.toml is fixed (wenget config)");
            Preferences {
                custom_bin_path: Preferences::recover_bin_path(&config_path),
                ..Preferences::default()
            }
        });
        let preferences = validated_or_default(preferences);

        // Create WenPaths with custom bin directory if specified
        let paths = WenPaths::new_with_custom_bin(preferences.custom_bin_path.clone())?;

        Ok(Self { paths, preferences })
    }

    /// Create a Config instance backed by an explicit paths manager
    ///
    /// Intended for tests: `Config::new()` resolves the real `~/.wenget/`, so
    /// tests that call `init` or write package records would otherwise touch the
    /// developer's actual installed-package records.
    #[cfg(test)]
    pub fn with_paths(paths: WenPaths) -> Self {
        Self {
            paths,
            preferences: Preferences::default(),
        }
    }

    /// Get the paths manager
    pub fn paths(&self) -> &WenPaths {
        &self.paths
    }

    /// Get the preferences
    pub fn preferences(&self) -> &Preferences {
        &self.preferences
    }

    /// Initialize wenget (create directories if needed)
    pub fn init(&self) -> Result<()> {
        self.paths.init_dirs()?;

        Ok(())
    }

    /// Check if wenget is initialized
    pub fn is_initialized(&self) -> bool {
        self.paths.is_initialized()
    }

    /// A handle for reading and writing per-package records
    pub fn store(&self) -> InstalledStore {
        InstalledStore::new(self.paths.clone())
    }

    /// Load the set of installed packages from per-package records
    ///
    /// Migration from a legacy `installed.json`, quarantine of unparseable
    /// records, and skipping of future-version records all happen inside
    /// `InstalledStore::load`. Never initializes: an absent root simply means
    /// nothing is installed.
    pub fn load_installed(&self) -> Result<InstalledSet> {
        self.store().load()
    }

    /// Load bucket config
    pub fn load_buckets(&self) -> Result<BucketConfig> {
        let path = self.paths.buckets_json();
        BucketConfig::load(&path)
    }

    /// Save bucket config
    pub fn save_buckets(&self, config: &BucketConfig) -> Result<()> {
        let path = self.paths.buckets_json();
        config.save(&path)
    }

    /// Get or create bucket config
    pub fn get_or_create_buckets(&self) -> Result<BucketConfig> {
        if !self.is_initialized() {
            self.init()?;
        }
        self.load_buckets()
    }

    /// Load manifest cache
    pub fn load_cache(&self) -> Result<ManifestCache> {
        let path = self.paths.manifest_cache_json();
        ManifestCache::load(&path)
    }

    /// Save manifest cache
    pub fn save_cache(&self, cache: &ManifestCache) -> Result<()> {
        let path = self.paths.manifest_cache_json();
        cache.save(&path)
    }

    /// Mark the cache as expired, so the next use fetches the buckets again.
    ///
    /// The file stays: it holds the last good copy of a bucket that is down.
    pub fn invalidate_cache(&self) -> Result<()> {
        if !self.paths.manifest_cache_json().exists() {
            return Ok(());
        }
        let mut cache = self.load_cache()?;
        cache.last_updated = chrono::DateTime::UNIX_EPOCH;
        self.save_cache(&cache)
    }

    /// Get or rebuild manifest cache
    ///
    /// Returns the cache if valid, otherwise rebuilds it. A bucket that failed is asked again
    /// after an hour, on its own; the other buckets keep their cached copy.
    pub fn get_or_rebuild_cache(&self) -> Result<ManifestCache> {
        let cache = self.load_cache()?;

        // Check if cache is valid
        if !cache.is_valid() || cache.sources.is_empty() {
            return self.rebuild_cache();
        }
        if cache.sources.values().any(|info| info.retry_due()) {
            return self.fetch_buckets(true);
        }

        for (name, info) in &cache.sources {
            if info.failed_at.is_some() {
                log::warn!(
                    "Last fetch of {name} failed; run 'wenget bucket refresh' to try again now"
                );
            }
        }
        Ok(cache)
    }

    /// Force rebuild manifest cache from buckets only
    pub fn rebuild_cache(&self) -> Result<ManifestCache> {
        self.fetch_buckets(false)
    }

    /// Fetch every enabled bucket, or only the failed ones that are due (`retry_only`), and
    /// save the resulting cache
    fn fetch_buckets(&self, retry_only: bool) -> Result<ManifestCache> {
        use crate::core::bucket::Bucket;
        use crate::core::cache::build_cache_from_results;
        use crate::utils::HttpClient;
        use std::time::Duration;

        let bucket_config = self.get_or_create_buckets()?;
        let mut enabled_buckets: Vec<Bucket> = bucket_config
            .enabled_buckets()
            .into_iter()
            .cloned()
            .collect();
        // Highest priority first, then the order they were added
        enabled_buckets.sort_by_key(|b| std::cmp::Reverse(b.priority));

        if enabled_buckets.is_empty() {
            let cache = ManifestCache::new();
            self.save_cache(&cache)?;
            return Ok(cache);
        }

        let previous = self.load_cache().ok();
        let skip = |bucket: &Bucket| {
            let info = previous.as_ref().and_then(|p| p.bucket_info(&bucket.name));
            retry_only && info.is_some_and(|info| !info.retry_due())
        };

        type Fetched = (Bucket, Option<Result<SourceManifest>>);
        let results: Vec<Fetched> = std::thread::scope(|scope| {
            let handles: Vec<_> = enabled_buckets
                .into_iter()
                .map(|bucket| {
                    let skip = skip(&bucket);
                    scope.spawn(move || {
                        if skip {
                            return (bucket, None);
                        }
                        let name = bucket.name.clone();
                        let url = bucket.url.clone();
                        log::debug!("Fetching bucket '{}' from {}", name, url);

                        let fetch_result = (|| -> Result<SourceManifest> {
                            let http = HttpClient::with_timeout(Duration::from_secs(10))?;
                            let content = http
                                .get_text(&url)
                                .with_context(|| format!("Failed to fetch bucket from {}", url))?;
                            serde_json::from_str(&content).with_context(|| {
                                format!("Failed to parse bucket manifest from {}", url)
                            })
                        })();

                        (
                            Bucket {
                                name,
                                url,
                                enabled: bucket.enabled,
                                priority: bucket.priority,
                            },
                            Some(fetch_result),
                        )
                    })
                })
                .collect();

            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });

        let mut cache = build_cache_from_results(results, previous.as_ref());
        if let Some(previous) = previous.filter(|_| retry_only) {
            cache.last_updated = previous.last_updated; // the others were not refreshed
        }
        self.save_cache(&cache)?;
        Ok(cache)
    }
}

/// Return `preferences` if valid, otherwise warn and return the defaults, keeping a usable
/// bin directory. A bad `download_connections` resets only itself.
fn validated_or_default(mut preferences: Preferences) -> Preferences {
    if let Err(e) = preferences.validate_connections() {
        log::warn!("Invalid value in config.toml: {e}; using the default for it");
        preferences.download_connections = None;
    }
    match preferences.validate() {
        Ok(()) => preferences,
        Err(e) => {
            log::warn!("Invalid preferences in config.toml: {}", e);
            log::warn!("Using default preferences instead");
            Preferences {
                custom_bin_path: preferences.custom_bin_path.filter(|p| p.is_absolute()),
                ..Preferences::default()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    /// Build a Config rooted in a fresh temporary directory.
    ///
    /// The returned TempDir must stay alive for the duration of the test.
    fn create_test_config() -> (Config, TempDir) {
        let temp_dir = TempDir::new().unwrap();
        let config = Config::with_paths(WenPaths::with_root(temp_dir.path().to_path_buf()));
        (config, temp_dir)
    }

    #[test]
    fn test_invalid_preferences_fall_back_to_defaults() {
        let invalid = Preferences {
            custom_bin_path: Some(std::path::PathBuf::from("relative/bin")),
            ..Preferences::default()
        };
        assert!(validated_or_default(invalid).custom_bin_path.is_none());

        let valid = Preferences {
            custom_bin_path: Some(std::env::temp_dir()),
            ..Preferences::default()
        };
        assert!(validated_or_default(valid).custom_bin_path.is_some());
    }

    /// DL-1
    #[test]
    fn test_bad_download_connections_resets_only_itself() {
        let tmp = TempDir::new().unwrap();
        let file = tmp.path().join("config.toml");
        for n in ["0", "17", "300", "-1"] {
            let text = format!(
                "preferred_platform = \"x86_64-unknown-linux-musl\"\ndownload_connections = {n}\n"
            );
            fs::write(&file, text).unwrap();
            let got = validated_or_default(Preferences::load(&file).unwrap());
            assert_eq!(got.download_connections, None, "{n}");
            assert!(got.preferred_platform.is_some(), "{n}");
        }
    }

    #[test]
    fn test_config_creation() {
        let (config, _tmp) = create_test_config();
        assert!(config.paths().root().exists());
    }

    #[test]
    fn test_init() {
        let (config, _tmp) = create_test_config();
        config.init().unwrap();
        assert!(config.paths().root().exists());
        assert!(config.paths().apps_dir().exists());
    }

    /// A minimal, valid installed package for tests.
    fn sample_installed_package() -> crate::core::manifest::InstalledPackage {
        crate::core::manifest::InstalledPackage {
            schema_version: crate::core::manifest::CURRENT_SCHEMA_VERSION,
            repo_name: "ripgrep".to_string(),
            variant: None,
            version: "14.0.0".to_string(),
            platform: "linux-x86_64".to_string(),
            installed_at: chrono::Utc::now(),
            install_path: String::new(),
            executables: std::collections::HashMap::from([(
                "bin/rg".to_string(),
                "rg".to_string(),
            )]),
            source: crate::core::manifest::PackageSource::Bucket {
                name: "main".to_string(),
            },
            description: "search tool".to_string(),
            command_names: vec![],
            command_name: None,
            asset_name: "ripgrep-linux.tar.gz".to_string(),
            download_url: None,
        }
    }

    #[test]
    fn test_load_installed_reads_per_package_records() {
        let (config, tmp) = create_test_config();

        config
            .store()
            .save_package("ripgrep", &sample_installed_package())
            .unwrap();

        let set = config.load_installed().unwrap();
        assert!(set.get_package("ripgrep").is_some());
        assert!(
            !tmp.path().join("installed.json").exists(),
            "no global index is ever written"
        );
    }

    #[test]
    fn test_load_installed_does_not_initialize() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path().join("absent");
        let config = Config::with_paths(WenPaths::with_root(root.clone()));

        assert!(config.load_installed().unwrap().packages.is_empty());
        assert!(!root.exists(), "a read must not create the root");
    }

    #[test]
    fn test_is_initialized_ignores_installed_json() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path().join("fresh");
        let config = Config::with_paths(WenPaths::with_root(root.clone()));
        assert!(!config.is_initialized());

        config.init().unwrap();
        assert!(config.is_initialized());
        assert!(root.join("apps").exists());
        assert!(
            !root.join("installed.json").exists(),
            "init no longer creates a global index"
        );
    }
}
