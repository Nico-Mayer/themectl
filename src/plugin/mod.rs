// The core change calls `run_all` from `set`; until then only tests and
// `plugin check` use parts of this module.
#![allow(dead_code)]

pub mod api;
pub mod host;
pub mod manifest;
pub mod target;

use std::path::Path;

pub const TYPES: &str = include_str!("themectl.d.ts");

/// Writes `themectl.d.ts` into the config root when its content differs.
pub fn write_types(config_root: &Path) -> anyhow::Result<bool> {
    api::fs::write_atomic(&config_root.join("themectl.d.ts"), TYPES.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn types_are_written_once() {
        let root = tempfile::tempdir().unwrap();
        assert!(write_types(root.path()).unwrap());
        assert_eq!(
            std::fs::read_to_string(root.path().join("themectl.d.ts")).unwrap(),
            TYPES
        );
        assert!(!write_types(root.path()).unwrap());
    }
}
