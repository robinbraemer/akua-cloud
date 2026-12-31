//! The machines all story tests play on, and what they do there.
//! `testbed-a` and `testbed-c` are servers, `testbed-b` is the laptop, `testbed-bucket` the bucket.
//! All but the last have the program as `/root/akua`.
#![allow(dead_code)]
use std::{
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub const SERVER: &str = "testbed-a";
pub const SECOND: &str = "testbed-c";
pub const LAPTOP: &str = "testbed-b";
/// The app `laden` as the laptop sees it.
pub const PAGE: &str = "curl -fsS -m 5 http://laden.localhost:4400";
const CONFIG: &str = include_str!("../../examples/laden/wrangler.jsonc");
const APP: &str = include_str!("../../examples/laden/index.js");
pub const BROKEN: &str = "export default { fetch( {";
/// The same, asked on a server.
pub const HERE: &str = "curl -fsS -m 5 -H 'Host: laden.localhost' http://127.0.0.1:8080/";
/// Waits on a server until a deploy rehearses the new version, and until it starts to switch.
pub const REHEARSING: &str = "i=0; until pgrep -f '[c]ello invoke' >/dev/null; do i=$((i+1)); [ $i -lt 20000 ] || exit 1; done";
pub const SWITCHING: &str = "i=0; until pgrep -f '[c]ello activate' >/dev/null; do i=$((i+1)); [ $i -lt 20000 ] || exit 1; done";
pub const DEPLOY: &str = "cd /root/app && /root/akua deploy";

/// Everything the command says, and whether it worked.
pub fn on(machine: &str, script: &str) -> Result<String, String> {
    let output = Command::new("orb").args(["-m", machine, "-u", "root", "sh", "-c", script]).stdin(Stdio::null()).output().unwrap();
    let text = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    if output.status.success() { Ok(text) } else { Err(text) }
}

pub fn write_app(folder: &str, code: &str) {
    on(LAPTOP, &format!("mkdir -p {folder}; cat > {folder}/wrangler.jsonc <<'ENDE'\n{CONFIG}\nENDE\ncat > {folder}/index.js <<'ENDE'\n{code}\nENDE")).unwrap();
}

pub fn named(name: &str) -> String {
    APP.replace("Mein Laden", name)
}

fn storage() -> &'static str {
    "http://testbed-bucket.orb.local:7070"
}

pub fn bucket_access(bucket: &str, secret: &str) -> String {
    format!("AKUA_BUCKET={bucket} S3_ENDPOINT={} AWS_REGION=us-east-1 AWS_ACCESS_KEY_ID=testbed-test AWS_SECRET_ACCESS_KEY={secret}", storage())
}

pub fn until(what: &str, limit: Duration, machine: &str, script: &str) {
    let start = Instant::now();
    while on(machine, script).is_err() {
        assert!(start.elapsed() < limit, "{what}: nach {limit:?} noch nicht");
        thread::sleep(Duration::from_millis(100));
    }
    println!("{what}: nach {:.1?}", start.elapsed());
}

/// What the bucket tells all servers to run.
pub fn active(bucket: &str) -> String {
    on(LAPTOP, &format!("curl -fsS -m 5 --aws-sigv4 aws:amz:us-east-1:s3 -u testbed-test:testbed-test-geheim {}/{}/deploy/current.json", storage(), bucket.trim_start_matches("s3://"))).unwrap()
}

/// Machines as if `akua` had never been there.
pub fn wipe(machines: &[&str]) {
    for machine in machines {
        on(machine, "systemctl disable akua akua-cello.path akua-cello 2>/dev/null; systemctl kill -s KILL akua akua-cello 2>/dev/null
            systemctl stop akua akua-cello.path akua-cello offen besucher 2>/dev/null; systemctl reset-failed
            rm -rf /opt/akua /var/lib/akua /etc/akua /etc/systemd/system/akua* /root/.config/akua-cloud /root/app /root/app2 /root/uhr; systemctl daemon-reload; userdel akua 2>/dev/null; true").unwrap();
    }
}

/// `akua up` on the first server. The laptop shows its key only until it is connected.
pub fn up(access: &str) -> Result<String, String> {
    let welcome = on(LAPTOP, "/root/akua").unwrap();
    let owner = welcome.split_once("--owner ").map_or(String::new(), |(_, owner)| format!("--owner {}", owner.split_whitespace().next().unwrap()));
    on(SERVER, &format!("{access} /root/akua up {owner}"))
}

pub fn address(said: &str) -> String {
    said.split("--server ").nth(1).unwrap().trim().to_owned()
}

/// Seconds, so that every run has its own bucket.
pub fn new_bucket(name: &str) -> String {
    format!("s3://cloud/{name}-{}", SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs())
}

/// First the network, so that nothing can say goodbye. Then everything dies.
pub fn cut_off(machine: &str) {
    on(machine, "ip link set eth0 down; systemctl kill -s KILL akua-cello akua").unwrap();
}

/// Cut off, then the power is off.
pub fn pull_the_plug(machine: &str) {
    cut_off(machine);
    assert!(Command::new("orb").args(["stop", machine]).status().unwrap().success());
}

/// Somebody who looks at the page all the time.
pub fn visitors_start() {
    on(LAPTOP, &format!("rm -f /tmp/seiten; systemd-run --quiet --unit=besucher sh -c 'while true; do {PAGE}/ >/dev/null 2>&1 && echo gut || echo schlecht; done >> /tmp/seiten'")).unwrap();
}

pub fn visitors_stop() -> (u32, u32) {
    on(LAPTOP, "systemctl stop besucher").unwrap();
    let count = |word: &str| on(LAPTOP, &format!("grep -c {word} /tmp/seiten || true")).unwrap().trim().parse().unwrap();
    (count("gut"), count("schlecht"))
}

/// What `akua invite` tells to type on the new server, without the command.
pub fn invite(arguments: &str) -> String {
    on(LAPTOP, &format!("/root/akua invite {arguments}")).unwrap().split("akua up ").nth(1).unwrap().split_whitespace().next().unwrap().to_owned()
}
