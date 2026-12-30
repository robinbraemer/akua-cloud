// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
// A black-box runner, not node code: it boots the binary, deploys fixtures and
// polls over HTTP with wall-clock deadlines, so the execution boundary's
// injected clock/filesystem/async rules do not apply to it.
#![allow(clippy::disallowed_methods)]

//! Several scripts in one deployment behave as they do on Cloudflare:
//!
//! - A Durable Object belongs to a script and a class, so an app and its
//!   staging copy, which export the same class, keep separate objects.
//! - A binding with a `script_name` reaches the objects of that script, under
//!   the ids the script itself derives, and runs its code.
//! - Every script's cron triggers fire in that script, not only the primary's.

use super::common;
use common::DevServer;
use std::path::Path;
use std::time::{Duration, Instant};

const ROOM: &str = r#"
import { DurableObject } from "cloudflare:workers";
export class Room extends DurableObject {
  async add(key) {
    const next = (await this.read(key)) + 1;
    await this.ctx.storage.put(key, next);
    return next;
  }
  async read(key) { return (await this.ctx.storage.get(key)) ?? 0; }
  async who() { return this.env.NAME + " " + this.ctx.id.name; }
}
const room = (env, name) => env.ROOM.get(env.ROOM.idFromName(name));
export default {
  async fetch(request, env, ctx) {
    const [, action, key] = new URL(request.url).pathname.split("/");
    if (action === "id") return new Response(String(env.ROOM.idFromName("a")));
    if (action === "loopback") return new Response(String(await ctx.exports.Room.getByName("a").read(key)));
    return new Response(String(await room(env, "a")[action](key)));
  },
  async scheduled(controller, env) { await room(env, "a").add("cron"); },
};
"#;

/// Reads `<script>/<action>/<key>`. `direct` goes through a binding that names
/// the script `shop` instead of through its Worker.
const DOOR: &str = r#"
export default {
  async fetch(request, env) {
    const [, script, action, key] = new URL(request.url).pathname.split("/");
    if (script === "direct") {
      const id = env.SHOP_ROOM.idFromName("a");
      if (action === "id") return new Response(String(id));
      return new Response(String(await env.SHOP_ROOM.get(id)[action](key)));
    }
    const service = { shop: env.SHOP, staging: env.STAGING }[script];
    return service.fetch(new Request(`http://${script}/${action}/${key ?? ""}`));
  },
};
"#;

fn write(folder: &Path, code: &str, config: serde_json::Value) {
    std::fs::create_dir_all(folder).expect("project folder");
    std::fs::write(folder.join("index.js"), code).expect("write code");
    std::fs::write(folder.join("wrangler.json"), config.to_string()).expect("write config");
}

fn shop(folder: &Path, name: &str) {
    write(
        folder,
        ROOM,
        serde_json::json!({
            "name": name, "main": "index.js", "compatibility_date": "2026-01-01",
            "compatibility_flags": ["enable_ctx_exports"],
            "vars": { "NAME": name },
            "triggers": { "crons": ["* * * * *"] },
            "durable_objects": { "bindings": [{ "name": "ROOM", "class_name": "Room" }] },
            "migrations": [{ "tag": "v1", "new_sqlite_classes": ["Room"] }],
        }),
    );
}

/// Into the bucket `cello dev` is about to serve from.
fn deploy(app: &Path, project: &Path) {
    let state = app.join(".cello/dev");
    std::fs::create_dir_all(state.join("runtime")).expect("state folder");
    common::shared_runtime().block_on(async {
        let bucket = cello::dev::open_local_bucket(&state.join("objects.sqlite3")).expect("bucket");
        cello::fleet::validate_bucket(&bucket)
            .await
            .expect("validate bucket");
        bucket.probe_cas().await.expect("probe bucket");
        let built = cello::deploy::build(&cello::deploy::Options {
            config: Some(project.to_path_buf()),
            bucket: None,
            endpoint: None,
            region: None,
            dry_run: false,
            json: false,
            vars: cello::deploy::VarOverrides::None,
            local_images: true,
            sourcemap: None,
            no_activate: false,
            read_roots: Vec::new(),
        })
        .expect("build");
        cello::deploy::write(&bucket, &built).await.expect("deploy");
        cello::wake_format::ensure_ready(&bucket)
            .await
            .expect("wake format");
    });
}

fn get(server: &DevServer, path: &str) -> String {
    let answer = server
        .request(path, b"Connection: close\r\n")
        .expect("the node answers");
    let (head, body) = answer.split_once("\r\n\r\n").expect("a response");
    assert!(head.starts_with("HTTP/1.1 200"), "{path}: {answer}");
    body.to_string()
}

#[test]
fn scripts_with_one_class_name_stay_apart_and_each_runs_its_cron() {
    let folder = tempfile::tempdir().expect("project folder");
    let door = folder.path().join("door");
    write(
        &door,
        DOOR,
        serde_json::json!({
            "name": "door", "main": "index.js", "compatibility_date": "2026-01-01",
            "services": [
                { "binding": "SHOP", "service": "shop" },
                { "binding": "STAGING", "service": "shop-staging" },
            ],
            "durable_objects": { "bindings": [
                { "name": "SHOP_ROOM", "class_name": "Room", "script_name": "shop" },
            ] },
        }),
    );
    for name in ["shop", "shop-staging"] {
        shop(&folder.path().join(name), name);
        deploy(&door, &folder.path().join(name));
    }
    let server = DevServer::start(&door, 128);

    assert_eq!(get(&server, "/shop/add/orders"), "1");
    assert_eq!(get(&server, "/shop/add/orders"), "2");
    assert_eq!(get(&server, "/staging/add/orders"), "1");
    assert_eq!(get(&server, "/shop/read/orders"), "2");
    assert_eq!(get(&server, "/shop/who"), "shop a");
    assert_eq!(get(&server, "/staging/who"), "shop-staging a");
    assert_eq!(get(&server, "/shop/loopback/orders"), "2");

    // The same object, reached from another script: its id, its data, its code.
    assert_eq!(get(&server, "/direct/id"), get(&server, "/shop/id"));
    assert_ne!(get(&server, "/direct/id"), get(&server, "/staging/id"));
    assert_eq!(get(&server, "/direct/add/orders"), "3");
    assert_eq!(get(&server, "/shop/read/orders"), "3");
    assert_eq!(get(&server, "/direct/who"), "shop a");

    let deadline = Instant::now() + Duration::from_secs(90);
    while get(&server, "/shop/read/cron") == "0" || get(&server, "/staging/read/cron") == "0" {
        assert!(
            Instant::now() < deadline,
            "every script's cron must fire: shop {}, staging {}",
            get(&server, "/shop/read/cron"),
            get(&server, "/staging/read/cron")
        );
        std::thread::sleep(Duration::from_millis(500));
    }
}
