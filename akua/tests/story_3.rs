//! Story 3: "Ausfall", played like a user. See `maschinen` for what it needs.
//!
//!     cargo test --test story_3 -- --ignored --nocapture
mod maschinen;

use std::{
    collections::HashSet,
    process::Command,
    thread,
    time::Duration,
};

use maschinen::*;

/// The shop, and a page that lists every order it has.
fn shop(name: &str) -> String {
    let app = named(name)
        .replace("  anzahl() {", "  nummern() { return this.ctx.storage.sql.exec(\"SELECT nr FROM bestellung\").toArray().map((z) => z.nr); }\n  anzahl() {")
        .replace("    const n = await", "    if (new URL(request.url).pathname === \"/nummern\") return new Response((await laden.nummern()).join(\"\\n\"));\n    const n = await");
    assert!(app.contains("nummern() {") && app.contains("/nummern"));
    app
}

/// Every confirmed order with its time in milliseconds.
fn orders() -> Vec<(String, u64)> {
    on(LAPTOP, "cat /tmp/bestaetigt").unwrap().lines().filter_map(|l| l.split_once(' ')).map(|(number, at)| (number.to_owned(), at.parse().unwrap())).collect()
}

#[test]
#[ignore = "braucht die Test-Maschinen"]
fn ausfall() {
    wipe(&[SERVER, SECOND, LAPTOP]);
    let bucket = new_bucket("story3");
    let first = address(&up(&bucket_access(&bucket, "testbed-test-geheim")).unwrap());
    on(SECOND, &format!("/root/akua up {}", invite(&format!("--server {first}")))).unwrap();
    write_app("/root/app", &shop("eins"));
    on(LAPTOP, DEPLOY).unwrap();
    on(LAPTOP, "systemd-run --quiet --unit=offen -E HOME=/root /root/akua open --no-browser").unwrap();
    until("akua open zeigt die Seite", Duration::from_secs(5), LAPTOP, &format!("{PAGE}/"));

    // Jemand bestellt ununterbrochen und merkt sich jede Bestellung, die bestätigt wurde.
    on(LAPTOP, &format!("rm -f /tmp/bestaetigt; systemd-run --quiet --unit=besucher bash -c 'i=0; while true; do i=$((i+1)); {PAGE}/ -o /dev/null -d nr=$i && echo $i $(date +%s%3N) >> /tmp/bestaetigt; done'")).unwrap();
    thread::sleep(Duration::from_secs(3));

    // Erst fällt der eine aus, dann der andere. So trifft es beide Rollen.
    for (round, (gone, stays)) in [(SERVER, SECOND), (SECOND, SERVER)].into_iter().enumerate() {
        let version = format!("ohne-{round}");
        pull_the_plug(gone);
        let so_far = orders().len();
        until(&format!("{gone} aus, es wird wieder bestellt"), Duration::from_secs(20), LAPTOP, &format!("[ $(wc -l < /tmp/bestaetigt) -gt {} ]", so_far + 5));

        // Auch ein Deploy geht, während einer fehlt.
        write_app("/root/app", &shop(&version));
        on(LAPTOP, DEPLOY).unwrap();

        // Strom wieder an: Er kommt von selbst zurück, mit der neuen Fassung.
        assert!(Command::new("orb").args(["start", gone]).status().unwrap().success());
        until(&format!("{gone} wieder an, neue Fassung auch dort"), Duration::from_secs(30), gone, &format!("{HERE} | grep -q '<h1>{version}<'"));
        on(stays, HERE).unwrap();
        thread::sleep(Duration::from_secs(5));
    }

    // Der erste fällt mitten in einem Deploy aus, der Nutzer wiederholt ihn über den anderen. Eine gute Version bleibt,
    // auch wenn der erste zurückkommt. Eine kaputte gilt in keinem Moment.
    for (app, good) in [(shop("wiederholt"), true), (BROKEN.to_owned(), false)] {
        write_app("/root/app", &app);
        let before = active(&bucket);
        let moment = if good { SWITCHING } else { REHEARSING };
        let mid_deploy = thread::spawn(move || on(SERVER, &format!("{moment}; ip link set eth0 down; systemctl kill -s KILL akua akua-cello")));
        thread::sleep(Duration::from_millis(500));
        on(LAPTOP, &format!("{DEPLOY} --server {first}")).unwrap_err();
        mid_deploy.join().unwrap().expect("der Deploy wurde nicht mittendrin getroffen");
        pull_the_plug(SERVER);
        assert_eq!(on(LAPTOP, DEPLOY).is_ok(), good);
        assert_eq!(active(&bucket) != before, good);
        assert!(Command::new("orb").args(["start", SERVER]).status().unwrap().success());
        until("Unterbrochener Deploy aufgeräumt", Duration::from_secs(40), SERVER, &format!("{HERE} | grep -q '<h1>wiederholt<'"));
        on(SECOND, &format!("{HERE} | grep -q '<h1>wiederholt<'")).unwrap();
        thread::sleep(Duration::from_secs(5));
    }

    on(LAPTOP, "systemctl stop besucher; echo ende $(date +%s%3N) >> /tmp/bestaetigt").unwrap();
    let mut confirmed = orders();
    // Die vier längsten Pausen sind die vier Ausfälle.
    let mut pauses: Vec<_> = confirmed.windows(2).map(|o| o[1].1 - o[0].1).collect();
    pauses.sort_unstable_by(|a, b| b.cmp(a));
    println!("Längste Pausen zwischen zwei Bestellungen: {:?} ms", &pauses[..5]);
    assert!(pauses[0] < 10_000);
    confirmed.pop();
    let confirmed: HashSet<_> = confirmed.into_iter().map(|(number, _)| number).collect();
    let there: HashSet<_> = on(LAPTOP, &format!("{PAGE}/nummern")).unwrap().lines().map(str::to_owned).collect();
    let missing: Vec<_> = confirmed.difference(&there).collect();
    println!("{} Bestellungen bestätigt, {} fehlen", confirmed.len(), missing.len());
    assert!(confirmed.len() > 100 && missing.is_empty(), "{missing:?}");
}
