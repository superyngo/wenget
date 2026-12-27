//! Core modules for wenget

pub mod bucket;
pub mod cache;
pub mod checksum;
pub mod config;
pub mod fuzzy;
pub mod lock;
pub mod manifest;
mod migrate;
pub mod path_record;
pub mod paths;
pub mod platform;
pub mod preferences;
pub mod privilege;
pub mod registry;
pub mod repair;
pub mod store;
pub mod version;

// Re-export commonly used items
pub use config::Config;
pub use lock::RootLock;
#[allow(unused_imports)]
pub use manifest::{
    InstalledPackage, InstalledSet, Package, PlatformBinary, ScriptItem, ScriptPlatform, ScriptType,
};
pub use paths::WenPaths;
#[allow(unused_imports)]
pub use platform::{Arch, BinaryAsset, BinarySelector, Compiler, FileExtension, Os, Platform};
pub use preferences::Preferences;
pub use privilege::is_elevated;
#[allow(unused_imports)]
pub use store::InstalledStore;
