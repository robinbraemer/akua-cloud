//! Story 4: "Auf einen Blick", played like a user. See `maschinen` for what it needs.
//!
//!     cargo test --test story_4 -- --ignored --nocapture
mod maschinen;

use std::{process::Command, time::Duration};

use maschinen::*;
use serde_json::Value;

/// What a person reads must be what an agent gets.
fn look() -> (String, Value) {
    let agent: Value = serde_json::from_str(&on(LAPTOP, "/root/akua --json").unwrap()).unwrap();
    let person = on(LAPTOP, "/root/akua").unwrap();
    assert!(person.starts_with(agent["summary"].as_str().unwrap()), "Mensch und Agent bekommen Verschiedenes: {person}\n{agent}");
    (person, agent)
}

/// What each server says if only it is asked. Usually the fastest answers, and nobody knows which one that is.
fn each() -> Vec<String> {
    let said = on(LAPTOP, r#"cd /root/.config/akua-cloud; sort servers | while read -r server || [ -n "$server" ]; do
        mkdir -p /tmp/nur-einer; cp key /tmp/nur-einer/; echo "$server" > /tmp/nur-einer/servers; AKUA_HOME=/tmp/nur-einer /root/akua | head -1; done"#);
    said.unwrap().lines().map(str::to_owned).collect()
}

#[test]
#[ignore = "braucht die Test-Maschinen"]
fn auf_einen_blick() {
    wipe(&[SERVER, SECOND, LAPTOP]);
    let (person, agent) = look();
    assert!(agent["state"] == "no-cloud" && person.contains("akua up --owner"), "{person}");

    let first = address(&up(&bucket_access(&new_bucket("story4"), "testbed-test-geheim")).unwrap());
    write_app("/root/app", &named("eins"));
    on(LAPTOP, &format!("{DEPLOY} --server {first}")).unwrap();
    let (person, agent) = look();
    println!("--- Ein Server:\n{person}");
    assert!(agent["may_lose_a_server"] == false && agent["todo"][0]["command"] == "akua invite", "{agent}");

    on(SECOND, &format!("/root/akua up {}", invite(""))).unwrap();
    // Ab jetzt gilt es, egal wer antwortet.
    let (person, agent) = look();
    assert_eq!(each(), ["Alles läuft. Ein Server darf ausfallen."; 2]);
    println!("--- Zwei Server:\n{person}");
    assert!(agent["state"] == "app-running" && agent["todo"].as_array().unwrap().is_empty(), "{agent}");

    on(SECOND, "curl -fsS -m 5 -H 'Host: laden.localhost' http://127.0.0.1:8080/ -d nr=1").unwrap();
    // Und keinen Augenblick länger.
    cut_off(SERVER);
    let (person, agent) = look();
    println!("--- Einer gerade eben weg:\n{person}");
    assert!(agent["may_lose_a_server"] == false, "{person}");
    pull_the_plug(SERVER);
    until("Ausfall gemeldet", Duration::from_secs(10), LAPTOP, "/root/akua | grep -q 'Ein Server ist weg. Die App läuft weiter'");
    let (person, agent) = look();
    println!("--- Einer weg:\n{person}");
    assert!(agent["may_lose_a_server"] == false && person.contains(&format!("Schalte {SERVER} wieder ein")), "{person}");

    // Der zweite wird später so zurückkommen, dass cello auf ihm noch nicht läuft.
    on(SECOND, "systemctl disable akua-cello akua-cello.path").unwrap();
    pull_the_plug(SECOND);
    let (person, agent) = look();
    println!("--- Beide weg:\n{person}");
    assert_eq!(agent["state"], "no-server-answers");

    // Nur einer kommt zurück. Alles Bestätigte lag schon im Speicher, also fehlt nichts und er muss auf niemanden warten.
    assert!(Command::new("orb").args(["start", SERVER]).status().unwrap().success());
    until("Einer wieder da", Duration::from_secs(30), LAPTOP, "/root/akua | grep -q 'Ein Server ist weg. Die App läuft weiter'");
    let (person, _) = look();
    println!("--- Einer allein zurück:\n{person}");
    assert!(!person.contains("es fehlt nichts"));

    // Der andere meldet sich, aber stirbt wieder, bevor cello dort lief.
    assert!(Command::new("orb").args(["start", SECOND]).status().unwrap().success());
    until("Der andere ist da, noch ohne cello", Duration::from_secs(30), LAPTOP, "/root/akua | grep -q 'Gerade darf'");
    on(SECOND, "systemctl enable akua-cello akua-cello.path").unwrap();
    pull_the_plug(SECOND);
    until("Der andere ist wieder weg", Duration::from_secs(10), LAPTOP, "/root/akua | grep -q 'Ein Server ist weg'");
    let (person, _) = look();
    assert!(!person.contains("es fehlt nichts"), "{person}");

    assert!(Command::new("orb").args(["start", SECOND]).status().unwrap().success());
    until("Beide wieder da", Duration::from_secs(30), LAPTOP, "/root/akua | grep -q 'Alles läuft. Ein Server darf ausfallen'");
    until("Die Bestellung ist noch da", Duration::from_secs(10), SECOND, "curl -fsS -m 5 -H 'Host: laden.localhost' http://127.0.0.1:8080/ | grep -q '1 Bestellung<'");
}
