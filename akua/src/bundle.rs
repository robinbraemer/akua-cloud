//! Packs the project in a folder so that a server can run it without building anything.
use std::{
    fs,
    path::{Component, Path, PathBuf},
    process::Command,
};

use anyhow::{Context, Result, bail, ensure};
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use serde_json::{Value, json};

use crate::wire::MAX_BUNDLE;

const CONFIGS: [&str; 3] = ["wrangler.jsonc", "wrangler.json", "wrangler.toml"];

pub struct Bundle {
    pub app: String,
    pub bytes: Vec<u8>,
}

pub fn pack(project: &Path, environment: Option<&str>) -> Result<Bundle> {
    let mut config = for_environment(read_config(project)?, environment)?;
    let app = config["name"].as_str().context("In der wrangler-Datei fehlt \"name\"")?.to_owned();
    ensure!(
        !app.is_empty() && app.len() <= 63 && app.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
        "Der Name \"{app}\" geht nicht. Erlaubt sind kleine Buchstaben, Ziffern und -"
    );
    let built = tempfile::tempdir()?;
    let ready = config["no_bundle"] == json!(true) || !project.join("package.json").exists();
    let main = config["main"].as_str().map(str::to_owned);
    let mut tar = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
    tar.follow_symlinks(false);

    // Only what cello reads leaves the laptop: the program, WebAssembly and the public files.
    match &main {
        None => {}
        Some(main) if ready => {
            let file = inside(project, main)?;
            let code = fs::read_to_string(&file).with_context(|| format!("{main} fehlt"))?;
            ensure!(
                !main.ends_with(".ts") && !imports_neighbours(&code),
                "{main} muss erst gebaut werden. Lege eine package.json an und installiere wrangler: bun add -d wrangler"
            );
            tar.append_path_with_name(&file, main)?;
            // cello finds it from the folder of `main` downwards.
            let target = Path::new(main).parent().unwrap_or(Path::new(""));
            add_wasm(&mut tar, &project.join(target), target)?;
        }
        Some(main) => {
            build(project, environment, built.path())?;
            let output = PathBuf::from(Path::new(main).file_stem().context("\"main\" ist keine Datei")?).with_extension("js");
            ensure!(built.path().join(&output).exists(), "wrangler hat {} nicht gebaut", output.display());
            tar.append_path_with_name(built.path().join(&output), &output)?;
            add_wasm(&mut tar, built.path(), Path::new(""))?;
            config["main"] = json!(output);
            if let Some(fields) = config.as_object_mut() {
                // Already done. cello refuses to do it a second time.
                for done in ["build", "define", "rules"] {
                    fields.remove(done);
                }
            }
        }
    }
    if let Some(assets) = config["assets"]["directory"].as_str().map(str::to_owned) {
        add_public(&mut tar, &inside(project, &assets)?, Path::new("assets"))?;
        config["assets"]["directory"] = json!("assets");
    }
    if main.is_some() {
        config["no_bundle"] = json!(true);
    }
    if let Some(fields) = config.as_object_mut() {
        fields.remove("$schema");
    }
    let body = serde_json::to_vec_pretty(&config)?;
    let mut header = tar::Header::new_gnu();
    header.set_size(body.len() as u64);
    header.set_mode(0o644);
    tar.append_data(&mut header, "wrangler.json", body.as_slice())?;

    let bytes = tar.into_inner()?.finish()?;
    ensure!(bytes.len() as u64 <= MAX_BUNDLE, "Die App ist mit {} MB zu groß, erlaubt sind 64 MB", bytes.len() / 1024 / 1024);
    Ok(Bundle { app, bytes })
}

/// Unpacks into an empty folder. `tar` refuses paths that would leave it.
pub fn unpack(bytes: &[u8], target: &Path) -> Result<()> {
    use std::io::Read;
    // A small package must not fill the disk of the server.
    let limited = GzDecoder::new(bytes).take(8 * MAX_BUNDLE);
    let mut archive = tar::Archive::new(limited);
    for entry in archive.entries()? {
        let mut entry = entry?;
        ensure!(entry.header().entry_type().is_file(), "Das Paket darf nur Dateien enthalten");
        ensure!(entry.unpack_in(target)?, "Das Paket enthält einen Pfad nach außen");
    }
    Ok(())
}

fn read_config(project: &Path) -> Result<Value> {
    for name in CONFIGS {
        let Ok(text) = fs::read_to_string(project.join(name)) else { continue };
        let config = if name.ends_with(".toml") {
            toml::from_str::<Value>(&text).with_context(|| format!("{name} hat einen Fehler"))?
        } else {
            jsonc_parser::parse_to_serde_value::<Value>(&text, &Default::default()).with_context(|| format!("{name} hat einen Fehler"))?
        };
        ensure!(config.is_object(), "{name} ist leer");
        return Ok(config);
    }
    bail!("Hier liegt keine App: In {} fehlt eine wrangler.jsonc", project.display())
}

/// What an environment takes over from the top level. The rest, above all bindings and variables, it names itself.
/// The same list as wrangler: https://developers.cloudflare.com/workers/wrangler/configuration/#inheritable-keys
const INHERITED: [&str; 23] = [
    "$schema", "main", "compatibility_date", "compatibility_flags", "workers_dev", "preview_urls", "route", "routes", "tsconfig", "triggers", "rules", "build", "no_bundle",
    "find_additional_modules", "base_dir", "preserve_file_names", "minify", "keep_names", "logpush", "limits", "observability", "assets", "migrations",
];

/// `staging` of the app `laden` is the app `laden-staging`, as with wrangler.
fn for_environment(mut config: Value, environment: Option<&str>) -> Result<Value> {
    let environments = config.as_object_mut().and_then(|fields| fields.remove("env"));
    let Some(environment) = environment else { return Ok(config) };
    let name = config["name"].as_str().context("In der wrangler-Datei fehlt \"name\"")?;
    let mut chosen = serde_json::Map::from_iter([("name".to_owned(), json!(format!("{name}-{environment}")))]);
    chosen.extend(config.as_object().into_iter().flatten().filter(|(key, _)| INHERITED.contains(&key.as_str())).map(|(key, value)| (key.clone(), value.clone())));
    let own = environments.as_ref().and_then(|all| all[environment].as_object()).with_context(|| format!("In der wrangler-Datei fehlt \"env\": {{ \"{environment}\": … }}"))?;
    chosen.extend(own.clone());
    Ok(Value::Object(chosen))
}

fn build(project: &Path, environment: Option<&str>, output: &Path) -> Result<()> {
    let wrangler = project.join("node_modules/.bin/wrangler");
    ensure!(wrangler.exists(), "wrangler fehlt im Projekt. Einmal: bun add -d wrangler");
    let result = Command::new(wrangler).args(["deploy", "--dry-run", "--outdir"]).arg(output).args(["--env", environment.unwrap_or_default()]).current_dir(project).output()?;
    ensure!(result.status.success(), "Die App lässt sich nicht bauen:\n{}", String::from_utf8_lossy(&result.stderr).trim());
    Ok(())
}

fn inside(project: &Path, path: &str) -> Result<PathBuf> {
    let stays = Path::new(path).components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir));
    ensure!(stays, "{path} muss im Projekt liegen");
    Ok(project.join(path))
}

fn imports_neighbours(code: &str) -> bool {
    ["from \"./", "from './", "import \"./", "import './", "from \"../", "from '../"]
        .iter()
        .flat_map(|start| code.split(start).skip(1))
        .any(|rest| !rest.split(['"', '\'']).next().is_some_and(|path| path.ends_with(".wasm")))
}

type Package = tar::Builder<GzEncoder<Vec<u8>>>;

fn sorted(folder: &Path) -> Result<Vec<fs::DirEntry>> {
    let mut entries: Vec<_> = fs::read_dir(folder).with_context(|| format!("{} fehlt", folder.display()))?.collect::<std::io::Result<_>>()?;
    entries.sort_by_key(fs::DirEntry::file_name);
    Ok(entries)
}

fn add_wasm(tar: &mut Package, folder: &Path, target: &Path) -> Result<()> {
    for entry in sorted(folder)? {
        let (kind, name) = (entry.file_type()?, entry.file_name());
        if kind.is_dir() && name != "node_modules" && !name.to_string_lossy().starts_with('.') {
            add_wasm(tar, &entry.path(), &target.join(name))?;
        } else if kind.is_file() && entry.path().extension().is_some_and(|e| e == "wasm") {
            tar.append_path_with_name(entry.path(), target.join(name))?;
        }
    }
    Ok(())
}

/// Everything in here becomes public, so nothing is guessed: hidden files stop the deploy.
fn add_public(tar: &mut Package, folder: &Path, target: &Path) -> Result<()> {
    for entry in sorted(folder)? {
        let name = entry.file_name();
        let text = name.to_string_lossy();
        if text == ".DS_Store" {
            continue;
        }
        ensure!(text != ".assetsignore", "{} wird noch nicht unterstützt. Lege in {} nur, was öffentlich sein darf", entry.path().display(), folder.display());
        ensure!(!text.starts_with('.') || text == ".well-known", "{} ist versteckt und würde öffentlich", entry.path().display());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            add_public(tar, &entry.path(), &target.join(&name))?;
        } else {
            ensure!(kind.is_file(), "{} ist keine normale Datei", entry.path().display());
            tar.append_path_with_name(entry.path(), target.join(&name))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(files: &[(&str, &str)]) -> tempfile::TempDir {
        let project = tempfile::tempdir().unwrap();
        for (name, text) in files {
            let path = project.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        project
    }

    fn refusal(files: &[(&str, &str)]) -> String {
        format!("{:#}", pack(project(files).path(), None).err().unwrap())
    }

    const SITE: (&str, &str) = ("wrangler.json", r#"{ "name": "seite", "assets": { "directory": "public" } }"#);

    #[test]
    fn packs_only_what_the_app_needs() {
        let project = project(&[
            ("wrangler.jsonc", "{ // Kommentar\n \"name\": \"shop\", \"main\": \"dist/index.js\", \"assets\": { \"directory\": \"public\" } }"),
            ("dist/index.js", "import { DurableObject } from \"cloudflare:workers\"; import w from \"./wasm/a.wasm\"; export default {}"),
            ("dist/wasm/a.wasm", ""),
            ("public/.well-known/x", "1"),
            ("public/bild.svg", "<svg/>"),
            (".dev.vars", "GEHEIM=1"),
            ("secrets.json", "{}"),
        ]);
        let bundle = pack(project.path(), None).unwrap();
        assert_eq!(bundle.app, "shop");
        let mut names: Vec<_> = tar::Archive::new(GzDecoder::new(&bundle.bytes[..]))
            .entries()
            .unwrap()
            .map(|e| e.unwrap().path().unwrap().display().to_string())
            .collect();
        names.sort();
        assert_eq!(names, ["assets/.well-known/x", "assets/bild.svg", "dist/index.js", "dist/wasm/a.wasm", "wrangler.json"]);
        let target = tempfile::tempdir().unwrap();
        unpack(&bundle.bytes, target.path()).unwrap();
        let config: Value = serde_json::from_slice(&fs::read(target.path().join("wrangler.json")).unwrap()).unwrap();
        assert_eq!(config["no_bundle"], json!(true));
    }

    #[test]
    fn a_site_needs_no_program() {
        let bundle = pack(project(&[SITE, ("public/index.html", "hallo")]).path(), None).unwrap();
        let target = tempfile::tempdir().unwrap();
        unpack(&bundle.bytes, target.path()).unwrap();
        let config: Value = serde_json::from_slice(&fs::read(target.path().join("wrangler.json")).unwrap()).unwrap();
        assert!(config["no_bundle"].is_null());
    }

    #[test]
    fn an_environment_is_an_app_of_its_own() {
        let config = json!({ "name": "laden", "main": "index.js", "vars": { "ZIEL": "echt" }, "durable_objects": { "bindings": [1] }, "migrations": [2],
            "env": { "staging": { "vars": { "ZIEL": "probe" } }, "eigen": { "name": "anders" } } });
        let staging = for_environment(config.clone(), Some("staging")).unwrap();
        assert_eq!(staging, json!({ "name": "laden-staging", "main": "index.js", "vars": { "ZIEL": "probe" }, "migrations": [2] }));
        assert_eq!(for_environment(config.clone(), Some("eigen")).unwrap()["name"], "anders");
        assert!(for_environment(config.clone(), Some("fehlt")).is_err());
        let plain = for_environment(config, None).unwrap();
        assert!(plain["name"] == "laden" && plain["env"].is_null() && plain["vars"]["ZIEL"] == "echt");
    }

    #[test]
    fn never_publishes_what_was_hidden() {
        assert!(refusal(&[SITE, ("public/.assetsignore", "intern.html"), ("public/intern.html", "")]).contains(".assetsignore"));
        assert!(refusal(&[SITE, ("public/.env", "GEHEIM=1")]).contains("versteckt"));
    }

    #[test]
    fn says_what_is_missing() {
        assert!(refusal(&[]).contains("wrangler.jsonc"));
        let config = ("wrangler.json", r#"{ "name": "shop", "main": "index.js" }"#);
        assert!(refusal(&[config, ("index.js", "import a from './lib/a.js'")]).contains("bun add -d wrangler"));
    }

    #[test]
    fn refuses_a_package_that_leaves_its_folder() {
        let mut tar = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
        let mut header = tar::Header::new_gnu();
        header.as_old_mut().name[..9].copy_from_slice(b"../escape");
        header.set_size(1);
        header.set_mode(0o644);
        header.set_cksum();
        tar.append(&header, &b"x"[..]).unwrap();
        let bytes = tar.into_inner().unwrap().finish().unwrap();
        let outer = tempfile::tempdir().unwrap();
        let target = outer.path().join("in");
        fs::create_dir(&target).unwrap();
        assert!(unpack(&bytes, &target).is_err());
        assert!(!outer.path().join("escape").exists());
    }
}
