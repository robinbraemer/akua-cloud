//! Story 2: "Server dazu", played like a user. See `maschinen` for what it needs.
//!
//!     cargo test --test story_2 -- --ignored --nocapture
mod maschinen;

use std::{
    process::Command,
    time::{Duration, Instant},
};

use maschinen::*;

/// The page as the server itself serves it, without the laptop.
const HERE: &str = "curl -fsS -m 5 -H 'Host: laden.localhost' http://127.0.0.1:8080";

#[test]
#[ignore = "braucht die Test-Maschinen"]
fn server_dazu() {
    wipe(&[SERVER, SECOND, LAPTOP]);
    let first = address(&up(&bucket_access(&new_bucket("story2"), "testbed-test-geheim")).unwrap());
    write_app("/root/app", &named("eins"));

    // Erst zwei Server, dann die App: Sie läuft gleich auf beiden.
    let join = |machine: &str, invitation: &str| on(machine, &format!("/root/akua up {invitation}"));
    assert!(join(SECOND, &invite(&format!("--server {first}"))).unwrap().contains("2 Server"));
    on(LAPTOP, DEPLOY).unwrap();
    until("Erste App auch auf dem zweiten Server", Duration::from_secs(10), SECOND, &format!("{HERE}/ | grep -q '<h1>eins<'"));

    // Noch einmal von vorn, diesmal kommt der zweite Server zu einer laufenden App dazu.
    wipe(&[SERVER, SECOND, LAPTOP]);
    let first = address(&up(&bucket_access(&new_bucket("story2"), "testbed-test-geheim")).unwrap());
    write_app("/root/app", &named("eins"));
    on(LAPTOP, &format!("{DEPLOY} --server {first}")).unwrap();
    on(LAPTOP, "systemd-run --quiet --unit=offen -E HOME=/root /root/akua open --no-browser").unwrap();
    until("akua open zeigt die Seite", Duration::from_secs(5), LAPTOP, &format!("{PAGE}/"));
    on(LAPTOP, &format!("{PAGE}/ -L -d nr=1")).unwrap();

    // Ohne Einladung, mit einer erfundenen und mit einer abgelaufenen kommt niemand hinein.
    let refused = |machine: &str, invitation: &str, why: &str| {
        let said = join(machine, invitation).unwrap_err();
        assert!(said.contains(why), "{said}");
        on(machine, "! systemctl is-active -q akua && [ ! -e /etc/akua/cello.env ]").unwrap();
    };
    refused(SECOND, "", "Es fehlt eine Einladung");
    refused(SECOND, &format!("00000000000000000000000000000000@{first}"), "gibt es nicht");
    let expired = invite("");
    on(SERVER, "sed -i 's/\"until\":[0-9]*/\"until\":1/' /var/lib/akua/invitations/*").unwrap();
    // Erst nach dem Ablauf, sonst räumt die nächste Einladung sie weg.
    refused(SECOND, &expired, "abgelaufen");

    // Ein Befehl, und der zweite Server gehört dazu. Besucher merken nichts.
    let invitation = invite("");
    visitors_start();
    // Beim ersten Versuch stirbt er, kaum dass er dazugehört. Dieselbe Einladung gilt für ihn weiter.
    on(SECOND, &format!("/root/akua up {invitation} >/dev/null 2>&1 & p=$!; i=0; until [ -e /var/lib/akua/cloud.json ]; do i=$((i+1)); [ $i -lt 900000 ] || exit 1; done; kill -9 $p; [ ! -e /etc/akua/cello.env ]")).unwrap();
    let start = Instant::now();
    let said = join(SECOND, &invitation).unwrap();
    println!("Zweiter Server dabei nach {:.1?}: {}", start.elapsed(), said.trim());
    assert!(said.contains("2 Server"));
    assert!(on(SECOND, &format!("{HERE}/")).unwrap().contains("1 Bestellung<"), "der zweite Server sieht die Bestellung nicht");

    // Dieselbe Einladung lässt keinen weiteren hinein, dem ersten schadet sie nicht.
    refused(LAPTOP, &invitation, "schon benutzt");
    assert!(join(SECOND, &invitation).unwrap().contains("2 Server"));

    // Eine neue Fassung und eine neue Bestellung sind sofort auf beiden.
    write_app("/root/app", &named("zwei"));
    on(LAPTOP, DEPLOY).unwrap();
    on(SECOND, &format!("{HERE}/ | grep -q '<h1>zwei<'")).unwrap();
    on(SECOND, &format!("{HERE}/ -d nr=2")).unwrap();
    on(LAPTOP, &format!("{PAGE}/ | grep -q '2 Bestellungen<'")).unwrap();
    let (good, bad) = visitors_stop();
    println!("{good} Seiten während der zweite Server dazukam, {bad} fehlgeschlagen");
    assert!(good > 50 && bad == 0);

    // Viele offene Verbindungen zum Nachbarn halten niemanden auf.
    on(SERVER, "address=$(ss -ltnp | grep akua | grep -o '127[0-9.]*:8081') && bash -c \"for i in \\$(seq 300); do exec {fd}<>/dev/tcp/${address%:*}/8081; done; [ \\$(curl -s -m 3 -o /dev/null -w '%{http_code}' http://$address/state) = 401 ]\"").unwrap();

    // Nach einem Neustart ist er von selbst wieder dabei.
    assert!(Command::new("orb").args(["restart", SECOND]).status().unwrap().success());
    until("Zweiter Server neu gestartet, Seite wieder da", Duration::from_secs(20), SECOND, &format!("{HERE}/ | grep -q '2 Bestellungen<'"));
    // Gleich danach hält der erste ihn noch für verschwunden. Die neue Fassung kommt trotzdem an.
    write_app("/root/app", &named("drei"));
    on(LAPTOP, DEPLOY).unwrap();
    until("Neue Fassung auch dort", Duration::from_secs(5), SECOND, &format!("{HERE}/ | grep -q '<h1>drei<'"));

    // Die IP ist nur ein Hinweis: Sie wechselt im laufenden Betrieb, und alle finden ihn wieder.
    on(SECOND, "old=$(ip -4 -o addr show eth0 | awk '$4 !~ /^10\\.77/ {print $4}') && gateway=$(ip route | awk '/^default/{print $3}') && ip addr add $(echo $old | cut -d. -f1-3).201/24 dev eth0 && ip addr del $old dev eth0 && ip route replace default via $gateway").unwrap();
    until("Der erste Server kennt die neue IP", Duration::from_secs(15), SERVER, "grep -q [.]201: /var/lib/akua/cloud.json");
    write_app("/root/app", &named("vier"));
    on(LAPTOP, DEPLOY).unwrap();
    until("Neue Fassung auch dort", Duration::from_secs(5), SECOND, &format!("{HERE}/ | grep -q '<h1>vier<'"));
    assert!(Command::new("orb").args(["restart", SECOND]).status().unwrap().success());
    until("Zurück auf der alten IP, Seite wieder da", Duration::from_secs(20), SECOND, &format!("{HERE}/ | grep -q '<h1>vier<'"));
}
