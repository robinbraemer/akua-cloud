//! Story 8, first half: "Die Cloud auf dem Laptop", played like a user, on this Mac and in a folder of its own.
//! Needs `sh scripts/build.sh` before.
//!
//!     cargo test --test story_8 -- --ignored --nocapture
#![cfg(target_os = "macos")]
use std::{
    fs,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const AKUA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/target/release/akua");
const SHOP: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/laden");
const PAGE: &str = "http://laden.localhost:4478/";

struct Laptop {
    home: tempfile::TempDir,
}

impl Laptop {
    fn akua(&self, arguments: &[&str]) -> Result<String, String> {
        self.run(AKUA, arguments)
    }

    fn run(&self, program: &str, arguments: &[&str]) -> Result<String, String> {
        let output = Command::new(program).args(arguments).env("AKUA_HOME", self.home.path()).current_dir(SHOP).stdin(Stdio::null()).output().unwrap();
        let text = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
        if output.status.success() { Ok(text) } else { Err(text) }
    }

    fn number(&self) -> String {
        fs::read_to_string(self.home.path().join("cloud/pid")).unwrap()
    }

    /// The cello of this cloud, never more than one. Its folder is in its name, so it is never another one.
    fn cello(&self) -> Option<String> {
        let name = format!("{}/cloud/programm/cello --listen", self.home.path().display());
        let found = Command::new("pgrep").args(["-f", &name]).output().unwrap();
        let found = String::from_utf8_lossy(&found.stdout).into_owned();
        assert!(found.lines().count() < 2, "mehrere cello auf denselben Daten");
        found.lines().next().map(str::to_owned)
    }
}

/// Also when the test fails halfway, nothing stays behind.
impl Drop for Laptop {
    fn drop(&mut self) {
        let _ = self.akua(&["down"]);
    }
}

fn curl(arguments: &[&str]) -> Result<String, String> {
    let output = Command::new("curl").args(["-fsS", "-m", "5"]).args(arguments).output().unwrap();
    if output.status.success() { Ok(String::from_utf8_lossy(&output.stdout).into_owned()) } else { Err(String::from_utf8_lossy(&output.stderr).into_owned()) }
}

fn until(what: &str, limit: Duration, done: impl Fn() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < limit, "{what}: nach {limit:?} noch nicht");
        thread::sleep(Duration::from_millis(20));
    }
    println!("{what}: nach {:.1?}", start.elapsed());
}

fn kill(number: &str) {
    assert!(Command::new("kill").args(["-KILL", number.trim()]).status().unwrap().success());
}

#[test]
#[ignore = "startet eine Cloud auf diesem Mac"]
fn cloud_on_the_laptop() {
    let laptop = Laptop { home: tempfile::tempdir().unwrap() };
    assert!(laptop.akua(&[]).unwrap().contains("ohne Konto"));

    // Vom Befehl bis zur ersten Seite, ohne eine einzige Frage.
    let start = Instant::now();
    laptop.akua(&["up"]).unwrap();
    laptop.akua(&["deploy"]).unwrap();
    let mut open = Command::new(AKUA).args(["open", "--no-browser", "--port", "4478"]).env("AKUA_HOME", laptop.home.path()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    until("Erste Seite", Duration::from_secs(5), || curl(&[PAGE]).is_ok());
    let total = start.elapsed();
    println!("Vom Befehl bis zur ersten Seite: {total:.1?}");

    for number in 1..=20 {
        curl(&[PAGE, "-o", "/dev/null", "-d", &format!("nr={number}")]).unwrap();
    }
    let all_there = || curl(&[PAGE]).is_ok_and(|page| page.contains("20 Bestellungen<"));
    assert!(all_there());
    assert!(laptop.akua(&[]).unwrap().contains("laden"));

    // Noch einmal `akua up` ändert nichts, es läuft dasselbe Programm weiter.
    let (akua, cello) = (laptop.number(), laptop.cello().unwrap());
    laptop.akua(&["up"]).unwrap();
    assert_eq!((laptop.number(), laptop.cello().unwrap()), (akua.clone(), cello.clone()));

    // Überholtes geht nach 30 Tagen, und das JavaScript von Objekten, die niemand braucht, nach 2 Minuten aus dem Arbeitsspeicher.
    let rules = Command::new("ps").args(["-Eww", "-o", "command=", "-p", cello.trim()]).output().unwrap();
    let rules = String::from_utf8_lossy(&rules.stdout).into_owned();
    assert!(rules.contains("CELLO_LTX_RETENTION_SECS=2592000") && rules.contains("CELLO_IDLE_ISOLATE_S=120"));

    // Von außen klopft niemand an: Alles lauscht nur auf diesem Rechner.
    for number in [&akua, &cello] {
        let open = Command::new("lsof").args(["-nP", "-a", "-i", "-p", number.trim()]).output().unwrap();
        let open = String::from_utf8_lossy(&open.stdout).into_owned();
        let outside: Vec<_> = open.lines().skip(1).filter(|line| !line.contains("127.0.0.1")).collect();
        assert!(outside.is_empty(), "{outside:?}");
    }

    // cello stirbt hart: Es kommt von selbst wieder.
    kill(&cello);
    until("cello gestorben, alles wieder da", Duration::from_secs(10), all_there);

    // akua stirbt hart: cello bleibt nicht allein zurück. Ein Befehl, und alles ist wieder da.
    kill(&akua);
    until("akua gestorben, cello auch weg", Duration::from_secs(2), || laptop.cello().is_none());
    let off = laptop.akua(&[]).unwrap();
    assert!(off.contains("ist aus") && off.contains("akua up"), "{off}");
    laptop.akua(&["up"]).unwrap();
    until("Wieder an, alles da", Duration::from_secs(5), all_there);

    // Ordentlich aus und wieder an.
    let start = Instant::now();
    laptop.akua(&["down"]).unwrap();
    println!("akua down: {:.1?}", start.elapsed());
    assert!(laptop.cello().is_none() && curl(&[PAGE]).is_err());
    laptop.akua(&["up"]).unwrap();
    until("Nach dem Ausschalten wieder da", Duration::from_secs(5), all_there);

    // Mehrere zugleich, zum Beispiel ein Agent und ein Mensch: Alle bekommen dieselbe Cloud, und danach ist sie wirklich aus.
    for _ in 0..3 {
        laptop.akua(&["down"]).unwrap();
        thread::scope(|scope| {
            for up in [0; 5].map(|_| scope.spawn(|| laptop.akua(&["up"]))) {
                up.join().unwrap().unwrap();
            }
        });
        thread::sleep(Duration::from_millis(300));
        assert!(laptop.cello().is_some());
    }
    laptop.akua(&["down"]).unwrap();
    assert!(laptop.cello().is_none());
    println!("Fünf Mal akua up zugleich, drei Runden: immer genau eine Cloud");

    // Das Programm heißt anders, wie nach dem Herunterladen. Es löst das alte ab.
    let renamed = laptop.home.path().join("akua-mac-arm64");
    fs::copy(AKUA, &renamed).unwrap();
    laptop.akua(&["up"]).unwrap();
    laptop.run(renamed.to_str().unwrap(), &["up"]).unwrap();
    assert!(laptop.cello().is_some());
    until("Mit anderem Programm, alles da", Duration::from_secs(10), all_there);
    laptop.run(renamed.to_str().unwrap(), &["down"]).unwrap();
    assert!(laptop.cello().is_none());

    // Die Daten ziehen nicht heimlich um. Und wer eine andere Cloud steuert, erfährt, wie er zurückkommt.
    let said = Command::new(AKUA).arg("up").env("AKUA_HOME", laptop.home.path()).env("AKUA_BUCKET", "s3://woanders").output().unwrap();
    assert!(!said.status.success() && String::from_utf8_lossy(&said.stderr).contains("an einem anderen Ort"));
    let servers = laptop.home.path().join("servers");
    fs::write(&servers, "0000000000000000000000000000000000000000000000000000000000000000@192.0.2.1:7443").unwrap();
    assert!(laptop.akua(&["up"]).unwrap_err().contains("rm '"));
    fs::remove_file(&servers).unwrap();
    laptop.akua(&["up"]).unwrap();
    until("Zurück bei der eigenen Cloud", Duration::from_secs(10), all_there);

    open.kill().unwrap();
    open.wait().unwrap();
    laptop.akua(&["down"]).unwrap();
    assert!(laptop.cello().is_none());
    assert!(total < Duration::from_secs(5), "erst nach {total:.1?}");
}
