//! GitHub provider implementation

use crate::core::manifest::RepoMeta;
use crate::core::{BinaryAsset, BinarySelector, Package, PlatformBinary};
use crate::utils::http::is_not_found;
use crate::utils::HttpClient;
use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::HashMap;

/// GitHub API base URL; `WENGET_GITHUB_API` overrides it (test hook for local fixtures)
pub fn api_base() -> String {
    std::env::var("WENGET_GITHUB_API")
        .ok()
        .filter(|u| !u.trim().is_empty())
        .map(|u| u.trim_end_matches('/').to_string())
        .unwrap_or_else(|| "https://api.github.com".to_string())
}

/// GitHub provider
#[derive(Clone)]
pub struct GitHubProvider {
    http: HttpClient,
}

impl GitHubProvider {
    /// Create a new GitHub provider, authenticated when `GITHUB_TOKEN` is set
    pub fn new() -> Result<Self> {
        // GITHUB_TOKEN raises the API limit from 60 to 5000 requests/hour
        let token = std::env::var("GITHUB_TOKEN")
            .ok()
            .filter(|t| !t.trim().is_empty());
        Self::with_token(token)
    }

    /// Create a new GitHub provider with optional token for authentication
    pub fn with_token(token: Option<String>) -> Result<Self> {
        Ok(Self {
            http: HttpClient::with_token(token)?,
        })
    }

    /// Parse GitHub URL to extract owner and repo
    ///
    /// Supports:
    /// - https://github.com/owner/repo
    /// - https://github.com/owner/repo/
    /// - https://github.com/owner/repo.git
    pub fn parse_github_url(url: &str) -> Option<(String, String)> {
        let url = url.trim_end_matches('/').trim_end_matches(".git");

        let parts: Vec<&str> = url
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .trim_start_matches("github.com/")
            .split('/')
            .collect();

        if parts.len() >= 2 {
            Some((parts[0].to_string(), parts[1].to_string()))
        } else {
            None
        }
    }

    /// Fetch latest release from GitHub API
    pub fn fetch_latest_release(&self, owner: &str, repo: &str) -> Result<GitHubRelease> {
        let url = format!("{}/repos/{}/{}/releases/latest", api_base(), owner, repo);

        self.http
            .get_json(&url)
            .with_context(|| format!("Failed to fetch latest release for {}/{}", owner, repo))
    }

    /// Whether the repository has a published prerelease among its newest releases
    pub fn has_prerelease(&self, owner: &str, repo: &str) -> Result<bool> {
        let url = format!(
            "{}/repos/{owner}/{repo}/releases?per_page=30&page=1",
            api_base()
        );
        let releases: Vec<GitHubRelease> = self
            .http
            .get_json(&url)
            .with_context(|| format!("Failed to list the releases of {owner}/{repo}"))?;
        Ok(releases.iter().any(|r| r.prerelease && !r.draft))
    }

    /// Fetch a specific release by tag from GitHub API
    pub fn fetch_release_by_tag(
        &self,
        owner: &str,
        repo: &str,
        tag: &str,
    ) -> Result<GitHubRelease> {
        // Try with 'v' prefix if not present
        let tags_to_try = if tag.starts_with('v') {
            vec![tag.to_string(), tag.trim_start_matches('v').to_string()]
        } else {
            vec![format!("v{}", tag), tag.to_string()]
        };

        let mut not_found = None;
        for try_tag in tags_to_try {
            let url = format!(
                "{}/repos/{}/{}/releases/tags/{}",
                api_base(),
                owner,
                repo,
                try_tag
            );

            match self.http.get_json(&url) {
                Ok(release) => return Ok(release),
                Err(e) if is_not_found(&e) => not_found = Some(e),
                Err(e) => {
                    return Err(
                        e.context(format!("Failed to fetch version '{tag}' of {owner}/{repo}"))
                    )
                }
            }
        }

        let e = not_found.expect("at least one tag was tried");
        Err(e.context(format!("Version '{tag}' not found for {owner}/{repo}")))
    }

    /// The latest version tags of a repository that have something to install, newest first.
    ///
    /// Prereleases are given only when there is no stable release among the ones looked at.
    pub fn fetch_version_tags(&self, repo_url: &str) -> Result<Vec<String>> {
        // One release can list hundreds of assets, so pages are small and few
        const PER_PAGE: usize = 30;
        const MAX_PAGES: usize = 3;
        const MAX_TAGS: usize = 10;

        let (owner, repo) = Self::parse_github_url(repo_url)
            .ok_or_else(|| anyhow::anyhow!("Invalid GitHub URL: {}", repo_url))?;
        let (mut stable, mut prereleases) = (Vec::new(), Vec::new());
        for page in 1..=MAX_PAGES {
            let url = format!(
                "{}/repos/{owner}/{repo}/releases?per_page={PER_PAGE}&page={page}",
                api_base()
            );
            let releases: Vec<GitHubRelease> = self
                .http
                .get_json(&url)
                .with_context(|| format!("Failed to list the versions of {owner}/{repo}"))?;
            let is_last = releases.len() < PER_PAGE;
            for release in releases {
                if release.draft || Self::extract_platform_binaries(&release.assets).is_empty() {
                    continue;
                }
                let tags = if release.prerelease {
                    &mut prereleases
                } else {
                    &mut stable
                };
                tags.push(release.tag_name);
            }
            if is_last || stable.len() >= MAX_TAGS {
                break;
            }
        }

        let mut tags = if stable.is_empty() {
            prereleases
        } else {
            stable
        };
        tags.truncate(MAX_TAGS);
        Ok(tags)
    }

    /// Get repository information
    pub fn fetch_repo_info(&self, owner: &str, repo: &str) -> Result<GitHubRepo> {
        let url = format!("{}/repos/{}/{}", api_base(), owner, repo);

        self.http
            .get_json(&url)
            .with_context(|| format!("Failed to fetch repo info for {}/{}", owner, repo))
    }

    /// Fetch latest version for a repository
    pub fn fetch_latest_version(&self, repo_url: &str) -> Result<String> {
        let (owner, repo) = Self::parse_github_url(repo_url)
            .ok_or_else(|| anyhow::anyhow!("Invalid GitHub URL: {}", repo_url))?;
        let release = self.fetch_latest_release(&owner, &repo)?;
        Ok(release.tag_name.trim_start_matches('v').to_string())
    }

    /// Fetch package information for `version` (latest when `None`).
    ///
    /// When `meta` is given its description/license are reused and only the release is
    /// fetched (1 API call); otherwise the repository info is fetched too (2 calls).
    pub fn fetch_package(
        &self,
        url: &str,
        version: Option<&str>,
        meta: Option<RepoMeta>,
    ) -> Result<Package> {
        log::debug!("Fetching package from: {} (version: {:?})", url, version);

        let (owner, repo) = Self::parse_github_url(url)
            .ok_or_else(|| anyhow::anyhow!("Invalid GitHub URL: {}", url))?;

        let release = match version {
            Some(v) => self.fetch_release_by_tag(&owner, &repo, v)?,
            None => self.fetch_latest_release(&owner, &repo)?,
        };
        let label = version.unwrap_or("latest");

        if release.assets.is_empty() {
            anyhow::bail!(
                "No binary assets found in release {} for {}/{}",
                label,
                owner,
                repo
            );
        }

        let platforms = Self::extract_platform_binaries(&release.assets);
        if platforms.is_empty() {
            anyhow::bail!(
                "No matching binaries found for any platform in {}/{} (version: {})",
                owner,
                repo,
                label
            );
        }

        let meta = match meta {
            Some(m) => m,
            None => {
                let info = self.fetch_repo_info(&owner, &repo)?;
                RepoMeta {
                    name: repo.clone(),
                    description: info.description.unwrap_or_else(|| repo.clone()),
                    homepage: Some(info.html_url),
                    license: info.license.map(|l| l.name),
                }
            }
        };

        let version = release.tag_name.trim_start_matches('v').to_string();
        log::debug!(
            "✓ Found {} v{} with {} platform(s)",
            meta.name,
            version,
            platforms.len()
        );

        Ok(Package {
            name: meta.name,
            description: meta.description,
            repo: url.to_string(),
            homepage: meta.homepage,
            license: meta.license,
            version: Some(version),
            platforms,
        })
    }

    /// Convert GitHub release assets to platform binaries map
    ///
    /// This is the shared logic used by both `fetch_package` and bucket manifest generation.
    /// Returns a map where each platform can have MULTIPLE binaries (Vec<PlatformBinary>).
    pub fn extract_platform_binaries(
        assets: &[GitHubAsset],
    ) -> HashMap<String, Vec<PlatformBinary>> {
        // Convert GitHub assets to BinaryAsset
        let binary_assets: Vec<BinaryAsset> = assets
            .iter()
            .map(|a| BinaryAsset {
                name: a.name.clone(),
                url: a.browser_download_url.clone(),
                size: a.size,
            })
            .collect();

        // Extract platforms using BinarySelector (now returns Vec<BinaryAsset> per platform)
        let platform_map = BinarySelector::extract_platforms(&binary_assets);

        // GitHub's own per-asset digest, keyed by URL; only sha256 is verifiable
        let digests: HashMap<&str, &str> = assets
            .iter()
            .filter_map(|a| {
                let d = a.digest.as_deref()?;
                d.starts_with("sha256:")
                    .then_some((a.browser_download_url.as_str(), d))
            })
            .collect();

        // Convert to Vec<PlatformBinary> map
        platform_map
            .into_iter()
            .map(|(platform_id, assets_vec)| {
                let binaries: Vec<PlatformBinary> = assets_vec
                    .into_iter()
                    .map(|asset| PlatformBinary {
                        checksum: digests.get(asset.url.as_str()).map(|d| d.to_string()),
                        url: asset.url,
                        size: asset.size,
                        asset_name: asset.name, // NEW: Store original asset filename
                    })
                    .collect();
                (platform_id, binaries)
            })
            .collect()
    }
}

impl Default for GitHubProvider {
    fn default() -> Self {
        Self::new().expect("Failed to create GitHub provider")
    }
}

// GitHub API response structures

/// GitHub release information
#[derive(Debug, Deserialize)]
pub struct GitHubRelease {
    /// Release tag name (e.g., "v1.0.0")
    pub tag_name: String,
    /// Release assets (downloadable files)
    pub assets: Vec<GitHubAsset>,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub draft: bool,
}

/// GitHub release asset (downloadable file)
#[derive(Debug, Deserialize)]
pub struct GitHubAsset {
    /// Asset filename
    pub name: String,
    /// Direct download URL
    pub browser_download_url: String,
    /// File size in bytes
    pub size: u64,
    /// Release API digest (`sha256:<hex>`), when GitHub reports one
    #[serde(default)]
    pub digest: Option<String>,
}

/// GitHub repository information
#[derive(Debug, Deserialize)]
pub struct GitHubRepo {
    /// Repository name
    pub name: String,
    /// Repository description
    pub description: Option<String>,
    /// Repository URL
    pub html_url: String,
    /// Homepage URL (if set)
    pub homepage: Option<String>,
    /// License information
    pub license: Option<GitHubLicense>,
}

/// GitHub license information
#[derive(Debug, Deserialize)]
pub struct GitHubLicense {
    /// License name (e.g., "MIT License")
    pub name: String,
    /// SPDX identifier (e.g., "MIT")
    pub spdx_id: Option<String>,
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_github_digest_becomes_checksum() {
        let asset = |name: &str, digest: Option<&str>| GitHubAsset {
            name: name.to_string(),
            browser_download_url: format!("https://github.com/o/r/releases/download/v1/{name}"),
            size: 1,
            digest: digest.map(str::to_string),
        };
        let map = GitHubProvider::extract_platform_binaries(&[
            asset("tool-x86_64-unknown-linux-gnu.tar.gz", Some("sha256:abc")),
            asset("tool-aarch64-apple-darwin.tar.gz", Some("sha512:zzz")),
        ]);
        let all: Vec<_> = map.values().flatten().collect();
        let sum = |n: &str| {
            all.iter()
                .find(|b| b.asset_name == n)
                .unwrap()
                .checksum
                .clone()
        };
        assert_eq!(
            sum("tool-x86_64-unknown-linux-gnu.tar.gz").as_deref(),
            Some("sha256:abc")
        );
        assert_eq!(sum("tool-aarch64-apple-darwin.tar.gz"), None);
    }

    use super::*;

    #[test]
    fn test_parse_github_url() {
        let result = GitHubProvider::parse_github_url("https://github.com/user/repo");
        assert!(result.is_some());
        let (owner, repo) = result.unwrap();
        assert_eq!(owner, "user");
        assert_eq!(repo, "repo");

        let result = GitHubProvider::parse_github_url("https://github.com/user/repo/");
        assert!(result.is_some());
        let (owner, repo) = result.unwrap();
        assert_eq!(owner, "user");
        assert_eq!(repo, "repo");

        let result = GitHubProvider::parse_github_url("https://github.com/user/repo.git");
        assert!(result.is_some());
        let (owner, repo) = result.unwrap();
        assert_eq!(owner, "user");
        assert_eq!(repo, "repo");

        // Invalid URL
        let result = GitHubProvider::parse_github_url("https://github.com/user");
        assert!(result.is_none());
    }

    #[test]
    #[ignore] // Requires network access
    fn test_fetch_package() {
        let provider = GitHubProvider::new().unwrap();
        // Test with a real repo that has releases
        let result = provider.fetch_package("https://github.com/BurntSushi/ripgrep", None, None);
        assert!(result.is_ok());
    }
}
