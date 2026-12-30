// Modified from ryuzcorp/cello 0f9b2b1. See MODIFICATIONS.md.
// Copyright 2026 Deno Land Inc. Apache-2.0 license.

//! The clean-reload certificate a node leaves for its successor.

use crate::asyncrt;
use anyhow::Context as _;
use serde::Deserialize;
use serde::Serialize;
use std::path::Path;

const CLEAN_RELOAD_MARKER: &str = ".clean-reload.json";

#[derive(Deserialize, Serialize)]
struct CleanReloadMarker<'a> {
    node: &'a str,
    generation: &'a str,
    boot: &'a str,
}

#[derive(Deserialize)]
struct OwnedCleanReloadMarker {
    node: String,
    generation: String,
    boot: String,
}

/// Read the fixed-size certificate left by a clean local shutdown. The node
/// lease state machine still decides whether the named generation is live and
/// can be replaced; this local value grants no authority by itself.
///
/// The certificate counts only within the boot that wrote it. Nothing here
/// and nothing a cell's capture writes is fsynced: until the machine reboots,
/// the next process reads it from the page cache anyway, and after a power
/// loss any part of it can be missing. A successor that trusted a database
/// without its newest LTX file would issue TXIDs again that the bucket holds,
/// and lose acknowledged rows (litestream #1344).
pub fn take_clean_reload_generation(data_dir: &Path, node: &str) -> Option<String> {
    take_in_boot(data_dir, node, crate::machine::boot_id().as_deref())
}

pub fn write_clean_reload_marker(
    data_dir: &Path,
    node: &str,
    generation: &str,
) -> anyhow::Result<()> {
    let boot = crate::machine::boot_id().context("this machine does not name its boot")?;
    write_in_boot(data_dir, node, generation, &boot)
}

pub(crate) fn take_in_boot(data_dir: &Path, node: &str, boot: Option<&str>) -> Option<String> {
    let path = data_dir.join(CLEAN_RELOAD_MARKER);
    let filesystem = asyncrt::fs();
    let bytes = filesystem.read(&path).ok()?;
    let _ = filesystem.remove_file(&path);
    let marker: OwnedCleanReloadMarker = serde_json::from_slice(&bytes).ok()?;
    (marker.node == node && Some(marker.boot.as_str()) == boot).then_some(marker.generation)
}

pub(crate) fn write_in_boot(
    data_dir: &Path,
    node: &str,
    generation: &str,
    boot: &str,
) -> anyhow::Result<()> {
    let filesystem = asyncrt::fs();
    filesystem.create_dir_all(data_dir)?;
    let marker = data_dir.join(CLEAN_RELOAD_MARKER);
    let temporary = data_dir.join(".clean-reload.tmp");
    let body = serde_json::to_vec(&CleanReloadMarker {
        node,
        generation,
        boot,
    })?;
    filesystem.write(&temporary, &body)?;
    filesystem.rename(&temporary, &marker)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn taken(body: &str, boot: Option<&str>) -> Option<String> {
        asyncrt::shared_test_runtime();
        let dir = tempfile::tempdir().unwrap();
        asyncrt::fs()
            .write(&dir.path().join(CLEAN_RELOAD_MARKER), body.as_bytes())
            .unwrap();
        take_in_boot(dir.path(), "n", boot)
    }

    #[test]
    fn a_clean_reload_counts_only_within_its_boot() {
        let marker = r#"{"node":"n","generation":"g","boot":"b"}"#;
        assert_eq!(taken(marker, Some("b")).as_deref(), Some("g"));
        assert_eq!(taken(marker, Some("other")), None);
        assert_eq!(taken(marker, None), None, "an unreadable boot");
        let old = r#"{"node":"n","generation":"g"}"#;
        assert_eq!(
            taken(old, Some("b")),
            None,
            "a marker from before the field"
        );
    }

    #[test]
    fn this_machine_names_its_boot_for_a_clean_reload() {
        asyncrt::shared_test_runtime();
        let dir = tempfile::tempdir().unwrap();
        write_clean_reload_marker(dir.path(), "n", "g").unwrap();
        assert_eq!(
            take_clean_reload_generation(dir.path(), "n").as_deref(),
            Some("g")
        );
        assert_eq!(take_clean_reload_generation(dir.path(), "n"), None);
    }
}
