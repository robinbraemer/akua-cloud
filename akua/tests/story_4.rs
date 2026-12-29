//! Story 4: "Auf einen Blick", played like a user. See `maschinen` for what it needs.
//!
//!     cargo test --test story_4 -- --ignored --nocapture
mod maschinen;

use std::{process::Command, thread, time::Duration};

use maschinen::*;
use serde_json::Value;

/// What a person reads must be what an agent gets.
fn look() -> (String, Value) {
    // The servers hear from each other every second, so two looks may differ for a moment.
    for _ in 0..10 {
        let agent: Value = serde_json::from_str(&on(LAPTOP, "/root/akua --json").unwrap()).unwrap();
        let person = on(LAPTOP, "/root/akua").unwrap();
        if person.starts_with(agent["summary"].as_str().unwrap()) {
            return (person, agent);
        }
        thread::sleep(Duration::from_millis(500));
    }
    panic!("Mensch und Agent bekommen Verschiedenes");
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
    until("Ein Server darf ausfallen", Duration::from_secs(5), LAPTOP, "/root/akua | grep -q 'Ein Server darf ausfallen'");
    let (person, agent) = look();
    println!("--- Zwei Server:\n{person}");
    assert!(agent["state"] == "app-running" && agent["todo"].as_array().unwrap().is_empty(), "{agent}");

    on(SECOND, "curl -fsS -m 5 -H 'Host: laden.localhost' http://127.0.0.1:8080/ -d nr=1").unwrap();
    pull_the_plug(SERVER);
    until("Ausfall gemeldet", Duration::from_secs(10), LAPTOP, "/root/akua | grep -q 'Ein Server ist weg, es fehlt nichts'");
    let (person, agent) = look();
    println!("--- Einer weg:\n{person}");
    assert!(agent["may_lose_a_server"] == false && person.contains(&format!("Schalte {SERVER} wieder ein")), "{person}");

    pull_the_plug(SECOND);
    let (person, agent) = look();
    println!("--- Beide weg:\n{person}");
    assert_eq!(agent["state"], "no-server-answers");

    // Nur einer kommt zurück. Er weiß nicht, ob der andere mehr hatte, also verspricht er nichts.
    assert!(Command::new("orb").args(["start", SERVER]).status().unwrap().success());
    until("Einer wieder da", Duration::from_secs(30), LAPTOP, "/root/akua | grep -q 'Waren beide zugleich aus'");
    let (person, _) = look();
    println!("--- Einer allein zurück:\n{person}");
    assert!(!person.contains("es fehlt nichts"));

    assert!(Command::new("orb").args(["start", SECOND]).status().unwrap().success());
    until("Beide wieder da", Duration::from_secs(30), LAPTOP, "/root/akua | grep -q 'Alles läuft. Ein Server darf ausfallen'");
    until("Die Bestellung ist noch da", Duration::from_secs(10), SECOND, "curl -fsS -m 5 -H 'Host: laden.localhost' http://127.0.0.1:8080/ | grep -q '1 Bestellung<'");
}
