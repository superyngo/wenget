//! wenget - A cross-platform package manager for GitHub binaries

// Keep functions under clippy's 100-line limit (CI runs clippy with -D warnings)
#![warn(clippy::too_many_lines)]

mod cli;
mod commands;
mod core;
mod downloader;
mod installer;
mod package_resolver;
mod providers;
mod utils;

use clap::CommandFactory;
use cli::{BucketCommands, Cli, Commands};
use colored::Colorize;

/// Whether the command changes the wenget root and must have it to itself.
///
/// `del self` is not here: it takes the lock itself, as it deletes the lock file too. `config`
/// only opens an editor, which may stay open for long.
fn needs_lock(command: &Commands) -> bool {
    match command {
        Commands::Add {
            pkg_version,
            platform,
            ..
        } => *pkg_version != Some(None) && *platform != Some(None),
        Commands::Del { names, .. } => !commands::delete::is_self(names),
        Commands::Bucket { command } => !matches!(
            command,
            BucketCommands::List | BucketCommands::Create { .. }
        ),
        Commands::Init { .. }
        | Commands::Update { .. }
        | Commands::Repair { .. }
        | Commands::Rename { .. } => true,
        Commands::List { .. }
        | Commands::Info { .. }
        | Commands::Search { .. }
        | Commands::Config => false,
    }
}

fn main() {
    // Parse CLI arguments
    let cli = Cli::parse_args();

    // Initialize logger: RUST_LOG wins when set; otherwise --verbose shows debug, default warn
    let default_level = if cli.verbose {
        "warn,wenget=debug"
    } else {
        "warn"
    };
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or(default_level))
        .init();

    // Handle no command (show help and exit 0)
    let Some(command) = cli.command else {
        let _ = Cli::command().print_help();
        println!(); // Add newline after help
        return;
    };

    // Held until the command ends; without paths the command itself reports the error
    let _lock = needs_lock(&command)
        .then(|| core::WenPaths::new().ok())
        .flatten()
        .and_then(|paths| core::RootLock::acquire(&paths));

    // Run the appropriate command
    let result = match command {
        Commands::Init { yes } => commands::run_init(yes),

        Commands::Bucket { command } => commands::run_bucket(command),

        Commands::Add {
            names,
            pkg_version: Some(None),
            ..
        } => commands::add::list_versions(names),

        Commands::Add {
            names,
            platform: Some(None),
            pkg_version,
            ..
        } => commands::add::list_platforms(names, pkg_version.flatten()),

        Commands::Add {
            names,
            yes,
            script_name,
            platform,
            pkg_version,
            variant,
            no_suffix,
            skip_checksum,
        } => commands::run_add(
            names,
            commands::add::InstallOptions {
                yes,
                script_name,
                platform: platform.flatten(),
                version: pkg_version.flatten(),
                variant_filter: variant,
                no_suffix,
                skip_checksum,
                update_mode: false,
            },
        ),

        Commands::List { all } => commands::run_list(all),

        Commands::Info { names } => commands::run_info(names),

        Commands::Search { names } => commands::run_search(names),

        Commands::Update {
            names,
            yes,
            platform,
            skip_checksum,
        } => commands::run_update(names, yes, platform, skip_checksum),

        Commands::Del {
            names,
            yes,
            force,
            variant,
        } => commands::run_delete(names, yes, force, variant),

        Commands::Repair { force } => commands::run_repair(force),

        Commands::Config => (|| {
            let config = core::Config::new()?;
            commands::run_config(&config)
        })(),

        Commands::Rename { old_name, new_name } => (|| {
            let config = core::Config::new()?;
            commands::run_rename(old_name, new_name, &config)
        })(),
    };

    // Handle errors
    if let Err(e) = result {
        eprintln!("{} {:#}", "Error:".red().bold(), e);
        std::process::exit(1);
    }
}
