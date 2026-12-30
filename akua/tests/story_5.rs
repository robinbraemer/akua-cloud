//! Story 5: "Viele Apps, alles privat", played like a user. See `maschinen` for what it needs.
//!
//!     cargo test --test story_5 -- --ignored --nocapture
mod maschinen;

use std::{
    thread,
    time::{Duration, Instant},
};

use maschinen::*;

/// Exports the same class as the shop. Says hello over a WebSocket and counts how often its cron ran. What it was born with is
/// only in memory, so it tells whether the object was started again.
const CLOCK: &str = r#"import { DurableObject } from "cloudflare:workers";
export class Laden extends DurableObject {
  born = crypto.randomUUID();
  fetch() {
    const [browser, here] = Object.values(new WebSocketPair());
    here.accept();
    here.send("Hallo aus der Uhr");
    return new Response(null, { status: 101, webSocket: browser });
  }
  async tick() { await this.ctx.storage.put("n", (await this.count()) + 1); }
  birth() { return this.born; }
  async count() { return (await this.ctx.storage.get("n")) ?? 0; }
}
const clock = (env) => env.UHR.get(env.UHR.idFromName("eins"));
export default {
  fetch: async (request, env) => request.headers.get("upgrade") ? clock(env).fetch(request) : new Response(`FASSUNG, ${await clock(env).count()} Mal, geboren ${await clock(env).birth()}`),
  scheduled: (event, env) => clock(env).tick(),
};"#;

/// One step that takes eight seconds. Counts how often it began and how often it got to the end.
const WORKFLOW: &str = r#"import { DurableObject, WorkflowEntrypoint } from "cloudflare:workers";
export class Merker extends DurableObject {
  async plus(was) { await this.ctx.storage.put(was, (await this.wie(was)) + 1); }
  async wie(was) { return (await this.ctx.storage.get(was)) ?? 0; }
}
const merker = (env) => env.MERKER.getByName("eins");
export class Ablauf extends WorkflowEntrypoint {
  async run(event, step) {
    await step.do("lang", async () => {
      await merker(this.env).plus("begonnen");
      await new Promise((weiter) => setTimeout(weiter, 8000));
      await merker(this.env).plus("fertig");
    });
  }
}
export default { fetch: async (request, env) => {
  if (request.method === "POST") await env.ABLAUF.create();
  return new Response(`begonnen ${await merker(env).wie("begonnen")}, fertig ${await merker(env).wie("fertig")}`);
} };"#;

fn write_clock(name: &str, code: &str) {
    let config = format!(
        r#"{{ "name": "{name}", "main": "index.js", "compatibility_date": "2026-01-01", "triggers": {{ "crons": ["* * * * *"] }},
        "durable_objects": {{ "bindings": [{{ "name": "UHR", "class_name": "Laden" }}] }}, "migrations": [{{ "tag": "v1", "new_sqlite_classes": ["Laden"] }}] }}"#
    );
    on(LAPTOP, &format!("mkdir -p /root/uhr/{name}; cd /root/uhr/{name}; cat > wrangler.json <<'ENDE'\n{config}\nENDE\ncat > index.js <<'ENDE'\n{code}\nENDE")).unwrap();
}

fn deploy_clock(name: &str, arguments: &str) -> Result<String, String> {
    on(LAPTOP, &format!("cd /root/uhr/{name} && /root/akua deploy {arguments}"))
}

fn see(app: &str) -> Result<String, String> {
    on(LAPTOP, &format!("curl -fsS -m 5 http://{app}.localhost:4400/"))
}

fn apps() -> Vec<String> {
    let report: serde_json::Value = serde_json::from_str(&on(LAPTOP, "/root/akua --json").unwrap()).unwrap();
    report["apps"].as_array().unwrap().iter().map(|a| a.as_str().unwrap().to_owned()).collect()
}

#[test]
#[ignore = "braucht die Test-Maschinen"]
fn many_apps_all_private() {
    wipe(&[SERVER, SECOND, LAPTOP]);
    let first = address(&up(&bucket_access(&new_bucket("story5"), "testbed-test-geheim")).unwrap());
    write_app("/root/app", &named("Laden"));
    on(LAPTOP, &format!("{DEPLOY} --server {first}")).unwrap();
    on(LAPTOP, "systemd-run --quiet --unit=offen -E HOME=/root /root/akua open --no-browser").unwrap();
    until("akua open zeigt den Laden", Duration::from_secs(5), LAPTOP, &format!("{PAGE}/"));

    // Dieselbe App als Staging, und eine dritte mit derselben Klasse: Jede hat ihre eigenen Daten.
    println!("{}", on(LAPTOP, &format!("{DEPLOY} --env staging")).unwrap().lines().next().unwrap());
    write_clock("uhr", CLOCK);
    deploy_clock("uhr", "").unwrap();
    on(LAPTOP, &format!("{PAGE}/ -L -d nr=1")).unwrap();
    assert!(see("laden").unwrap().contains("1 Bestellung<"));
    assert!(see("laden-staging").unwrap().contains("0 Bestellungen<"));
    assert!(see("uhr").unwrap().contains("FASSUNG"));
    assert_eq!(apps(), ["laden", "laden-staging", "uhr"]);
    let list = on(LAPTOP, "curl -fsS http://localhost:4400/").unwrap();
    assert!(apps().iter().all(|app| list.contains(&format!("http://{app}.localhost:4400/"))), "{list}");
    assert!(see("fremd").unwrap_err().contains("404"));
    // Eine fremde Webseite, die ihren Namen auf diesen Rechner zeigen lässt, bekommt nichts, auch keine Liste.
    for host in ["laden.boese.example", "boese.example", "127.0.0.1"] {
        let said = on(LAPTOP, &format!("curl -s -m 5 -H 'Host: {host}' http://localhost:4400/")).unwrap();
        assert!(!said.contains("Bestellung") && !said.contains("laden"), "{host}: {said}");
    }
    // Einen WebSocket oder ein Formular darf jede Seite schicken. Der Browser sagt dazu, von welcher es kommt.
    for (origin, code) in [("https://boese.example", "403"), ("http://localhost.boese.example", "403"), ("http://laden.localhost:4400", "200")] {
        let said = on(LAPTOP, &format!("curl -s -m 5 -o /dev/null -w '%{{http_code}}' -H 'Origin: {origin}' http://laden.localhost:4400/")).unwrap();
        assert_eq!(said, code, "{origin}");
    }
    assert!(on(LAPTOP, "/root/akua open fremd --port 4499 --no-browser").unwrap_err().contains("Es gibt: laden, laden-staging, uhr"));

    // WebSockets gehen in jeder App.
    let hello = on(LAPTOP, "curl -sN -m 2 ws://uhr.localhost:4400/; true").unwrap();
    assert!(hello.contains("Hallo aus der Uhr"), "{hello}");

    // Ein kaputter Deploy, erst einer bekannten, dann einer neuen App: Die anderen merken nichts, auch nicht für einen Moment.
    let birth = |app: &str| see(app).unwrap().split("geboren ").nth(1).unwrap().to_owned();
    let (born, started) = (birth("uhr"), Instant::now());
    let listener = thread::spawn(|| on(LAPTOP, "curl -sN -m 20 ws://uhr.localhost:4400/; echo $?"));
    visitors_start();
    write_clock("uhr", BROKEN);
    let broken = deploy_clock("uhr", "").unwrap_err();
    assert!(broken.contains("Die alte Version läuft weiter"), "{broken}");
    assert!(see("uhr").unwrap().contains("FASSUNG"));
    write_clock("neu", BROKEN);
    let broken = deploy_clock("neu", "").unwrap_err();
    assert!(broken.contains("Deine anderen Apps laufen weiter"), "{broken}");
    assert_eq!(apps(), ["laden", "laden-staging", "uhr"]);
    write_clock("neu", &CLOCK.replace("FASSUNG", "repariert"));
    deploy_clock("neu", "").unwrap();
    assert!(see("neu").unwrap().contains("repariert"));
    // Das Durable Object der Uhr lief die ganze Zeit weiter, und die offene Verbindung auch: 28 heißt, curl hat selbst aufgelegt.
    assert_eq!(birth("uhr"), born);
    assert!(listener.join().unwrap().unwrap().trim_end().ends_with("28"));
    println!("Die Uhr überlebte die Deploys der anderen, offen seit {:.0?}", started.elapsed());
    write_clock("uhr", &CLOCK.replace("FASSUNG", "zwei"));
    deploy_clock("uhr", "").unwrap();
    assert!(see("uhr").unwrap().contains("zwei") && see("laden").unwrap().contains("1 Bestellung<"));
    until("Eine neue Fassung startet ihre eigenen Objekte neu", Duration::from_secs(10), LAPTOP, &format!("! curl -fsS -m 5 http://uhr.localhost:4400/ | grep -q {born}"));
    let (good, bad) = visitors_stop();
    println!("{good} Seiten im Laden während der Deploys, {bad} fehlgeschlagen");
    assert!(good > 50 && bad == 0);

    // Ein Workflow ist mitten in einem Schritt, als eine andere App kommt: Er läuft zu Ende und fängt nicht noch einmal an.
    let config = r#"{ "name": "ablauf", "main": "index.js", "compatibility_date": "2026-01-01", "workflows": [{ "name": "ablauf", "binding": "ABLAUF", "class_name": "Ablauf" }],
        "durable_objects": { "bindings": [{ "name": "MERKER", "class_name": "Merker" }] }, "migrations": [{ "tag": "v1", "new_sqlite_classes": ["Merker"] }] }"#;
    on(LAPTOP, &format!("mkdir -p /root/uhr/ablauf; cd /root/uhr/ablauf; cat > wrangler.json <<'ENDE'\n{config}\nENDE\ncat > index.js <<'ENDE'\n{WORKFLOW}\nENDE")).unwrap();
    deploy_clock("ablauf", "").unwrap();
    on(LAPTOP, "curl -fsS -m 5 -X POST http://ablauf.localhost:4400/").unwrap();
    until("Der Workflow hat begonnen", Duration::from_secs(10), LAPTOP, "curl -fsS -m 5 http://ablauf.localhost:4400/ | grep -q 'begonnen 1, fertig 0'");
    write_clock("uhr", &CLOCK.replace("FASSUNG", "drei"));
    deploy_clock("uhr", "").unwrap();
    assert_eq!(see("ablauf").unwrap(), "begonnen 1, fertig 0", "der Deploy war nicht mitten im Schritt");
    until("Der Workflow ist fertig", Duration::from_secs(30), LAPTOP, "curl -fsS -m 5 http://ablauf.localhost:4400/ | grep -q 'fertig 1'");
    assert_eq!(see("ablauf").unwrap(), "begonnen 1, fertig 1");

    // Von außen kommt niemand herein: Kein Port für Apps ist offen, und die Haustür selbst kann niemand ersetzen.
    let ip = on(SERVER, "hostname -I").unwrap().split_whitespace().next().unwrap().to_owned();
    for port in [80, 443, 4400, 8080, 8081] {
        assert!(on(SECOND, &format!("curl -sS -m 2 http://{ip}:{port}/")).is_err(), "Port {port} ist offen");
    }
    write_clock("akua-door", CLOCK);
    assert!(deploy_clock("akua-door", "").unwrap_err().contains("anderen Namen"));

    // Eine App nutzt das Objekt einer anderen, wie bei Cloudflare mit script_name. Die Haustür lässt sich so nicht erreichen.
    let other = |name: &str, bindings: &str| {
        let config = format!(r#"{{ "name": "{name}", "main": "index.js", "compatibility_date": "2026-01-01", {bindings} }}"#);
        let code = r#"export default { fetch: async (request, env) => new Response("Es sind " + await env.LADEN.get(env.LADEN.idFromName("eins")).anzahl()) };"#;
        on(LAPTOP, &format!("mkdir -p /root/uhr/{name}; cd /root/uhr/{name}; cat > wrangler.json <<'ENDE'\n{config}\nENDE\ncat > index.js <<'ENDE'\n{code}\nENDE")).unwrap();
        deploy_clock(name, "")
    };
    let binding = |class: &str, script: &str| format!(r#""durable_objects": {{ "bindings": [{{ "name": "LADEN", "class_name": "{class}", "script_name": "{script}" }}] }}"#);
    other("zaehler", &binding("Laden", "laden")).unwrap();
    assert!(see("zaehler").unwrap().contains("Es sind 1"));
    let missing = other("falsch", &binding("Gibtsnicht", "laden")).unwrap_err();
    assert!(missing.contains("Gibtsnicht"), "{missing}");
    assert!(other("durch-die-tuer", r#""services": [{ "binding": "T", "service": "akua-door" }]"#).unwrap_err().contains("Haustür"));

    // Ein zweiter Server. Zwei neue Apps kommen im selben Moment, jede über einen anderen: Beide sind danach da.
    on(SECOND, &format!("/root/akua up {}", invite(""))).unwrap();
    let second = on(SECOND, "cat /var/lib/akua/address").unwrap();
    for name in ["links", "rechts"] {
        write_clock(name, &CLOCK.replace("FASSUNG", name));
    }
    let (over_first, over_second) = (format!("--server {first}"), format!("--server {second}"));
    let left = thread::spawn({
        let over_first = over_first.clone();
        move || deploy_clock("links", &over_first)
    });
    deploy_clock("rechts", &over_second).unwrap();
    left.join().unwrap().unwrap();
    for app in ["links", "rechts"] {
        until(&format!("{app} ist da"), Duration::from_secs(15), LAPTOP, &format!("curl -fsS -m 5 http://{app}.localhost:4400/ | grep -q {app}"));
    }
    assert_eq!(apps(), ["ablauf", "laden", "laden-staging", "links", "neu", "rechts", "uhr", "zaehler"]);

    // Zwei Apps ändern sich im selben Moment, und jede für sich ginge: Die eine braucht das Objekt der anderen, die andere gibt es auf.
    // Zusammen starten sie nicht. Also darf genau eine von beiden durchkommen, und danach geht jeder andere Deploy weiter.
    for round in 0..3 {
        let (needs, gives) = (format!("braucht-{round}"), format!("gibt-{round}"));
        let plain = r#"export default { fetch: () => new Response("da") };"#;
        let config = |name: &str, more: &str| format!(r#"{{ "name": "{name}", "main": "index.js", "compatibility_date": "2026-01-01"{more} }}"#);
        let write = |name: &str, config: String, code: &str| on(LAPTOP, &format!("mkdir -p /root/uhr/{name}; cd /root/uhr/{name}; cat > wrangler.json <<'ENDE'\n{config}\nENDE\ncat > index.js <<'ENDE'\n{code}\nENDE")).unwrap();
        write_clock(&gives, CLOCK);
        write(&needs, config(&needs, ""), plain);
        deploy_clock(&gives, "").unwrap();
        deploy_clock(&needs, "").unwrap();
        write(&needs, config(&needs, &format!(", {}", binding("Laden", &gives))), plain);
        write(&gives, config(&gives, ""), plain);
        let needing = thread::spawn({
            let over_first = over_first.clone();
            move || deploy_clock(&needs, &over_first)
        });
        let giving = deploy_clock(&gives, &over_second);
        let needing = needing.join().unwrap();
        assert!(needing.is_ok() != giving.is_ok(), "{needing:?}\n{giving:?}");
        let lost = needing.as_ref().err().or(giving.as_ref().err()).unwrap();
        assert!(lost.contains("no active script exports"), "{lost}");
        println!("Durch kam: {}", if needing.is_ok() { "die es braucht" } else { "die es aufgibt" });
        write_clock("neu", &CLOCK.replace("FASSUNG", &format!("danach-{round}")));
        deploy_clock("neu", "").unwrap();
    }

    // Die Leitung zwischen den beiden ist weg, und über jeden kommt etwas Neues. Keiner dreht zurück, was über den anderen kam.
    // Haben sie eine zweite Adresse, dann spricht darüber der Speicher weiter (TCP), iroh aber nicht (UDP).
    let other_ip = on(SECOND, "hostname -I").unwrap().split_whitespace().next().unwrap().to_owned();
    let cut = on(SERVER, &format!("date +%s; ip route add blackhole {other_ip}/32; ip rule add to 10.77.0.0/24 ipproto udp blackhole")).unwrap();
    until("Sie hören nichts mehr voneinander", Duration::from_secs(20), SERVER, &format!("journalctl -u akua --since @{} | grep -q 'nicht erreichbar'", cut.trim()));
    for (name, text, over) in [("links", "allein-eins", &over_first), ("links", "allein-zwei", &over_second), ("rechts", "allein-drei", &over_first), ("einsam", "allein-vier", &over_second), ("rechts", "allein-fünf", &over_first)] {
        write_clock(name, &CLOCK.replace("FASSUNG", text));
        println!("{}", deploy_clock(name, over).unwrap().lines().next().unwrap());
    }
    on(SERVER, &format!("ip route del blackhole {other_ip}/32; ip rule del to 10.77.0.0/24 ipproto udp blackhole")).unwrap();
    for machine in [SERVER, SECOND] {
        for (app, text) in [("links", "allein-zwei"), ("rechts", "allein-fünf"), ("einsam", "allein-vier")] {
            until(&format!("{app} auf {machine} ist die letzte Fassung"), Duration::from_secs(45), machine, &format!("curl -fsS -m 5 -H 'Host: {app}.localhost' http://127.0.0.1:8080/ | grep -q {text}"));
        }
    }
    assert_eq!(apps(), ["ablauf", "braucht-0", "braucht-1", "braucht-2", "einsam", "gibt-0", "gibt-1", "gibt-2", "laden", "laden-staging", "links", "neu", "rechts", "uhr", "zaehler"]);

    // Cron läuft in jeder App, und in jeder Minute nur einmal, obwohl es zwei Server sind.
    until("Cron lief in zwei Apps", Duration::from_secs(75), LAPTOP, "for a in uhr rechts; do curl -fsS -m 5 http://$a.localhost:4400/ | grep -vq ' 0 Mal' || exit 1; done");
    println!("{}, {}", see("uhr").unwrap(), see("rechts").unwrap());
    on(LAPTOP, "systemctl stop offen").unwrap();
}
