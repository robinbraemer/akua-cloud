//! Story 1: "App online", played like a user. See `maschinen` for what it needs.
//!
//! The laptop is not the Mac because OrbStack does not reliably forward UDP after a restart.
//!
//!     cargo test --test story_1 -- --ignored --nocapture
mod maschinen;

use std::{
    process::Command,
    thread,
    time::{Duration, Instant},
};

use maschinen::*;

#[test]
#[ignore = "braucht die Test-Maschinen"]
fn app_online() {
    wipe(&[SERVER, LAPTOP]);
    // Ohne Zugang zum Speicher sagt es, was fehlt. Und schon die erste Fassung ist kaputt: Danach geht die richtige trotzdem.
    assert!(up("").unwrap_err().contains("AKUA_BUCKET"));
    let server = address(&up(&bucket_access(&new_bucket("kaputt"), "testbed-test-geheim")).unwrap());
    write_app("/root/app", BROKEN);
    let broken = on(LAPTOP, &format!("{DEPLOY} --server {server}")).unwrap_err();
    assert!(broken.contains("Die neue Version startet nicht"), "{broken}");
    // Auch mit einem anderen Namen.
    write_app("/root/app", &named("repariert"));
    on(LAPTOP, "sed -i 's/\"laden\"/\"anders\"/' /root/app/wrangler.jsonc").unwrap();
    on(LAPTOP, &format!("{DEPLOY} --server {server}")).unwrap();

    // Ganz von vorn, diesmal mit der Uhr.
    wipe(&[SERVER, LAPTOP]);
    let bucket = new_bucket("story1");
    let access = bucket_access(&bucket, "testbed-test-geheim");
    write_app("/root/app", &named("eins"));
    let start = Instant::now();
    let address = address(&up(&access).unwrap());
    let after_up = start.elapsed();
    on(LAPTOP, &format!("{DEPLOY} --server {address}")).unwrap();
    let total = start.elapsed();
    println!("Server bereit nach {after_up:.1?}, App online nach {total:.1?}");

    // Ein fremder Laptop kommt nicht hinein, und zwar weil der Server ihn abweist.
    assert!(on(LAPTOP, &format!("cd /root/app && AKUA_HOME=/tmp/fremd /root/akua deploy --server {address}")).is_err());
    on(LAPTOP, "cp /root/.config/akua-cloud/servers /tmp/fremd/; AKUA_HOME=/tmp/fremd timeout 4 /root/akua open --port 4499 --no-browser & sleep 1; ! curl -sS -m 2 http://localhost:4499/").unwrap();
    until("Fremder Laptop steht im Protokoll", Duration::from_secs(5), SERVER, "[ $(journalctl -u akua --since -20s | grep -c 'abgelehnt.*kennt dich nicht') -ge 2 ]");

    on(LAPTOP, "systemd-run --quiet --unit=offen -E HOME=/root /root/akua open --no-browser").unwrap();
    until("akua open zeigt die Seite", Duration::from_secs(5), LAPTOP, &format!("{PAGE}/"));
    assert!(on(LAPTOP, &format!("{PAGE}/ -L -d nr=1")).unwrap().contains("1 Bestellung<"));

    // Fünf neue Fassungen, während dauernd Besucher da sind.
    visitors_start();
    for round in 0..5 {
        write_app("/root/app", &named(&format!("zwei-{round}")));
        println!("{}", on(LAPTOP, DEPLOY).unwrap().lines().next().unwrap());
        let page = on(LAPTOP, &format!("{PAGE}/")).unwrap();
        assert!(page.contains(&format!("zwei-{round}<")) && page.contains("1 Bestellung<"), "nach dem Deploy kommt noch die alte Fassung");
    }
    // Zwei Deploys zur selben Zeit: beide gehen, einer davon bleibt.
    write_app("/root/app", &named("beide-a"));
    write_app("/root/app2", &named("beide-b"));
    on(LAPTOP, "cd /root/app && /root/akua deploy & a=$!; cd /root/app2 && /root/akua deploy && wait $a").unwrap();
    on(LAPTOP, &format!("{PAGE}/ | grep -q '<h1>beide-[ab]<'")).unwrap();
    // `akua up` noch einmal ändert nichts. Ein falscher Schlüssel oder ein anderer Speicher wird abgelehnt.
    up("").unwrap();
    up(&access).unwrap();
    println!("Falscher Schlüssel: {}", up(&bucket_access(&bucket, "falsch")).unwrap_err().trim());
    assert!(up(&bucket_access("s3://cloud/anderer", "testbed-test-geheim")).unwrap_err().contains("anderen Speicher"));
    let (good, bad) = visitors_stop();
    println!("{good} Seiten während neuer Fassungen und zweimal `akua up`, {bad} fehlgeschlagen");
    assert!(good > 50 && bad == 0);

    // Eine kaputte Fassung ändert nichts.
    write_app("/root/app", &named("drei"));
    on(LAPTOP, DEPLOY).unwrap();
    write_app("/root/app", BROKEN);
    let broken = on(LAPTOP, DEPLOY).unwrap_err();
    assert!(broken.contains("Die alte Version läuft weiter"), "{broken}");
    let page_is_back = format!("{PAGE}/ | grep '1 Bestellung<' && {PAGE}/ | grep -q '<h1>drei<'");
    on(LAPTOP, &page_is_back).unwrap();

    // Das Programm stirbt mitten in einem kaputten Deploy: Die alte Fassung hat nie aufgehört zu gelten.
    let before = active(&bucket);
    let killer = thread::spawn(|| on(SERVER, &format!("{REHEARSING}; systemctl kill -s KILL akua")));
    thread::sleep(Duration::from_millis(500));
    assert!(on(LAPTOP, DEPLOY).is_err());
    killer.join().unwrap().expect("der Deploy wurde nicht mittendrin getroffen");
    // Ihre Seite war nie weg. Nur der Weg vom Laptop führt durch `akua`, und das startet systemd nach einer Sekunde neu.
    on(SERVER, &format!("{HERE} | grep -q '<h1>drei<'")).unwrap();
    assert_eq!(active(&bucket), before);
    // Gewartet wird nur auf irgendeine Antwort. Schon die erste muss die alte Fassung sein.
    until("Weg vom Laptop wieder da", Duration::from_secs(5), LAPTOP, &format!("{PAGE}/ -o /tmp/erste"));
    on(LAPTOP, "grep '<h1>drei<' /tmp/erste").unwrap();
    on(LAPTOP, &page_is_back).unwrap();

    // Beide Programme sterben hart, dann startet die ganze Maschine neu. `akua open` läuft einfach weiter.
    for unit in ["akua", "akua-cello"] {
        on(SERVER, &format!("systemctl kill -s KILL {unit}")).unwrap();
        until(&format!("{unit} getötet, Seite wieder da"), Duration::from_secs(20), LAPTOP, &page_is_back);
    }
    assert!(Command::new("orb").args(["restart", SERVER]).status().unwrap().success());
    until("Server neu gestartet, Seite wieder da", Duration::from_secs(20), LAPTOP, &page_is_back);

    assert!(total < Duration::from_secs(5), "App online erst nach {total:.1?}");
}
