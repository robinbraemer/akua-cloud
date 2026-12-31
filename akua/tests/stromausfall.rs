//! Both servers lose power at the same moment, for longer than any lease lasts, and come back with some seconds between them.
//! Nothing a customer got a yes for may be missing. See `maschinen` for what it needs.
//!
//!     cargo test --test stromausfall -- --ignored --nocapture --test-threads 1
mod maschinen;

use std::{process::Command, thread, time::{Duration, SystemTime, UNIX_EPOCH}};

use maschinen::*;

/// 192 small objects, so that every moment many of them have something that is not in the bucket yet.
const APP: &str = r#"import { DurableObject } from "cloudflare:workers";
export class Regal extends DurableObject {
  constructor(ctx, env) { super(ctx, env); ctx.storage.sql.exec("CREATE TABLE IF NOT EXISTS b (nr TEXT PRIMARY KEY)"); }
  bestelle(nr) { this.ctx.storage.sql.exec("INSERT OR IGNORE INTO b VALUES (?)", nr); }
  alle() { return this.ctx.storage.sql.exec("SELECT nr FROM b").toArray().map((z) => z.nr); }
}
export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    const regal = (name) => env.R.get(env.R.idFromName(name));
    if (request.method === "POST") {
      await regal(url.pathname.slice(1)).bestelle(url.searchParams.get("nr"));
      return new Response("ok");
    }
    const zeilen = await Promise.all(url.searchParams.get("o").split(",").map(async (o) => (await regal(o).alle()).map((nr) => `${o} ${nr}\n`).join("")));
    return new Response(zeilen.join(""));
  },
};"#;
const CONFIG: &str = r#"{ "name": "massen", "main": "index.js", "compatibility_date": "2026-01-01",
  "durable_objects": { "bindings": [{ "name": "R", "class_name": "Regal" }] },
  "migrations": [{ "tag": "v1", "new_sqlite_classes": ["Regal"] }] }"#;

/// `besteller.sh <server> <port> <round>`: 16 customers of one server. An order counts once the answer is here.
const CUSTOMERS: &str = r#"for w in $(seq 16); do (
  i=0; while true; do i=$((i+1)); o=$1-$w-$((i%6)); nr=$3-$1-$w-$i
  curl -fsS -m 8 -X POST "http://massen.localhost:$2/$o?nr=$nr" -o /dev/null 2>/dev/null && echo "$o $nr" >> /tmp/ja/$1-$w || sleep 0.2
  done ) & done; wait"#;

/// A cloud of two servers, and the laptop reaches each of them through a door of its own.
fn two_servers(name: &str) {
    wipe(&[SERVER, SECOND, LAPTOP]);
    let first = address(&up(&bucket_access(&new_bucket(name), "testbed-test-geheim")).unwrap());
    on(LAPTOP, &format!("mkdir -p /root/app; cat > /root/app/wrangler.jsonc <<'ENDE'\n{CONFIG}\nENDE\ncat > /root/app/index.js <<'ENDE'\n{APP}\nENDE\ncat > /root/besteller.sh <<'ENDE'\n{CUSTOMERS}\nENDE")).unwrap();
    on(LAPTOP, &format!("{DEPLOY} --server {first}")).unwrap();
    on(SECOND, &format!("/root/akua up {}", invite(""))).unwrap();
    until("Beide bereit", Duration::from_secs(90), LAPTOP, "/root/akua | grep -q 'Ein Server darf ausfallen'");
}

/// Orders through both servers until each of them says yes as soon as the other one has a copy. Only then something is at stake.
fn order(round: usize) {
    on(LAPTOP, "rm -rf /tmp/ja; mkdir /tmp/ja").unwrap();
    for (name, port) in [(SERVER, 4401), (SECOND, 4402)] {
        let address = on(name, "cat /var/lib/akua/address").unwrap();
        on(LAPTOP, &format!("systemctl stop offen-{name} kunden-{name} 2>/dev/null; systemctl reset-failed; mkdir -p /tmp/nur-{name}; cp /root/.config/akua-cloud/key /tmp/nur-{name}/; echo '{}' > /tmp/nur-{name}/servers
            systemd-run --quiet --unit=offen-{name} -p Restart=always -p RestartSec=200ms -E AKUA_HOME=/tmp/nur-{name} -E HOME=/root /root/akua open --no-browser --port {port}; sleep 0.5
            systemd-run --quiet --unit=kunden-{name} bash /root/besteller.sh {name} {port} {round}", address.trim())).unwrap();
    }
    for name in [SERVER, SECOND] {
        until(&format!("{name} bestätigt über den Nachbarn"), Duration::from_secs(60), name, "journalctl -u akua-cello --since -3s --no-pager -o cat | grep log_ship_loop | tail -2 | grep -q 'rounds=[1-9]'");
    }
    thread::sleep(Duration::from_secs(3));
}

/// At the same moment. Nobody can say goodbye.
fn both_off() {
    thread::scope(|both| {
        both.spawn(|| pull_the_plug(SERVER));
        both.spawn(|| pull_the_plug(SECOND));
    });
    on(LAPTOP, &format!("systemctl stop kunden-{SERVER} kunden-{SECOND}")).unwrap();
}

fn switch_on(machine: &str) {
    assert!(Command::new("orb").args(["start", machine]).status().unwrap().success());
}

/// How many orders got a yes, and which of them nobody knows any more. `port` belongs to a server that runs.
fn count(port: u16) -> (usize, Vec<String>) {
    let said = on(LAPTOP, &format!(r#"cd /tmp; cat ja/* | sort -u > ja.txt; cut -d' ' -f1 ja.txt | sort -u | xargs -n 24 | tr ' ' , > regale; : > da
        while read -r o; do i=0; until curl -fsS -m 30 "http://massen.localhost:{port}/liste?o=$o" >> da; do i=$((i+1)); [ $i -lt 40 ] || exit 1; sleep 0.5; done; done < regale
        sort -u da > da.txt; wc -l < ja.txt; comm -23 ja.txt da.txt"#));
    let said = said.unwrap();
    // What curl says while a server is still starting stands between.
    let mut lines = said.lines().filter(|line| !line.starts_with("curl:"));
    (lines.next().unwrap().trim().parse().unwrap(), lines.map(str::to_owned).collect())
}

fn tidy() {
    on(LAPTOP, &format!("systemctl stop offen-{SERVER} offen-{SECOND} kunden-{SERVER} kunden-{SECOND} 2>/dev/null; rm -rf /tmp/nur-* /tmp/ja /tmp/ja.txt /tmp/da /tmp/da.txt /tmp/regale /root/besteller.sh; true")).unwrap();
}

#[test]
#[ignore = "braucht die Test-Maschinen"]
fn beide_zugleich_aus() {
    two_servers("strom");
    let mut wrong = vec![];
    for (round, apart) in [0, 4, 15].into_iter().enumerate() {
        println!("--- {apart} s Abstand");
        order(round);
        let off = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
        both_off();
        thread::sleep(Duration::from_secs(30));
        switch_on(SERVER);
        if apart == 15 {
            // Einer ist da, und seine Kopien liegen beim anderen: Das muss der Mensch wissen, dann schaltet er ihn ein.
            thread::sleep(Duration::from_secs(6));
            let said = on(LAPTOP, "/root/akua").unwrap();
            println!("{said}");
            if !said.contains(&format!("{SERVER} wartet auf {SECOND}")) {
                wrong.push(format!("akua sagt nicht, worauf gewartet wird: {said}"));
            }
            thread::sleep(Duration::from_secs(9));
        } else {
            thread::sleep(Duration::from_secs(apart));
        }
        switch_on(SECOND);
        until("Wieder bereit", Duration::from_secs(120), LAPTOP, "/root/akua | grep -q 'Ein Server darf ausfallen'");
        let saved = [SERVER, SECOND].map(|name| on(name, &format!("journalctl --since @{off} -u akua-cello --no-pager -o cat | grep 'node log recovered' | grep -o 'entries=[0-9]*' | tr '\\n' ' '")).unwrap());
        let (orders, missing) = count(4401);
        println!("{orders} Bestellungen, {} fehlen. Beim Start nachgetragen: {saved:?}", missing.len());
        if !missing.is_empty() {
            wrong.push(format!("{apart} s Abstand: {} von {orders} fehlen, zum Beispiel {:?}", missing.len(), &missing[..missing.len().min(3)]));
        }
        if !saved.iter().any(|said| said.split_whitespace().any(|n| n != "entries=0")) {
            wrong.push(format!("{apart} s Abstand: Beim Start war nichts nachzutragen, die Runde beweist nichts"));
        }
        let said = on(LAPTOP, "/root/akua").unwrap();
        if !said.starts_with("Alles läuft.") {
            wrong.push(format!("Es fehlt nichts, aber akua sagt: {said}"));
        }
    }
    tidy();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Only one returns. It cannot wait forever, and then `akua` must not say that all is well.
#[test]
#[ignore = "braucht die Test-Maschinen"]
fn nur_einer_kommt_zurueck() {
    two_servers("allein");
    order(0);
    both_off();
    thread::sleep(Duration::from_secs(27));
    switch_on(SERVER);
    until("Die App läuft ohne den anderen", Duration::from_secs(390), LAPTOP, "/root/akua --json | grep -q '\"app-running\"'");
    let alone = on(LAPTOP, "/root/akua").unwrap();
    let (orders, missing) = count(4401);
    println!("{alone}\n{orders} Bestellungen, {} fehlen", missing.len());
    switch_on(SECOND);
    until("Wieder bereit", Duration::from_secs(120), LAPTOP, "/root/akua | grep -q 'Ein Server darf ausfallen'");
    let both = on(LAPTOP, "/root/akua").unwrap();
    println!("{both}");
    tidy();
    for said in [alone, both] {
        assert!(said.contains("kann fehlen") && said.contains(SERVER) && !said.contains("Alles läuft") && !said.contains("es fehlt nichts"), "{said}");
    }
}

/// From now on the two servers do not reach each other, also after a start. Bucket and laptop they reach as before.
fn cut_the_line() {
    let ip = |name| on(name, "ip -4 -o addr show eth0 | grep -oE '[0-9.]+/' | tr -d / | head -1").unwrap().trim().to_owned();
    for (name, other) in [(SERVER, ip(SECOND)), (SECOND, ip(SERVER))] {
        on(name, &format!("printf '[Unit]\nBefore=akua.service akua-cello.service\n[Service]\nType=oneshot\nExecStart=/bin/sh -c \"ip route replace unreachable {other}/32; ip rule add to 10.77.0.0/24 ipproto udp blackhole\"\n[Install]\nWantedBy=multi-user.target\n' > /etc/systemd/system/leitung-weg.service
            systemctl daemon-reload; systemctl enable --quiet leitung-weg.service; sync")).unwrap();
    }
}

fn mend_the_line() {
    for name in [SERVER, SECOND] {
        on(name, "systemctl disable --quiet leitung-weg.service; rm -f /etc/systemd/system/leitung-weg.service; systemctl daemon-reload
            for r in $(ip -4 route show type unreachable | cut -d' ' -f2); do ip route del unreachable $r; done; while ip rule del to 10.77.0.0/24 ipproto udp blackhole 2>/dev/null; do :; done").unwrap();
    }
}

/// Everybody reaches the bucket, only the line between the two servers is down. What one holds for the other must not be lost, and
/// must not stand still either: whoever has the copy brings it in.
#[test]
#[ignore = "braucht die Test-Maschinen"]
fn ohne_leitung_zueinander() {
    two_servers("leitung");
    let mut wrong = vec![];
    for (round, both) in [true, false].into_iter().enumerate() {
        println!("--- {}", if both { "beide aus und wieder an" } else { "nur cello auf dem ersten stirbt" });
        order(round);
        cut_the_line();
        if both {
            both_off();
            thread::sleep(Duration::from_secs(27));
            thread::scope(|all| [SERVER, SECOND].map(|name| all.spawn(move || switch_on(name))).into_iter().for_each(|one| one.join().unwrap()));
        } else {
            for name in [SERVER, SECOND] {
                on(name, "systemctl start leitung-weg.service").unwrap();
            }
            on(SERVER, "systemctl kill -s KILL akua-cello").unwrap();
            on(LAPTOP, &format!("systemctl stop kunden-{SERVER} kunden-{SECOND}")).unwrap();
        }
        let health = "curl -fsS -m 2 http://127.0.0.1:8080/.well-known/cello/health";
        for name in [SERVER, SECOND] {
            until(&format!("{name} läuft ohne den anderen"), Duration::from_secs(60), name, health);
        }
        thread::sleep(Duration::from_secs(12));
        let said = on(LAPTOP, "/root/akua").unwrap();
        println!("{said}");
        if !said.contains(&format!("{SERVER} und {SECOND} erreichen sich nicht.")) || said.contains("Schalte") || said.contains("kann fehlen") {
            wrong.push(format!("beide aus: {both}, akua sagt: {said}"));
        }
        mend_the_line();
        until("Wieder bereit", Duration::from_secs(120), LAPTOP, "/root/akua | grep -q 'Ein Server darf ausfallen'");
        // Not before: one server asks the other for its objects.
        let (orders, missing) = count(4402);
        println!("{orders} Bestellungen, {} fehlen", missing.len());
        if !missing.is_empty() {
            wrong.push(format!("beide aus: {both}, {} von {orders} fehlen", missing.len()));
        }
    }
    tidy();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
