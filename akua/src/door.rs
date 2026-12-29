//! The door: a script of our own that every visitor comes through. It knows which app a name belongs to.
//!
//! It reaches an app through a service binding, so it is deployed anew when an app joins, not when one changes.
use std::{collections::BTreeSet, fs, path::Path};

use anyhow::Result;
use serde_json::json;

/// No app may take this name.
pub const DOOR: &str = "akua-door";
const CODE: &str = include_str!("door.js");

/// Lays the door for these apps into `folder`, ready to deploy.
pub fn write(folder: &Path, apps: &BTreeSet<String>) -> Result<()> {
    let services: Vec<_> = apps.iter().map(|app| json!({ "binding": binding(app), "service": app })).collect();
    let config = json!({ "name": DOOR, "main": "door.js", "no_bundle": true, "compatibility_date": "2026-01-01", "services": services });
    fs::write(folder.join("door.js"), CODE)?;
    Ok(fs::write(folder.join("wrangler.json"), config.to_string())?)
}

/// `door.js` builds the same name.
fn binding(app: &str) -> String {
    format!("app_{}", app.replace('-', "_"))
}
