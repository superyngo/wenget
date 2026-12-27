//! Installer module for wenget

pub mod extractor;
pub mod input_detector;
pub mod launcher;
pub mod local;
pub mod package;
pub mod script;
pub mod staging;

// Re-export commonly used items
pub use extractor::{
    extract_archive, find_executable, find_executable_candidates, no_executable_error,
    normalize_command_name, package_command_name,
};
pub use script::{
    create_script_launcher, detect_script_type, download_script, extract_script_name,
    install_script, read_local_script,
};
pub use staging::StagedInstall;

#[cfg(windows)]
pub mod shim;
#[cfg(windows)]
pub use shim::create_shim;

#[cfg(unix)]
pub mod symlink;
#[cfg(unix)]
pub use symlink::create_symlink;

/// Create the platform launcher named `command` for `target`: a symlink on Unix,
/// a `.cmd` shim on Windows. Refuses to replace an entry wenget did not create.
pub fn create_launcher(
    paths: &crate::core::WenPaths,
    target: &std::path::Path,
    command: &str,
) -> anyhow::Result<()> {
    let bin_path = launcher::prepare_launcher_path(paths, command)?;
    #[cfg(unix)]
    {
        create_symlink(target, &bin_path)
    }
    #[cfg(windows)]
    {
        create_shim(target, &bin_path, command)
    }
}
