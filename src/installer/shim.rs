//! Shim creation for Windows

use anyhow::{Context, Result};
use std::fs;
use std::path::Path;

/// `target` as written between the quotes of a `.cmd` launcher in `bin_dir`
///
/// Relative to the launcher: cmd cannot read a non-ASCII user name from the file. Only a
/// target on another drive needs an absolute path.
#[cfg(windows)]
pub(crate) fn quoted_target(target: &Path, bin_dir: &Path) -> Result<String> {
    let path =
        pathdiff::diff_paths(target, bin_dir).context("Failed to calculate relative path")?;
    let base = if path.is_absolute() { "" } else { "%~dp0" };
    let path = path.display().to_string().replace('/', "\\");
    Ok(format!(
        "{base}{}",
        crate::installer::script::escape_cmd_quoted(&path)
    ))
}

/// Create a .cmd shim (Windows only)
#[cfg(windows)]
pub fn create_shim(target: &Path, shim: &Path, _name: &str) -> Result<()> {
    log::debug!("Creating shim: {}", shim.display());

    // Create shim content
    let shim_content = format!(
        "@echo off\r\n\"{}\" %*\r\n",
        quoted_target(target, shim.parent().unwrap())?
    );

    // Create parent directory
    if let Some(parent) = shim.parent() {
        fs::create_dir_all(parent)?;
    }

    // Write shim file
    fs::write(shim, shim_content)
        .with_context(|| format!("Failed to create shim: {}", shim.display()))?;

    Ok(())
}

/// Placeholder for Unix (uses symlink instead)
#[cfg(not(windows))]
pub fn create_shim(_target: &Path, _shim: &Path, _name: &str) -> Result<()> {
    // On Unix, we use symlinks instead of shims
    Ok(())
}

#[cfg(test)]
#[cfg(windows)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_create_shim() {
        let temp_dir = TempDir::new().unwrap();

        let target = temp_dir
            .path()
            .join("apps")
            .join("test")
            .join("bin")
            .join("test.exe");
        let shim = temp_dir.path().join("bin").join("test.cmd");

        // Create target directory
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&target, "").unwrap();

        // Create shim
        let result = create_shim(&target, &shim, "test");
        assert!(result.is_ok());
        assert!(shim.exists());

        // Verify shim content
        let content = fs::read_to_string(&shim).unwrap();
        assert!(content.contains("@echo off"));
        assert!(content.contains("test.exe"));
    }
}
