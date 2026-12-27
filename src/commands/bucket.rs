//! Bucket command implementation

use crate::cli::{BucketCommands, UpdateMode};
use crate::core::bucket::Bucket;
use crate::core::manifest::{Package, ScriptItem, ScriptPlatform, ScriptType};
use crate::core::Config;
use crate::providers::{GitHubProvider, GitHubRepo};
use crate::utils::http::is_not_found;
use crate::utils::HttpClient;
use anyhow::{Context, Result};
use colored::Colorize;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::thread;
use std::time::Duration;

/// Run bucket command
pub fn run(cmd: BucketCommands) -> Result<()> {
    match cmd {
        BucketCommands::Add { name, url } => run_add(name, url),
        BucketCommands::Del { names } => run_del(names),
        BucketCommands::List => run_list(),
        BucketCommands::Refresh => run_refresh(),
        BucketCommands::Create {
            repos_src,
            scripts_src,
            direct,
            output,
            token,
            update_mode,
        } => run_create(repos_src, scripts_src, direct, output, token, update_mode),
    }
}

/// Add a bucket
fn run_add(name: String, url: String) -> Result<()> {
    let config = Config::new()?;

    // Ensure wenget is initialized
    if !config.is_initialized() {
        config.init()?;
    }

    println!("{} bucket '{}'...\n", "Adding".cyan(), name);

    // Load bucket config
    let mut bucket_config = config.get_or_create_buckets()?;

    if let Some(existing) = bucket_config.buckets.iter().find(|b| b.name == name) {
        if existing.url != url {
            anyhow::bail!(
                "Bucket '{name}' already exists with another URL: {}",
                existing.url
            );
        }
        println!("{} Bucket '{}' is already added", "✓".green(), name);
        return Ok(());
    }

    // Create bucket
    let bucket = Bucket {
        name: name.clone(),
        url: url.clone(),
        enabled: true,
        priority: 100,
    };

    bucket_config.add_bucket(bucket);

    // Save config
    config.save_buckets(&bucket_config)?;

    println!("{} Bucket '{}' added", "✓".green(), name);
    println!("  URL: {}", url);

    // Invalidate cache so it will be rebuilt on next access
    config.invalidate_cache()?;

    println!();
    println!("{}", "Cache will be rebuilt on next command.".cyan());

    Ok(())
}

/// Delete buckets
fn run_del(names: Vec<String>) -> Result<()> {
    let config = Config::new()?;

    // Load bucket config
    let mut bucket_config = config.get_or_create_buckets()?;

    if names.is_empty() {
        println!("{}", "No bucket names provided".yellow());
        println!("Usage: wenget bucket del <name>...");
        return Ok(());
    }

    println!("{} bucket(s)...\n", "Deleting".cyan());

    let mut deleted = 0;
    let mut not_found = 0;

    for name in names {
        print!("  {} {} ... ", "Deleting".cyan(), name);

        if bucket_config.remove_bucket(&name) {
            println!("{}", "Deleted".green());
            deleted += 1;
        } else {
            println!("{}", "Not found".yellow());
            not_found += 1;
        }
    }

    // Save config
    config.save_buckets(&bucket_config)?;

    // Invalidate cache
    if deleted > 0 {
        config.invalidate_cache()?;
    }

    // Summary
    println!();
    println!("{}", "Summary:".bold());
    if deleted > 0 {
        println!("  {} {} bucket(s) deleted", "✓".green(), deleted);
    }
    if not_found > 0 {
        println!("  {} {} bucket(s) not found", "•".yellow(), not_found);
    }

    println!();
    println!("Total buckets: {}", bucket_config.buckets.len());

    if not_found > 0 {
        anyhow::bail!("{not_found} bucket(s) not found");
    }
    Ok(())
}

/// List buckets
fn run_list() -> Result<()> {
    let config = Config::new()?;

    // Load bucket config
    let bucket_config = config.get_or_create_buckets()?;

    if bucket_config.buckets.is_empty() {
        println!("{}", "No buckets configured".yellow());
        println!();
        println!("Add a bucket with: wenget bucket add <name> <url>");
        return Ok(());
    }

    // Print header
    println!("{}", "Configured buckets:".bold());
    println!();
    println!(
        "{:<20} {:<10} {}",
        "NAME".bold(),
        "STATUS".bold(),
        "URL".bold()
    );
    println!("{}", "─".repeat(80));

    // Print buckets
    for bucket in &bucket_config.buckets {
        let status = if bucket.enabled {
            "enabled".green()
        } else {
            "disabled".yellow()
        };

        println!(
            "{:<20} {:<18} {}",
            bucket.name.green(),
            status.to_string(),
            bucket.url
        );
    }

    println!();
    println!("Total: {} bucket(s)", bucket_config.buckets.len());

    Ok(())
}

/// Refresh cache from buckets
fn run_refresh() -> Result<()> {
    let config = Config::new()?;

    println!("{} manifest cache...\n", "Refreshing".cyan());

    // Force rebuild cache
    let cache = config.rebuild_cache()?;

    println!();
    println!("{}", "Summary:".bold());

    // Show source statistics
    let mut sources: Vec<_> = cache.sources.iter().collect();
    sources.sort_by_key(|(_, info)| info.rank);
    let mut failed = 0;
    for (source_name, info) in sources {
        if info.failed_at.is_none() {
            println!(
                "  {} {} - {} package(s)",
                "✓".green(),
                source_name,
                info.package_count
            );
            continue;
        }
        failed += 1;
        let kept = match info.last_fetched {
            Some(at) => format!(
                "keeping {} package(s) from {}",
                info.package_count,
                at.format("%Y-%m-%d %H:%M UTC")
            ),
            None => "no earlier copy to use".to_string(),
        };
        println!(
            "  {} {} - could not be fetched, {}",
            "✗".red(),
            source_name,
            kept
        );
    }

    println!();
    println!("Total packages in cache: {}", cache.packages.len());
    if failed > 0 {
        anyhow::bail!("{failed} bucket(s) could not be refreshed");
    }
    println!("{}", "Cache refreshed successfully!".green());

    Ok(())
}

/// Bucket manifest structure for output
#[derive(Debug, Clone, Serialize, Deserialize)]
struct BucketManifest {
    packages: Vec<Package>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    scripts: Vec<ScriptItem>,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_updated: Option<String>,
}

// ============================================================================
// Manifest Generator - Non-interactive batch processing
// ============================================================================

/// Rate limit delay between GitHub API requests (milliseconds)
const RATE_LIMIT_DELAY_MS: u64 = 1000;

// Gist API response structures (GitHub-specific, not shared with providers)

#[derive(Debug, Deserialize)]
struct GistFile {
    filename: String,
    raw_url: String,
}

#[derive(Debug, Deserialize)]
struct GistResponse {
    html_url: String,
    description: Option<String>,
    files: HashMap<String, GistFile>,
}

/// Manifest generator that processes source files and URLs
struct ManifestGenerator {
    http: HttpClient,
    github: GitHubProvider,
    packages: HashMap<String, Package>,
    scripts: HashMap<String, ScriptItem>,
}

impl ManifestGenerator {
    fn with_token(token: Option<String>) -> Result<Self> {
        Ok(Self {
            http: HttpClient::with_token(token.clone())?,
            github: GitHubProvider::with_token(token)?,
            packages: HashMap::new(),
            scripts: HashMap::new(),
        })
    }

    /// Load URLs from a source file (one URL per line, # for comments)
    fn load_sources(&self, file_path: &str) -> Result<Vec<String>> {
        let content = fs::read_to_string(file_path)
            .with_context(|| format!("Failed to read source file: {}", file_path))?;

        let urls: Vec<String> = content
            .lines()
            .map(|line| line.trim())
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .map(|line| line.to_string())
            .collect();

        Ok(urls)
    }

    /// Parse Gist URL to extract gist ID
    fn parse_gist_url(&self, url: &str) -> Option<String> {
        // https://gist.github.com/username/gist_id
        let url = url.trim_end_matches('/');
        if url.contains("gist.github.com") || url.contains("gist.githubusercontent.com") {
            let parts: Vec<&str> = url.split('/').collect();
            // Find the gist ID (last part that looks like a hex string)
            for part in parts.iter().rev() {
                if part.len() >= 20 && part.chars().all(|c| c.is_ascii_hexdigit()) {
                    return Some(part.to_string());
                }
            }
        }
        None
    }

    /// Check if URL is a raw script URL
    fn is_raw_script_url(&self, url: &str) -> bool {
        url.contains("raw.githubusercontent.com") || url.starts_with("https://raw.")
    }

    /// Check if URL is a GitHub repo URL
    fn is_github_repo_url(&self, url: &str) -> bool {
        url.contains("github.com/") && !url.contains("gist.") && !url.contains("raw.")
    }

    /// Check if URL is a Gist URL
    fn is_gist_url(&self, url: &str) -> bool {
        url.contains("gist.github.com") || url.contains("gist.githubusercontent.com")
    }

    /// Detect script type from filename extension
    fn detect_script_type(&self, filename: &str) -> Option<ScriptType> {
        let lower = filename.to_lowercase();
        if lower.ends_with(".ps1") {
            Some(ScriptType::PowerShell)
        } else if lower.ends_with(".sh") {
            Some(ScriptType::Bash)
        } else if lower.ends_with(".bat") || lower.ends_with(".cmd") {
            Some(ScriptType::Batch)
        } else if lower.ends_with(".py") {
            Some(ScriptType::Python)
        } else {
            None
        }
    }

    /// Detect script type from shebang line
    fn detect_script_type_from_content(&self, content: &str) -> Option<ScriptType> {
        let first_line = content.lines().next().unwrap_or("");
        if first_line.starts_with("#!") {
            let lower = first_line.to_lowercase();
            if lower.contains("bash") || lower.contains("/sh") {
                return Some(ScriptType::Bash);
            } else if lower.contains("python") {
                return Some(ScriptType::Python);
            } else if lower.contains("pwsh") || lower.contains("powershell") {
                return Some(ScriptType::PowerShell);
            }
        }
        None
    }

    /// Extract script name from filename (remove extension)
    fn extract_script_name(&self, filename: &str) -> String {
        let name = filename;
        for ext in &[".ps1", ".sh", ".bat", ".cmd", ".py"] {
            if let Some(stripped) = name.strip_suffix(ext) {
                return stripped.to_string();
            }
        }
        name.to_string()
    }

    /// Fetch package info from GitHub repo URL using shared GitHubProvider logic
    fn fetch_package(&mut self, url: &str) -> Result<()> {
        let (owner, repo) = GitHubProvider::parse_github_url(url)
            .ok_or_else(|| anyhow::anyhow!("Invalid GitHub URL: {}", url))?;

        print!("  {} {}/{}...", "Fetching".cyan(), owner, repo);

        // Fetch repo info using GitHubProvider
        let repo_info: GitHubRepo = match self.github.fetch_repo_info(&owner, &repo) {
            Ok(info) => info,
            Err(e) => {
                println!(" {} failed to fetch repo info", "✗".red());
                log::warn!("Failed to fetch repo info for {}/{}: {:#}", owner, repo, e);
                return Ok(());
            }
        };

        // Fetch latest release using GitHubProvider
        let release = match self.github.fetch_latest_release(&owner, &repo) {
            Ok(r) => r,
            Err(e) => {
                // A 404 only means that there is no stable release
                let prerelease = if is_not_found(&e) {
                    self.github.has_prerelease(&owner, &repo)
                } else {
                    Err(e)
                };
                match prerelease {
                    Ok(true) => println!(" {} only prereleases", "⚠".yellow()),
                    Ok(false) => println!(" {} no releases", "⚠".yellow()),
                    Err(e) => {
                        println!(" {} failed to fetch release", "✗".red());
                        log::warn!("Failed to fetch release for {}/{}: {:#}", owner, repo, e);
                    }
                }
                return Ok(());
            }
        };

        // Use shared platform extraction logic from GitHubProvider
        let platforms = GitHubProvider::extract_platform_binaries(&release.assets);

        if platforms.is_empty() {
            println!(" {} no binaries", "⚠".yellow());
            return Ok(());
        }

        let package = Package {
            name: repo_info.name.clone(),
            description: repo_info.description.clone().unwrap_or_default(),
            repo: repo_info.html_url.clone(),
            homepage: repo_info.homepage.clone().filter(|h| !h.is_empty()),
            license: repo_info.license.as_ref().and_then(|l| l.spdx_id.clone()),
            version: Some(release.tag_name.trim_start_matches('v').to_string()),
            platforms,
        };

        println!(" {} {} platform(s)", "✓".green(), package.platforms.len());

        // Merge with existing package if same name
        self.merge_package(package);

        Ok(())
    }

    /// Fetch scripts from Gist URL
    fn fetch_gist(&mut self, url: &str) -> Result<()> {
        let gist_id = self
            .parse_gist_url(url)
            .ok_or_else(|| anyhow::anyhow!("Invalid Gist URL: {}", url))?;

        print!("  {} gist/{}...", "Fetching".cyan(), &gist_id[..8]);

        // Create HTTP client without token for public gists
        // GitHub Actions GITHUB_TOKEN doesn't have gist read permission
        let gist_http = HttpClient::new()?;
        let gist_url = format!("https://api.github.com/gists/{}", gist_id);
        let gist: GistResponse = gist_http
            .get_json(&gist_url)
            .with_context(|| format!("Failed to fetch gist {}", gist_id))?;

        let mut script_count = 0;

        for file_info in gist.files.values() {
            if let Some(script_type) = self.detect_script_type(&file_info.filename) {
                let name = self.extract_script_name(&file_info.filename);

                let script = ScriptItem {
                    name: name.clone(),
                    description: gist.description.clone().unwrap_or_default(),
                    repo: gist.html_url.clone(),
                    platforms: {
                        let mut p = HashMap::new();
                        p.insert(
                            script_type,
                            ScriptPlatform {
                                url: file_info.raw_url.clone(),
                                checksum: None,
                            },
                        );
                        p
                    },
                    homepage: None,
                    license: None,
                };

                self.merge_script(script);
                script_count += 1;
            }
        }

        if script_count > 0 {
            println!(" {} {} script(s)", "✓".green(), script_count);
        } else {
            println!(" {} no scripts", "⚠".yellow());
        }

        Ok(())
    }

    /// Fetch script from raw URL
    fn fetch_raw_script(&mut self, url: &str) -> Result<()> {
        let filename = url.rsplit('/').next().unwrap_or("script");
        print!("  {} {}...", "Fetching".cyan(), filename);

        // Detect script type from filename first
        let script_type = if let Some(st) = self.detect_script_type(filename) {
            st
        } else {
            // Try to fetch content and detect from shebang
            match self.http.get_text(url) {
                Ok(content) => {
                    if let Some(st) = self.detect_script_type_from_content(&content) {
                        st
                    } else {
                        println!(" {} unknown type", "⚠".yellow());
                        return Ok(());
                    }
                }
                Err(e) => {
                    println!(" {} {}", "✗".red(), e);
                    return Ok(());
                }
            }
        };

        let name = self.extract_script_name(filename);

        // Try to extract repo URL from raw URL
        let repo = if let Some(caps) = url
            .strip_prefix("https://raw.githubusercontent.com/")
            .and_then(|s| s.split('/').take(2).collect::<Vec<_>>().into_iter().next())
        {
            format!("https://github.com/{}", caps)
        } else {
            url.to_string()
        };

        let script = ScriptItem {
            name: name.clone(),
            description: format!("{} script", script_type.display_name()),
            repo,
            platforms: {
                let mut p = HashMap::new();
                p.insert(
                    script_type.clone(),
                    ScriptPlatform {
                        url: url.to_string(),
                        checksum: None,
                    },
                );
                p
            },
            homepage: None,
            license: None,
        };

        println!(" {} {}", "✓".green(), script_type.display_name());
        self.merge_script(script);

        Ok(())
    }

    /// Process a local file (binary or script)
    fn process_local_file(&mut self, path: &str) -> Result<()> {
        let file_path = Path::new(path);
        if !file_path.exists() {
            println!("  {} {} (file not found)", "⚠".yellow(), path);
            return Ok(());
        }

        let filename = file_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown");

        print!("  {} {}...", "Processing".cyan(), filename);

        // Check if it's a script
        if let Some(script_type) = self.detect_script_type(filename) {
            let name = self.extract_script_name(filename);
            let abs_path = file_path
                .canonicalize()
                .unwrap_or_else(|_| file_path.to_path_buf());

            let script = ScriptItem {
                name: name.clone(),
                description: format!("Local {} script", script_type.display_name()),
                repo: format!("file://{}", abs_path.display()),
                platforms: {
                    let mut p = HashMap::new();
                    p.insert(
                        script_type.clone(),
                        ScriptPlatform {
                            url: format!("file://{}", abs_path.display()),
                            checksum: None,
                        },
                    );
                    p
                },
                homepage: None,
                license: None,
            };

            println!(" {} {} script", "✓".green(), script_type.display_name());
            self.merge_script(script);
        } else {
            // Treat as binary - need platform info
            println!(
                " {} local binaries require platform info (use -r with source file)",
                "⚠".yellow()
            );
        }

        Ok(())
    }

    /// Process a URL or path from --direct
    fn process_direct(&mut self, input: &str) -> Result<()> {
        if self.is_gist_url(input) {
            self.fetch_gist(input)?;
        } else if self.is_raw_script_url(input) {
            self.fetch_raw_script(input)?;
        } else if self.is_github_repo_url(input) {
            self.fetch_package(input)?;
        } else if Path::new(input).exists() {
            self.process_local_file(input)?;
        } else {
            println!("  {} {} (unknown format)", "⚠".yellow(), input);
        }
        Ok(())
    }

    /// Merge a package into the collection (combine platforms for same name)
    fn merge_package(&mut self, package: Package) {
        if let Some(existing) = self.packages.get_mut(&package.name) {
            // Merge platforms
            for (platform, binary) in package.platforms {
                existing.platforms.insert(platform, binary);
            }
            // Update description if empty
            if existing.description.is_empty() && !package.description.is_empty() {
                existing.description = package.description;
            }
        } else {
            self.packages.insert(package.name.clone(), package);
        }
    }

    /// Merge a script into the collection (combine platforms for same name)
    fn merge_script(&mut self, script: ScriptItem) {
        if let Some(existing) = self.scripts.get_mut(&script.name) {
            // Merge platforms
            for (script_type, platform) in script.platforms {
                existing.platforms.insert(script_type, platform);
            }
            // Update description if empty
            if existing.description.is_empty() && !script.description.is_empty() {
                existing.description = script.description;
            }
        } else {
            self.scripts.insert(script.name.clone(), script);
        }
    }

    /// Generate the manifest
    fn generate(
        &mut self,
        repos_src: Vec<String>,
        scripts_src: Vec<String>,
        direct: Vec<String>,
    ) -> Result<BucketManifest> {
        // Process repos source files
        if !repos_src.is_empty() {
            println!("\n{}", "Processing repository sources...".bold());
            for src_file in &repos_src {
                println!("  {} {}", "Loading".cyan(), src_file);
                let urls = self.load_sources(src_file)?;
                println!("    Found {} repositories", urls.len());

                for url in urls {
                    if let Err(e) = self.fetch_package(&url) {
                        println!("    {} {}: {}", "✗".red(), url, e);
                    }
                    thread::sleep(Duration::from_millis(RATE_LIMIT_DELAY_MS));
                }
            }
        }

        // Process scripts source files
        if !scripts_src.is_empty() {
            println!("\n{}", "Processing script sources...".bold());
            for src_file in &scripts_src {
                println!("  {} {}", "Loading".cyan(), src_file);
                let urls = self.load_sources(src_file)?;
                println!("    Found {} script URLs", urls.len());

                for url in urls {
                    let result = if self.is_gist_url(&url) {
                        self.fetch_gist(&url)
                    } else if self.is_raw_script_url(&url) {
                        self.fetch_raw_script(&url)
                    } else {
                        println!("    {} {} (unsupported format)", "⚠".yellow(), url);
                        Ok(())
                    };

                    if let Err(e) = result {
                        println!("    {} {}: {}", "✗".red(), url, e);
                    }
                    thread::sleep(Duration::from_millis(RATE_LIMIT_DELAY_MS));
                }
            }
        }

        // Process direct inputs
        if !direct.is_empty() {
            println!("\n{}", "Processing direct inputs...".bold());
            for input in &direct {
                if let Err(e) = self.process_direct(input) {
                    println!("    {} {}: {}", "✗".red(), input, e);
                }
                thread::sleep(Duration::from_millis(RATE_LIMIT_DELAY_MS));
            }
        }

        // Build manifest
        let manifest = BucketManifest {
            packages: self.packages.values().cloned().collect(),
            scripts: self.scripts.values().cloned().collect(),
            last_updated: Some(chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()),
        };

        Ok(manifest)
    }
}

/// Resolve the final manifest by handling overwrite or incremental merge if the output file exists
fn resolve_output_manifest(
    new_manifest: BucketManifest,
    output_path: &Path,
    update_mode: Option<UpdateMode>,
) -> Result<BucketManifest> {
    if !output_path.exists() {
        return Ok(new_manifest);
    }

    let mode = match update_mode {
        Some(m) => m,
        None => {
            // Interactive prompt
            use dialoguer::Select;
            let choice = Select::new()
                .with_prompt("Output file exists. How should it be updated?")
                .items(&[
                    "Overwrite (replace entire file)",
                    "Incremental (merge with existing)",
                ])
                .default(0)
                .interact()?;
            if choice == 0 {
                UpdateMode::Overwrite
            } else {
                UpdateMode::Incremental
            }
        }
    };

    match mode {
        UpdateMode::Overwrite => {
            println!("{}", "  Mode: Overwrite".yellow());
            Ok(new_manifest)
        }
        UpdateMode::Incremental => {
            println!("{}", "  Mode: Incremental merge".cyan());
            // Load existing manifest
            let existing_content = fs::read_to_string(output_path)?;
            let existing: BucketManifest = serde_json::from_str(&existing_content)
                .context("Failed to parse existing manifest")?;

            // Merge manifests
            Ok(merge_manifests(existing, new_manifest))
        }
    }
}

/// Print the generation summary, platform coverage, script types, and next steps
fn print_create_summary(manifest: &BucketManifest, output_file: &str) {
    println!();
    println!("{}", "═".repeat(60).green());
    println!("{}", "Manifest generated successfully!".green().bold());
    println!("{}", "═".repeat(60).green());
    println!();
    println!("  {} {}", "Output file:".bold(), output_file.cyan());
    println!(
        "  {} {} package(s), {} script(s)",
        "Contents:".bold(),
        manifest.packages.len(),
        manifest.scripts.len()
    );

    // Platform statistics
    if !manifest.packages.is_empty() {
        let mut platform_stats: HashMap<String, usize> = HashMap::new();
        for pkg in &manifest.packages {
            for platform in pkg.platforms.keys() {
                *platform_stats.entry(platform.clone()).or_insert(0) += 1;
            }
        }
        println!();
        println!("{}", "Platform coverage:".bold());
        let mut sorted: Vec<_> = platform_stats.iter().collect();
        sorted.sort_by_key(|(k, _)| k.as_str());
        for (platform, count) in sorted {
            println!("    {}: {} packages", platform, count);
        }
    }

    // Script type statistics
    if !manifest.scripts.is_empty() {
        let mut type_stats: HashMap<String, usize> = HashMap::new();
        for script in &manifest.scripts {
            for script_type in script.platforms.keys() {
                *type_stats
                    .entry(script_type.display_name().to_string())
                    .or_insert(0) += 1;
            }
        }
        println!();
        println!("{}", "Script types:".bold());
        for (script_type, count) in &type_stats {
            println!("    {}: {} scripts", script_type, count);
        }
    }

    println!();
    println!("{}", "Next steps:".bold());
    println!("  1. Upload the manifest to a GitHub repository");
    println!("  2. Get the raw URL of the manifest file");
    println!("  3. Add it as a bucket: wenget bucket add <name> <url>");
    println!();
}

/// Create a bucket manifest from source files or direct URLs
fn run_create(
    repos_src: Vec<String>,
    scripts_src: Vec<String>,
    direct: Vec<String>,
    output_path: Option<String>,
    token: Option<String>,
    update_mode: Option<UpdateMode>,
) -> Result<()> {
    // Validate inputs
    if repos_src.is_empty() && scripts_src.is_empty() && direct.is_empty() {
        println!("{}", "No input sources provided.".yellow());
        println!();
        println!("{}", "Usage:".bold());
        println!("  wenget bucket create -r sources_repos.txt -s sources_scripts.txt");
        println!("  wenget bucket create -d https://github.com/user/repo,https://gist.github.com/user/id");
        println!("  wenget bucket create -r repos.txt -d https://gist.github.com/user/id");
        println!();
        println!("{}", "Options:".bold());
        println!("  -r, --repos-src    Source file(s) with GitHub repo URLs");
        println!("  -s, --scripts-src  Source file(s) with Gist/script URLs");
        println!("  -d, --direct       Direct URLs or local paths (comma-separated)");
        println!("  -o, --output       Output file (default: manifest.json)");
        println!("  -t, --token        GitHub token for higher API rate limit");
        return Ok(());
    }

    // Try to get token from environment variable if not provided
    let auth_token = token.or_else(|| std::env::var("GITHUB_TOKEN").ok());

    if auth_token.is_some() {
        println!(
            "{}",
            "ℹ Using GitHub authentication (rate limit: 5000/hour)".cyan()
        );
    } else {
        println!(
            "{}",
            "ℹ Using unauthenticated requests (rate limit: 60/hour)".yellow()
        );
        println!(
            "{}",
            "  Tip: Use --token or set GITHUB_TOKEN env var for higher rate limit".dimmed()
        );
    }

    println!(
        "{}",
        "╔════════════════════════════════════════════════════════════╗"
            .bold()
            .cyan()
    );
    println!(
        "{}",
        "║           wenget Bucket Manifest Generator                 ║"
            .bold()
            .cyan()
    );
    println!(
        "{}",
        "╚════════════════════════════════════════════════════════════╝"
            .bold()
            .cyan()
    );

    let mut generator = ManifestGenerator::with_token(auth_token)?;
    let new_manifest = generator.generate(repos_src, scripts_src, direct)?;

    // Determine output path
    let output_file = output_path.unwrap_or_else(|| "manifest.json".to_string());
    let previous = fs::read_to_string(&output_file)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok());
    let final_manifest = stable_manifest(
        resolve_output_manifest(new_manifest, Path::new(&output_file), update_mode)?,
        previous,
    )?;

    // Serialize and write
    let json =
        serde_json::to_string_pretty(&final_manifest).context("Failed to serialize manifest")?;
    fs::write(&output_file, &json)
        .with_context(|| format!("Failed to write to {}", output_file))?;

    print_create_summary(&final_manifest, &output_file);

    Ok(())
}

/// Sort the entries by name, and keep the previous timestamp when nothing else changed, so that
/// regenerating a bucket only shows real changes
fn stable_manifest(
    mut manifest: BucketManifest,
    previous: Option<BucketManifest>,
) -> Result<BucketManifest> {
    manifest.packages.sort_by(|a, b| a.name.cmp(&b.name));
    manifest.scripts.sort_by(|a, b| a.name.cmp(&b.name));
    if let Some(previous) = previous {
        let current = manifest.last_updated.clone();
        manifest.last_updated = previous.last_updated.clone();
        if serde_json::to_value(&manifest)? != serde_json::to_value(&previous)? {
            manifest.last_updated = current;
        }
    }
    Ok(manifest)
}

/// Merge two manifests - keeps existing entries not in new manifest, updates/adds new entries
fn merge_manifests(mut existing: BucketManifest, new: BucketManifest) -> BucketManifest {
    use std::collections::HashSet;

    // Create hash sets for efficient lookups
    let new_package_names: HashSet<_> = new.packages.iter().map(|p| &p.name).collect();
    let new_script_names: HashSet<_> = new.scripts.iter().map(|s| &s.name).collect();

    // Keep existing packages not in new manifest
    existing
        .packages
        .retain(|p| !new_package_names.contains(&p.name));
    existing
        .scripts
        .retain(|s| !new_script_names.contains(&s.name));

    // Add all new packages and scripts
    existing.packages.extend(new.packages);
    existing.scripts.extend(new.scripts);

    // Update timestamp
    existing.last_updated = Some(chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string());

    existing
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn generator() -> ManifestGenerator {
        ManifestGenerator::with_token(None).unwrap()
    }

    fn package(name: &str, desc: &str, platform: &str) -> Package {
        serde_json::from_value(serde_json::json!({
            "name": name, "description": desc, "repo": format!("https://github.com/o/{name}"),
            "platforms": { platform: [{
                "url": "https://example.com/a.tar.gz", "size": 1, "asset_name": "a.tar.gz"
            }] }
        }))
        .unwrap()
    }

    fn script(name: &str, desc: &str, ty: &str) -> ScriptItem {
        serde_json::from_value(serde_json::json!({
            "name": name, "description": desc, "repo": "r",
            "platforms": { ty: { "url": "https://example.com/s" } }
        }))
        .unwrap()
    }

    fn manifest(packages: Vec<Package>, scripts: Vec<ScriptItem>) -> BucketManifest {
        let mut m: BucketManifest =
            serde_json::from_value(serde_json::json!({"packages": []})).unwrap();
        m.packages = packages;
        m.scripts = scripts;
        m
    }

    #[test]
    fn classifies_urls() {
        let g = generator();
        let gist = "https://gist.github.com/user/0123456789abcdef0123456789abcdef/";
        assert!(g.is_gist_url(gist));
        assert_eq!(
            g.parse_gist_url(gist).as_deref(),
            Some("0123456789abcdef0123456789abcdef")
        );
        assert_eq!(g.parse_gist_url("https://gist.github.com/user/short"), None);
        assert_eq!(
            g.parse_gist_url("https://github.com/o/0123456789abcdef01234"),
            None
        );

        let raw = "https://raw.githubusercontent.com/o/r/main/x.sh";
        assert!(g.is_raw_script_url(raw));
        assert!(!g.is_github_repo_url(raw));
        assert!(g.is_github_repo_url("https://github.com/sharkdp/fd"));
        assert!(!g.is_github_repo_url(gist));
        assert!(!g.is_gist_url("https://github.com/sharkdp/fd"));
    }

    #[test]
    fn detects_script_types() {
        let g = generator();
        assert_eq!(g.detect_script_type("A.PS1"), Some(ScriptType::PowerShell));
        assert_eq!(g.detect_script_type("a.sh"), Some(ScriptType::Bash));
        assert_eq!(g.detect_script_type("a.cmd"), Some(ScriptType::Batch));
        assert_eq!(g.detect_script_type("a.bat"), Some(ScriptType::Batch));
        assert_eq!(g.detect_script_type("a.py"), Some(ScriptType::Python));
        assert_eq!(g.detect_script_type("a.txt"), None);

        let c = |s| g.detect_script_type_from_content(s);
        assert_eq!(c("#!/bin/sh\necho"), Some(ScriptType::Bash));
        assert_eq!(c("#!/usr/bin/env bash"), Some(ScriptType::Bash));
        assert_eq!(c("#!/usr/bin/env python3"), Some(ScriptType::Python));
        assert_eq!(c("#!/usr/bin/env pwsh"), Some(ScriptType::PowerShell));
        assert_eq!(c("echo hi\n#!/bin/sh"), None);
        assert_eq!(c(""), None);

        assert_eq!(g.extract_script_name("tool.ps1"), "tool");
        assert_eq!(g.extract_script_name("my.tool.sh"), "my.tool");
        assert_eq!(g.extract_script_name("noext"), "noext");
    }

    #[test]
    fn load_sources_skips_comments_and_blanks() {
        let dir = TempDir::new().unwrap();
        let f = dir.path().join("src.txt");
        fs::write(
            &f,
            "# header\n\n  https://github.com/a/b  \n#x\nhttps://github.com/c/d\n",
        )
        .unwrap();
        let urls = generator().load_sources(f.to_str().unwrap()).unwrap();
        assert_eq!(urls, ["https://github.com/a/b", "https://github.com/c/d"]);
        assert!(generator().load_sources("/nonexistent/src.txt").is_err());
    }

    #[test]
    fn merge_combines_platforms_and_fills_description() {
        let mut g = generator();
        g.merge_package(package("fd", "", "linux-x86_64"));
        g.merge_package(package("fd", "find", "windows-x86_64"));
        g.merge_package(package("fd", "other", "macos-aarch64"));
        let fd = &g.packages["fd"];
        assert_eq!(fd.platforms.len(), 3);
        assert_eq!(fd.description, "find");

        g.merge_script(script("s", "", "bash"));
        g.merge_script(script("s", "desc", "powershell"));
        assert_eq!(g.scripts.len(), 1);
        assert_eq!(g.scripts["s"].platforms.len(), 2);
        assert_eq!(g.scripts["s"].description, "desc");
    }

    #[test]
    fn merge_manifests_replaces_same_names_and_keeps_others() {
        let existing = manifest(
            vec![
                package("fd", "old", "linux-x86_64"),
                package("rg", "keep", "linux-x86_64"),
            ],
            vec![script("s", "old", "bash")],
        );
        let new = manifest(vec![package("fd", "new", "linux-x86_64")], vec![]);
        let merged = merge_manifests(existing, new);
        let mut names: Vec<_> = merged
            .packages
            .iter()
            .map(|p| (&*p.name, &*p.description))
            .collect();
        names.sort();
        assert_eq!(names, [("fd", "new"), ("rg", "keep")]);
        assert_eq!(merged.scripts.len(), 1);
        assert!(merged.last_updated.is_some());
    }

    /// CM-15
    #[test]
    fn regenerating_the_same_input_gives_the_same_file() {
        let build = |names: &[&str], at: &str, previous: Option<&str>| {
            let mut g = generator();
            for name in names {
                for platform in ["windows-x86_64", "linux-x86_64", "macos-aarch64", "a", "b"] {
                    g.merge_package(package(name, "d", platform));
                }
                for ty in ["python", "bash", "powershell", "batch"] {
                    g.merge_script(script(name, "d", ty));
                }
            }
            let mut m = manifest(
                g.packages.into_values().collect(),
                g.scripts.into_values().collect(),
            );
            m.last_updated = Some(at.to_string());
            let previous = previous.map(|p| serde_json::from_str(p).unwrap());
            serde_json::to_string_pretty(&stable_manifest(m, previous).unwrap()).unwrap()
        };
        let first = build(&["c", "a", "b"], "monday", None);
        assert!(first.find("\"a\"") < first.find("\"b\""));
        assert!(first.find("\"linux-x86_64\"") < first.find("\"windows-x86_64\""));
        assert_eq!(build(&["b", "c", "a"], "tuesday", Some(&first)), first);

        let changed = build(&["a", "b", "c", "d"], "tuesday", Some(&first));
        assert!(changed.contains("tuesday"));
    }
}
