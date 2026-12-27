//! Update (Upgrade) command implementation

use crate::commands::add;
use crate::core::manifest::PackageSource;
use crate::core::manifest::RepoMeta;
use crate::core::version::{display_version, is_newer_version, should_update, v_version};
use crate::core::{Config, Package};
use crate::providers::GitHubProvider;
use anyhow::Result;
use colored::Colorize;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// Maximum number of concurrent GitHub API requests when checking for updates.
/// Capped to avoid hitting the unauthenticated rate limit (60 req/hour) too quickly.
const MAX_CONCURRENT_FETCHES: usize = 8;

/// A parallel fetch outcome: the repo name paired with its fetched package (or error).
type FetchResult = (String, Result<Package>);

/// A job descriptor for parallel package fetching: `(repo_name, repo_url, meta)`.
type FetchJob = (String, String, RepoMeta);

/// Snapshot of installed package source and version for an upgrade job.
type JobMeta = (PackageSource, String);

/// Fetch package info for many repos in parallel, showing a progress bar.
///
/// Each job is `(repo_name, repo_url)`. Returns `(repo_name, Result<Package>)` in the
/// same order as the input jobs so downstream processing stays deterministic. All HTTP
/// work happens on worker threads; the caller applies any cache mutations or prompts
/// sequentially on the main thread afterwards.
///
/// If `existing_pb` is provided, uses that progress bar instead of creating a new one.
/// The caller is responsible for finishing/clearing an externally provided bar.
fn parallel_fetch_packages(
    github: &GitHubProvider,
    jobs: Vec<FetchJob>,
    existing_pb: Option<&indicatif::ProgressBar>,
) -> Vec<FetchResult> {
    let total = jobs.len();
    if total == 0 {
        return Vec::new();
    }

    let pb = match existing_pb {
        Some(pb) => pb.clone(),
        None => {
            let pb = indicatif::ProgressBar::new(total as u64);
            pb.set_style(
                indicatif::ProgressStyle::with_template(
                    "{spinner:.cyan} [{bar:30.cyan/blue}] {pos}/{len} checking for updates...",
                )
                .unwrap()
                .progress_chars("=>-"),
            );
            pb
        }
    };

    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<Option<FetchResult>>> = Mutex::new((0..total).map(|_| None).collect());

    let workers = total.min(MAX_CONCURRENT_FETCHES);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            let github = github.clone();
            let jobs = &jobs;
            let next = &next;
            let results = &results;
            let pb = &pb;
            scope.spawn(move || loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= total {
                    break;
                }
                let (name, url, meta) = &jobs[i];
                // Metadata is known, so only the release is fetched (1 API call)
                let res = github.fetch_package(url, None, Some(meta.clone()));
                results.lock().unwrap()[i] = Some((name.clone(), res));
                pb.inc(1);
            });
        }
    });

    if existing_pb.is_none() {
        pb.finish_and_clear();
    }

    Mutex::into_inner(results)
        .unwrap()
        .into_iter()
        .map(|slot| slot.expect("every job slot is filled by a worker"))
        .collect()
}

/// Collect upgrade targets when updating all packages, or return None if already up-to-date.
fn resolve_all_targets(
    installed: &crate::core::InstalledSet,
    github: &GitHubProvider,
    cache: &mut crate::core::cache::ManifestCache,
) -> Result<Option<Vec<String>>> {
    // List upgradeable packages (also syncs latest package info into the cache)
    let (upgradeable, unchecked) = find_upgradeable(installed, github, cache);

    report_unchecked(&unchecked, upgradeable.is_empty())?;

    if upgradeable.is_empty() {
        println!("{}", "All packages are up to date".green());
        return Ok(None);
    }

    println!("{}", "Packages to upgrade:".bold());
    for (name, current, latest) in &upgradeable {
        println!(
            "  • {} {} -> {}",
            name,
            display_version(current).yellow(),
            display_version(latest).green()
        );
    }
    println!();

    Ok(Some(
        upgradeable.into_iter().map(|(name, _, _)| name).collect(),
    ))
}

/// Expand target names to include all installed variants when upgrading a repo.
///
/// Also returns the names that are not installed.
fn expand_upgrade_targets(
    installed: &crate::core::InstalledSet,
    to_upgrade: &[String],
) -> (Vec<String>, Vec<String>) {
    let mut expanded = Vec::new();
    let mut missing = Vec::new();
    for name in to_upgrade {
        // Check if this is a repo name or a specific variant
        if name.contains("::") {
            // Specific variant like "bun::baseline" — validate it exists
            if installed.is_installed(name) {
                expanded.push(name.clone());
            } else {
                eprintln!(
                    "{} '{}' is not installed, skipping (use 'wenget add' to install new packages)",
                    "Warning:".yellow(),
                    name
                );
                missing.push(name.clone());
            }
            continue;
        }

        // Find all installed variants of this repo
        let variants = installed.find_by_repo(name);
        if variants.is_empty() {
            if installed.is_installed(name) {
                // Standalone package or script
                expanded.push(name.clone());
            } else {
                eprintln!(
                    "{} '{}' is not installed, skipping (use 'wenget add' to install new packages)",
                    "Warning:".yellow(),
                    name
                );
                missing.push(name.clone());
            }
        } else {
            for (key, _pkg) in variants {
                expanded.push(key.clone());
            }
        }
    }
    (expanded, missing)
}

/// Filter out packages that are already up to date against the cache.
///
/// `refreshed` holds the repos whose cached version was just read from GitHub. Returns the
/// packages left to upgrade and those that could not be checked.
fn filter_up_to_date_targets(
    installed: &crate::core::InstalledSet,
    cache: &crate::core::cache::ManifestCache,
    refreshed: &HashSet<String>,
    expanded: Vec<String>,
) -> (Vec<String>, Vec<String>) {
    let mut filtered = Vec::new();
    let mut unchecked = Vec::new();
    for key in expanded {
        if let Some(inst_pkg) = installed.get_package(&key) {
            match &inst_pkg.source {
                PackageSource::Bucket { name: bucket } => {
                    if let Some(cached_pkg) = cache.find_package(&inst_pkg.repo_name, Some(bucket))
                    {
                        if let Some(cache_version) = &cached_pkg.package.version {
                            if is_newer_version(&inst_pkg.version, cache_version) {
                                filtered.push(key);
                            } else if cache.bucket_failed(bucket)
                                && !refreshed.contains(&inst_pkg.repo_name)
                            {
                                warn_nothing_reachable(&key);
                                unchecked.push(key);
                            } else {
                                println!(
                                    "  • {} {} is already up to date (latest: {})",
                                    inst_pkg.repo_name.bright_white(),
                                    v_version(&inst_pkg.version).dimmed(),
                                    display_version(cache_version).green()
                                );
                            }
                        } else {
                            filtered.push(key);
                        }
                    } else {
                        handle_no_bucket_answer(cache, &key, bucket, &mut unchecked);
                    }
                }
                PackageSource::Script { .. } => {
                    if let Some(bucket) = inst_pkg.source.bucket_name() {
                        if let Some(cached_script) =
                            cache.find_script(&inst_pkg.repo_name, Some(bucket))
                        {
                            if let Some((_, platform_info)) =
                                crate::installer::script::installable_script(&cached_script.script)
                            {
                                let cache_url = &platform_info.url;
                                let needs_update = match &inst_pkg.download_url {
                                    Some(installed_url) => installed_url != cache_url,
                                    None => true,
                                };
                                if needs_update {
                                    filtered.push(key);
                                } else if cache.bucket_failed(bucket) {
                                    handle_no_bucket_answer(cache, &key, bucket, &mut unchecked);
                                } else {
                                    println!(
                                        "  • {} (script) is already up to date",
                                        inst_pkg.repo_name.bright_white()
                                    );
                                }
                            } else {
                                filtered.push(key);
                            }
                        } else {
                            handle_no_bucket_answer(cache, &key, bucket, &mut unchecked);
                        }
                    } else {
                        print_no_update_source(&key);
                    }
                }
                PackageSource::DirectRepo { .. } if inst_pkg.source.github_url().is_none() => {
                    print_no_update_source(&key);
                }
                PackageSource::DirectRepo { .. } => {
                    // Checked live against its own repo by the add step
                    filtered.push(key);
                }
            }
        } else {
            filtered.push(key);
        }
    }
    (filtered, unchecked)
}

/// Handle an installed package or script whose bucket cannot say what the latest version is
///
/// Unchecked only when the bucket could not be fetched; a removed bucket, or one that dropped
/// the package, is a lasting state and only warns.
fn handle_no_bucket_answer(
    cache: &crate::core::cache::ManifestCache,
    name: &str,
    bucket: &str,
    unchecked: &mut Vec<String>,
) {
    let reason = if cache.bucket_failed(bucket) {
        unchecked.push(name.to_string());
        format!("{name} was not checked: bucket '{bucket}' could not be fetched")
    } else if cache.bucket_info(bucket).is_some() {
        format!("{name} is no longer in bucket '{bucket}', keeping the installed version")
    } else {
        format!("{name} was not checked: bucket '{bucket}' is not configured or is disabled")
    };
    eprintln!("{} {}", "Warning:".yellow(), reason);
}

/// Say that neither GitHub nor the bucket gave a current version
fn warn_nothing_reachable(name: &str) {
    eprintln!(
        "{} {} was not checked: neither GitHub nor its bucket could be reached",
        "Warning:".yellow(),
        name
    );
}

/// Name the packages that could not be checked: an error when there is nothing else to do,
/// so a failed check never reads as "up to date", else a warning
fn report_unchecked(unchecked: &[String], nothing_to_upgrade: bool) -> Result<()> {
    if unchecked.is_empty() {
        return Ok(());
    }
    let msg = format!(
        "Could not check {} package(s) for updates: {}",
        unchecked.len(),
        unchecked.join(", ")
    );
    if nothing_to_upgrade {
        anyhow::bail!("{msg}");
    }
    eprintln!("{} {}", "Warning:".yellow(), msg);
    Ok(())
}

/// Say why a named package that came from a local file or plain URL is left alone
fn print_no_update_source(name: &str) {
    println!(
        "  • {} was installed from a file or URL without releases, so it cannot be updated",
        name.bright_white()
    );
}

/// Fail for names that are not installed, once everything else is done
fn fail_missing(missing: &[String]) -> Result<()> {
    if !missing.is_empty() {
        anyhow::bail!("Not installed: {}", missing.join(", "));
    }
    Ok(())
}

/// Upgrade installed packages
pub fn run(
    names: Vec<String>,
    yes: bool,
    platform: Option<String>,
    skip_checksum: bool,
) -> Result<()> {
    // Check for wenget updates first
    if check_and_upgrade_self(yes, skip_checksum)? {
        // On Windows, exit after self-update to avoid shell instability
        return Ok(());
    }

    // wenget itself was just checked above; `self` is not a package name
    let asked_for_self = names.iter().any(|n| n.eq_ignore_ascii_case("self"));
    let names: Vec<String> = names
        .into_iter()
        .filter(|n| !n.eq_ignore_ascii_case("self"))
        .collect();
    if asked_for_self && names.is_empty() {
        println!(
            "{}",
            "wenget itself is checked on every 'wenget update'".green()
        );
        return Ok(());
    }

    let config = Config::new()?;
    let mut installed = config.load_installed()?;

    let update_all = names.is_empty() || (names.len() == 1 && names[0] == "all");
    if installed.packages.is_empty() {
        println!("{}", "No packages installed".yellow());
        return fail_missing(if update_all { &[] } else { &names });
    }

    // Force refresh bucket cache to ensure we have latest versions
    println!("{}", "Refreshing bucket cache...".cyan());
    let mut cache = config.rebuild_cache()?;

    // Create GitHub provider to fetch latest versions
    let github = GitHubProvider::new()?;

    // Determine which packages to upgrade
    let to_upgrade: Vec<String> = if update_all {
        match resolve_all_targets(&installed, &github, &mut cache)? {
            Some(targets) => targets,
            None => return Ok(()),
        }
    } else {
        names
    };

    // Expand: include all installed variants when upgrading a repo
    let (expanded, missing) = expand_upgrade_targets(&installed, &to_upgrade);

    if expanded.is_empty() {
        println!("{}", "No installed packages to update".yellow());
        return fail_missing(&missing);
    }

    // For named updates, find_upgradeable was skipped, so sync the latest package info
    // for the targeted packages into the cache here.
    let to_run = if !update_all {
        let refreshed = sync_bucket_packages_to_cache(&installed, &expanded, &github, &mut cache);
        let (targets, unchecked) =
            filter_up_to_date_targets(&installed, &cache, &refreshed, expanded);
        report_unchecked(&unchecked, targets.is_empty())?;
        targets
    } else {
        expanded
    };

    if to_run.is_empty() {
        return fail_missing(&missing);
    }

    // Persist the API-synced package info so the add step (running in update_mode) reads
    // the latest version and download links from the cache, even if the GitHub API
    // becomes unavailable during installation.
    if let Err(e) = config.save_cache(&cache) {
        log::warn!("Failed to save synced cache: {}", e);
    }

    // Use add command to upgrade (reinstall). The platform override (if any)
    // is threaded through so updates honor an explicit `-p` target; when None,
    // the add path falls back to the `preferred_platform` config setting.
    add::run_with(
        &config,
        &mut installed,
        Some(cache),
        to_run,
        add::InstallOptions {
            yes,
            platform,
            update_mode: true,
            skip_checksum,
            ..Default::default()
        },
    )?;
    fail_missing(&missing)
}

/// Phase 1: resolve each repo's URL, handle local-only sources (scripts),
/// and collect the rest into `jobs` for parallel fetching.
fn prepare_upgrade_jobs(
    grouped: HashMap<String, Vec<(&String, &crate::core::InstalledPackage)>>,
    cache: &crate::core::cache::ManifestCache,
    pb: &indicatif::ProgressBar,
    upgradeable: &mut Vec<(String, String, String)>,
    unchecked: &mut Vec<String>,
) -> (Vec<FetchJob>, HashMap<String, JobMeta>) {
    let mut jobs: Vec<FetchJob> = Vec::new();
    let mut job_meta: HashMap<String, JobMeta> = HashMap::new();
    for (repo_name, variants) in grouped {
        // Take version and source info from the oldest variant: one that failed to update
        // earlier must not be hidden by the others
        let inst_pkg = variants[1..].iter().fold(variants[0].1, |oldest, (_, p)| {
            if is_newer_version(&p.version, &oldest.version) {
                p
            } else {
                oldest
            }
        });

        let (repo_url, meta) = match &inst_pkg.source {
            PackageSource::Bucket { name: bucket_name } => {
                // Get package info from cache for bucket packages
                let found = cache.find_package(&repo_name, Some(bucket_name));

                if let Some(cached_pkg) = found {
                    (
                        cached_pkg.package.repo.clone(),
                        RepoMeta::from(&cached_pkg.package),
                    )
                } else {
                    handle_no_bucket_answer(cache, &repo_name, bucket_name, unchecked);
                    pb.inc(1);
                    continue;
                }
            }
            PackageSource::DirectRepo { .. } if inst_pkg.source.github_url().is_none() => {
                log::debug!("Skipping '{}' - no update source", repo_name);
                pb.inc(1);
                continue;
            }
            PackageSource::DirectRepo { url } => {
                // Use the stored repo URL directly; only the version of the result is used
                (
                    url.clone(),
                    RepoMeta {
                        name: repo_name.clone(),
                        description: inst_pkg.description.clone(),
                        homepage: None,
                        license: None,
                    },
                )
            }
            PackageSource::Script { .. } => {
                // Check if this is a bucket-sourced script
                let Some(bucket) = inst_pkg.source.bucket_name() else {
                    log::debug!(
                        "Skipping non-bucket script '{}' - no update source",
                        repo_name
                    );
                    pb.inc(1);
                    continue;
                };

                // Look up the script in the refreshed cache
                let cached_script = cache.find_script(&repo_name, Some(bucket));
                let Some(cached_script) = cached_script else {
                    handle_no_bucket_answer(cache, &repo_name, bucket, unchecked);
                    pb.inc(1);
                    continue;
                };

                // Get the installable script URL for current platform
                if let Some((_script_type, platform_info)) =
                    crate::installer::script::installable_script(&cached_script.script)
                {
                    let cache_url = &platform_info.url;

                    // Compare with installed download_url
                    let needs_update = match &inst_pkg.download_url {
                        Some(installed_url) => installed_url != cache_url,
                        None => true, // No stored URL = always update (legacy installs)
                    };

                    if needs_update {
                        upgradeable.push((
                            repo_name,
                            inst_pkg.download_url.clone().unwrap_or_default(),
                            cache_url.clone(),
                        ));
                    } else if cache.bucket_failed(bucket) {
                        // Only the bucket knows a script's latest version
                        handle_no_bucket_answer(cache, &repo_name, bucket, unchecked);
                    }
                }

                pb.inc(1);
                continue;
            }
        };

        jobs.push((repo_name.clone(), repo_url, meta));
        job_meta.insert(
            repo_name,
            (inst_pkg.source.clone(), inst_pkg.version.clone()),
        );
    }

    (jobs, job_meta)
}

/// Handle cache fallback when GitHub API fetch fails for a package in Phase 3.
///
/// Only the package's own bucket entry can stand in; a direct-URL install has none.
fn handle_fetch_failure(
    repo_name: &str,
    source: &PackageSource,
    inst_version: &str,
    cache: &crate::core::cache::ManifestCache,
    upgradeable: &mut Vec<(String, String, String)>,
    unchecked: &mut Vec<String>,
    e: &anyhow::Error,
) {
    // API failed - try to use cache version as fallback
    log::debug!(
        "GitHub API failed for {}: {}. Trying cache fallback...",
        repo_name,
        e
    );

    let cached_pkg = source
        .bucket_name()
        .and_then(|bucket| cache.find_package(repo_name, Some(bucket)));
    if let Some(cached_pkg) = cached_pkg {
        if let Some(cache_version) = &cached_pkg.package.version {
            if is_newer_version(inst_version, cache_version) {
                eprintln!(
                    "{} Using cached version for {}: {} (API unavailable)",
                    "Info:".cyan(),
                    repo_name,
                    display_version(cache_version)
                );
                upgradeable.push((
                    repo_name.to_string(),
                    inst_version.to_string(),
                    cache_version.clone(),
                ));
            } else if source.bucket_name().is_some_and(|b| cache.bucket_failed(b)) {
                warn_nothing_reachable(repo_name);
                unchecked.push(repo_name.to_string());
            }
        } else {
            eprintln!(
                "{} No version info in cache for {}, skipping",
                "Warning:".yellow(),
                repo_name
            );
            unchecked.push(repo_name.to_string());
        }
    } else {
        eprintln!(
            "{} Failed to check updates for {}: {:#}",
            "Warning:".yellow(),
            repo_name,
            e
        );
        // Version "local" is a single file downloaded by URL, which may have no release to
        // check, so failing to check it must not fail the whole update
        if inst_version != "local" {
            unchecked.push(repo_name.to_string());
        }
    }
}

/// Phase 3: Apply parallel fetch results, mutate the cache, and record upgradeable packages.
fn apply_fetch_results(
    results: Vec<FetchResult>,
    job_meta: &HashMap<String, JobMeta>,
    cache: &mut crate::core::cache::ManifestCache,
    upgradeable: &mut Vec<(String, String, String)>,
    unchecked: &mut Vec<String>,
) {
    for (repo_name, result) in results {
        let (source, inst_version) = match job_meta.get(&repo_name) {
            Some(meta) => meta.clone(),
            None => continue,
        };

        match result {
            Ok(latest_pkg) => {
                let latest_version = latest_pkg
                    .version
                    .clone()
                    .unwrap_or_else(|| inst_version.clone());

                // Persist the fresh package info (version + download links) into the cache so
                // the install step reads the latest data even if the API later becomes
                // unavailable. Only bucket packages are stored in the cache.
                if matches!(source, PackageSource::Bucket { .. }) {
                    cache.add_package(latest_pkg, source.clone());
                }

                if should_update(&inst_version, &latest_version) {
                    upgradeable.push((repo_name, inst_version, latest_version));
                }
            }
            Err(e) => {
                handle_fetch_failure(
                    &repo_name,
                    &source,
                    &inst_version,
                    cache,
                    upgradeable,
                    unchecked,
                    &e,
                );
            }
        }
    }
}

/// `(name, installed version, latest version)`
type Upgrade = (String, String, String);

/// Find upgradeable packages by checking their sources
fn find_upgradeable(
    installed: &crate::core::InstalledSet,
    github: &GitHubProvider,
    cache: &mut crate::core::cache::ManifestCache,
) -> (Vec<Upgrade>, Vec<String>) {
    let mut upgradeable = Vec::new();
    let mut unchecked = Vec::new();

    let grouped = installed.group_by_repo();
    let total = grouped.len();

    let pb = indicatif::ProgressBar::new(total as u64);
    pb.set_style(
        indicatif::ProgressStyle::with_template(
            "{spinner:.cyan} [{bar:30.cyan/blue}] {pos}/{len} checking for updates...",
        )
        .unwrap()
        .progress_chars("=>-"),
    );

    // Phase 1 (sequential): resolve each repo's URL, handle local-only sources (scripts)
    // that need no API call, and collect the rest into `jobs` for parallel fetching.
    let (jobs, job_meta) =
        prepare_upgrade_jobs(grouped, cache, &pb, &mut upgradeable, &mut unchecked);

    // Phase 2 (parallel): fetch latest package info from GitHub for all collected jobs.
    let results = parallel_fetch_packages(github, jobs, Some(&pb));

    // Phase 3 (sequential): apply results — mutate the cache and resolve any prompts on the
    // main thread, where it is safe to do so.
    apply_fetch_results(results, &job_meta, cache, &mut upgradeable, &mut unchecked);

    pb.finish();
    println!();

    (upgradeable, unchecked)
}

/// Sync the latest package info for the given installed keys into the cache.
///
/// Used for named updates (where `find_upgradeable` is skipped). Only bucket-sourced
/// packages are synced — direct-repo packages are not stored in the cache and are always
/// resolved live from the GitHub API. Returns the repos that were refreshed.
fn sync_bucket_packages_to_cache(
    installed: &crate::core::InstalledSet,
    keys: &[String],
    github: &GitHubProvider,
    cache: &mut crate::core::cache::ManifestCache,
) -> HashSet<String> {
    let mut refreshed = HashSet::new();
    let mut synced = HashSet::new();
    let mut jobs: Vec<(String, String, RepoMeta)> = Vec::new();
    let mut source_map: HashMap<String, PackageSource> = HashMap::new();

    for key in keys {
        let inst_pkg = match installed.get_package(key) {
            Some(p) => p,
            None => continue,
        };

        let PackageSource::Bucket { name: bucket } = &inst_pkg.source else {
            continue;
        };

        // Refresh each repo only once even if multiple variants are listed.
        if !synced.insert(inst_pkg.repo_name.clone()) {
            continue;
        }

        // Look up the repo URL from the cached bucket entry.
        let cached = match cache.find_package(&inst_pkg.repo_name, Some(bucket)) {
            Some(cached) => cached,
            None => continue,
        };

        jobs.push((
            inst_pkg.repo_name.clone(),
            cached.package.repo.clone(),
            RepoMeta::from(&cached.package),
        ));
        source_map.insert(inst_pkg.repo_name.clone(), inst_pkg.source.clone());
    }

    // Fetch in parallel, then apply cache mutations sequentially on the main thread.
    for (repo_name, result) in parallel_fetch_packages(github, jobs, None) {
        match result {
            Ok(pkg) => {
                if let Some(source) = source_map.remove(&repo_name) {
                    cache.add_package(pkg, source);
                    refreshed.insert(repo_name);
                }
            }
            Err(e) => log::debug!(
                "Failed to refresh cache for {} during update: {}",
                repo_name,
                e
            ),
        }
    }
    refreshed
}

/// Check for wenget updates and prompt user
/// Returns true if wenget was updated on Windows (caller should exit)
fn check_and_upgrade_self(yes: bool, skip_checksum: bool) -> Result<bool> {
    let current_version = env!("CARGO_PKG_VERSION");

    println!("{}", "Checking for wenget updates...".dimmed());

    // Try to check latest version - don't fail the whole update if this fails
    let provider = match GitHubProvider::new() {
        Ok(p) => p,
        Err(e) => {
            log::debug!("Failed to create GitHub provider for self-check: {}", e);
            return Ok(false);
        }
    };

    let latest_version = match provider.fetch_latest_version("https://github.com/superyngo/wenget")
    {
        Ok(v) => v,
        Err(e) => {
            log::debug!("Failed to check wenget updates: {}", e);
            return Ok(false);
        }
    };

    if !should_update(current_version, &latest_version) {
        return Ok(false);
    }

    println!(
        "{} {} -> {}",
        "New wenget version available:".yellow().bold(),
        current_version.yellow(),
        latest_version.green()
    );

    #[cfg(windows)]
    {
        if let Ok(current_exe) = std::env::current_exe() {
            if is_installed_via_winget(&current_exe) {
                println!(
                    "{}",
                    "⚠  wenget was installed via winget. Run 'winget upgrade WenanLin.wenget' to update."
                        .yellow()
                        .bold()
                );
                println!();
                return Ok(false);
            }
        }
    }

    let should_update = if yes {
        true
    } else {
        crate::utils::confirm("Update wenget first?")?
    };

    if !should_update {
        println!();
        return Ok(false);
    }

    // Perform self-update, passing provider and known version to avoid redundant API calls
    upgrade_self_with_provider(provider, &latest_version, skip_checksum)?;

    // On Windows, recommend restarting shell
    #[cfg(windows)]
    {
        println!();
        println!(
            "{}",
            "⚠  Please restart your shell, then run 'wenget update' again to update packages."
                .yellow()
                .bold()
        );
        Ok(true) // Signal caller to exit
    }

    #[cfg(not(windows))]
    {
        println!();
        Ok(false) // Continue with package updates on Unix
    }
}

/// Whether the running executable lives under WinGet's portable-package
/// install directory (`...\Microsoft\WinGet\Packages\...`).
///
/// WinGet-managed installs should be updated via `winget upgrade`, not by
/// wenget replacing its own binary — winget tracks its own installed-version
/// state and a silent self-replace would desync it.
#[cfg(windows)]
fn is_installed_via_winget(exe_path: &std::path::Path) -> bool {
    exe_path
        .to_string_lossy()
        .to_lowercase()
        .contains(r"microsoft\winget\packages")
}

/// Whether a `preferred_platform` override targets the same OS and architecture
/// as the host.
///
/// Only such overrides are safe to apply during self-update: they merely select
/// a libc/compiler variant (e.g. musl on glibc) while keeping OS+arch. A
/// cross-OS/arch override would replace the running binary with one that cannot
/// execute on this machine.
fn override_matches_host(override_str: &str, host: crate::core::Platform) -> bool {
    let parsed = crate::core::platform::ParsedAsset::from_filename(override_str);
    match (parsed.os, parsed.arch) {
        (Some(os), Some(arch)) => os == host.os && arch == host.arch,
        // OS matches and arch unspecified → treat as host arch (compatible).
        (Some(os), None) => os == host.os,
        _ => false,
    }
}

/// Select the self-update binary matching current platform and preferred_platform settings.
fn select_self_binary(package: &Package) -> Result<&crate::core::PlatformBinary> {
    use crate::core::Platform;

    // Select binary for current platform
    // Note: Uses same platform matching logic as add command (see add.rs).
    // This handles libc detection (musl vs glibc), compiler variants, and fallbacks.
    let current_platform = Platform::current();

    // Honor `preferred_platform` from config for self-update, but ONLY when it
    // targets the same OS+arch as the host. The self-update binary must run on
    // this machine, so a cross-OS/arch override would brick wenget; a pure
    // libc/compiler choice (e.g. musl on glibc) keeps OS+arch and is safe.
    let preferred = Config::new()
        .ok()
        .and_then(|c| c.preferences().preferred_platform.clone());

    let matches = match preferred.as_deref() {
        Some(pref) if override_matches_host(pref, current_platform) => {
            let m = Platform::match_override(pref, &package.name, &package.platforms);
            if m.is_empty() {
                current_platform.find_best_match(&package.name, &package.platforms)
            } else {
                m
            }
        }
        Some(pref) => {
            println!(
                "  {} Ignoring preferred_platform '{}' for self-update (different OS/arch than host)",
                "ℹ".cyan(),
                pref
            );
            current_platform.find_best_match(&package.name, &package.platforms)
        }
        None => current_platform.find_best_match(&package.name, &package.platforms),
    };

    if matches.is_empty() {
        anyhow::bail!(
            "No binary available for platform: {}. Available platforms: {}",
            current_platform,
            package
                .platforms
                .keys()
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        );
    }

    let best_match = &matches[0];
    let binaries = &package.platforms[&best_match.platform_id];

    // Show fallback information if using compatible binary
    if let Some(fallback_type) = &best_match.fallback_type {
        println!(
            "  {} Using compatible binary: {} ({})",
            "ℹ".cyan(),
            best_match.platform_id,
            fallback_type.description()
        );
    }

    // For self-update, just use the first binary if multiple exist
    binaries
        .first()
        .ok_or_else(|| anyhow::anyhow!("No binaries found for platform"))
}

/// Download the binary asset and extract it to a temporary directory.
fn download_and_extract_self(
    binary: &crate::core::PlatformBinary,
    skip_checksum: bool,
) -> Result<(std::path::PathBuf, crate::downloader::CleanupGuard)> {
    use crate::core::WenPaths;
    use crate::downloader::download_file;
    use crate::installer::{extract_archive, find_executable};
    use std::fs;

    println!("Downloading: {}", binary.url);

    // The asset name is the release file name; sanitized so it stays in temp_dir
    let filename = crate::core::paths::sanitize_path_component(&binary.asset_name);

    // Download to temporary directory
    let paths = WenPaths::new()?;
    let temp_dir = paths.cache_dir().join("self-upgrade");
    fs::create_dir_all(&temp_dir)?;
    let download_path = temp_dir.join(filename);
    let opts = crate::core::Config::new()
        .map(|c| crate::downloader::DownloadOptions::from_preferences(c.preferences()))
        .unwrap_or_default();
    // A failed download keeps its `.part` so rerunning resumes it
    download_file(&binary.url, &download_path, &opts)?;
    // From here the scratch directory is removed on every exit path
    let temp_guard = crate::downloader::CleanupGuard::new(&temp_dir);

    crate::core::checksum::verify_download(
        &binary.url,
        &binary.asset_name,
        &download_path,
        binary.checksum.as_deref(),
        skip_checksum,
    )?;

    // Extract archive
    let extract_dir = temp_dir.join("extracted");
    fs::create_dir_all(&extract_dir)?;

    println!("{}", "Extracting...".cyan());
    let extracted_files = extract_archive(&download_path, &extract_dir)?;

    // Find the wenget executable, checking permissions and magic bytes on disk
    let exe_relative_path = find_executable(&extracted_files, "wenget", Some(&extract_dir))
        .ok_or_else(|| anyhow::anyhow!("Could not find wenget executable in archive"))?;

    let new_exe_path = extract_dir.join(&exe_relative_path);

    if !new_exe_path.exists() {
        anyhow::bail!("Extracted executable not found: {}", new_exe_path.display());
    }

    Ok((new_exe_path, temp_guard))
}

/// Replace the running executable with the newly extracted binary across platforms.
fn replace_self_executable(new_exe_path: &std::path::PathBuf) -> Result<()> {
    use std::env;

    let current_exe = env::current_exe()?;

    println!("{}", "Installing new version...".cyan());

    // Platform-specific replacement logic
    #[cfg(windows)]
    {
        replace_exe_windows(&current_exe, new_exe_path)?;
    }

    #[cfg(not(windows))]
    {
        replace_exe_unix(&current_exe, new_exe_path)?;
    }

    Ok(())
}

/// Upgrade wenget itself
fn upgrade_self_with_provider(
    provider: GitHubProvider,
    latest_version: &str,
    skip_checksum: bool,
) -> Result<()> {
    println!("{}", "Upgrading wenget...".cyan());

    // Get package information including binaries
    let meta = RepoMeta {
        name: "wenget".to_string(),
        description: String::new(),
        homepage: None,
        license: None,
    };
    let package =
        provider.fetch_package("https://github.com/superyngo/wenget", None, Some(meta))?;

    let binary = select_self_binary(&package)?;
    let (new_exe_path, _temp_guard) = download_and_extract_self(binary, skip_checksum)?;
    replace_self_executable(&new_exe_path)?;

    println!();
    println!(
        "{}",
        format!("✓ Successfully upgraded to v{}!", latest_version).green()
    );
    println!("Please restart your terminal or run 'wenget --version' to verify.");

    Ok(())
}

/// Replace executable on Windows
///
/// Windows locks running executables, so we use a multi-step process:
/// 1. Rename current exe to .old
/// 2. Copy new exe to original location
/// 3. Create a cleanup script to delete .old file
#[cfg(windows)]
fn replace_exe_windows(
    current_exe: &std::path::PathBuf,
    new_exe: &std::path::PathBuf,
) -> Result<()> {
    use anyhow::Context;
    use std::fs;

    let old_exe = current_exe.with_extension("exe.old");

    // Rename current executable
    if old_exe.exists() {
        fs::remove_file(&old_exe)?;
    }
    fs::rename(current_exe, &old_exe)?;

    // Copy new executable to the original location
    fs::copy(new_exe, current_exe)?;

    // Create cleanup script
    let cleanup_script = current_exe
        .parent()
        .context("Executable path has no parent directory")?
        .join("wenget_cleanup.cmd");

    // Start cleanup script in background
    let _ = crate::utils::process::remove_after_exit(&cleanup_script, "del /f /q", &old_exe, "/B");

    Ok(())
}

/// Replace executable on Unix (Linux/macOS)
///
/// This function uses a robust strategy to replace the running executable:
/// 1. The new executable is made executable (`chmod 755`).
/// 2. The current running executable is renamed to `*.old`.
/// 3. An atomic `fs::rename` is attempted to move the new executable into place.
/// 4. If `rename` fails (e.g., cross-device link), it falls back to `fs::copy`.
/// 5. The `*.old` file is removed on a best-effort basis.
#[cfg(not(windows))]
fn replace_exe_unix(current_exe: &std::path::PathBuf, new_exe: &std::path::PathBuf) -> Result<()> {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    // Set permissions on the new executable before doing anything else.
    fs::set_permissions(new_exe, fs::Permissions::from_mode(0o755))?;

    let old_exe = current_exe.with_extension("old");

    // Remove any existing .old file to avoid confusion.
    if old_exe.exists() {
        if let Err(e) = fs::remove_file(&old_exe) {
            log::warn!(
                "Failed to remove old executable: {}: {}",
                old_exe.display(),
                e
            );
        }
    }

    // 1. Rename the currently running executable.
    if let Err(e) = fs::rename(current_exe, &old_exe) {
        return Err(anyhow::anyhow!(
            "Failed to rename running executable: {}. Try running with sudo.",
            e
        ));
    }

    // 2. Move the new executable into place. Try atomic rename first.
    if let Err(rename_err) = fs::rename(new_exe, current_exe) {
        // Rename failed, likely a cross-device link error (EXDEV). Fall back to copying.
        log::warn!(
            "Atomic rename failed: {}. Falling back to copy.",
            rename_err
        );
        match fs::copy(new_exe, current_exe) {
            Ok(_) => {
                // Permissions may not be preserved by `copy`, so set them again.
                fs::set_permissions(current_exe, fs::Permissions::from_mode(0o755))?;
            }
            Err(copy_err) => {
                // Copy failed. Try to restore the original executable.
                log::error!("Failed to copy new executable: {}", copy_err);
                if let Err(restore_err) = fs::rename(&old_exe, current_exe) {
                    log::error!(
                        "CRITICAL: Failed to restore original executable: {}",
                        restore_err
                    );
                }
                return Err(copy_err.into());
            }
        }
    }

    // 3. Clean up the old executable (best-effort).
    if let Err(e) = fs::remove_file(&old_exe) {
        log::warn!(
            "Failed to remove old executable: {}. It can be removed manually.",
            e
        );
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::platform::{Arch, Os};
    use crate::core::Platform;

    #[test]
    fn test_override_matches_host() {
        let host = Platform::new(Os::Linux, Arch::X86_64);

        // Same OS+arch, libc variant only → safe to apply.
        assert!(override_matches_host("x86_64-unknown-linux-musl", host));
        assert!(override_matches_host("linux-x86_64-gnu", host));
        // OS matches, arch unspecified → treated as host arch.
        assert!(override_matches_host("linux", host));

        // Different arch → unsafe.
        assert!(!override_matches_host("aarch64-unknown-linux-musl", host));
        // Different OS → unsafe.
        assert!(!override_matches_host("x86_64-pc-windows-msvc", host));
        // Unparseable → unsafe.
        assert!(!override_matches_host("not-a-platform", host));
    }

    #[cfg(windows)]
    #[test]
    fn test_is_installed_via_winget() {
        assert!(is_installed_via_winget(std::path::Path::new(
            r"C:\Users\wen\AppData\Local\Microsoft\WinGet\Packages\WenanLin.wenget_Microsoft.Winget.Source_8wekyb3d8bbwe\wenget.exe"
        )));
        // Case-insensitive
        assert!(is_installed_via_winget(std::path::Path::new(
            r"C:\Users\wen\AppData\Local\microsoft\winget\packages\foo\wenget.exe"
        )));
        assert!(!is_installed_via_winget(std::path::Path::new(
            r"C:\Users\wen\.wenget\bin\wenget.exe"
        )));
        assert!(!is_installed_via_winget(std::path::Path::new(
            r"C:\Program Files\wenget\wenget.exe"
        )));
    }
}
