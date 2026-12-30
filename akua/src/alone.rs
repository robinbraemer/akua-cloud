//! `akua up` on the laptop: the whole cloud on this machine, without root and without an account.
//!
//! No systemd looks after it here. So `akua` runs in the background, keeps cello going, and both end with `akua down`.
use std::{env, fs, io::{Read, Seek, Write}, net::TcpListener, os::unix::{fs::{DirBuilderExt, PermissionsExt}, process::CommandExt}, process::Stdio, time::Duration};

use anyhow::{Context, Result, bail, ensure};
use iroh::EndpointId;
use tokio::{process::Command, time::{Instant, sleep}};

use crate::{
    cello::Cello,
    cloud::own_address,
    laptop,
    setup::{self, app_address, state},
    wire,
};

/// Where no systemd does the work.
pub const ALONE: bool = cfg!(target_os = "macos");

pub async fn up(args: setup::UpArgs) -> Result<()> {
    ensure!(args.invitation.is_none() && args.owner.is_none(), "Hier reicht: akua up. Eine Einladung gehört auf einen Linux-Server");
    // All the data lie in there, and others may use this computer too.
    fs::DirBuilder::new().recursive(true).mode(0o700).create(state(""))?;
    fs::set_permissions(state(""), fs::Permissions::from_mode(0o700))?;
    // Several at once wait for each other.
    let turn = fs::File::create(state("up"))?;
    turn.lock()?;
    ensure!(steers_own()?, "Dieser Laptop steuert schon eine andere Cloud, `akua` zeigt sie. Soll er stattdessen seine eigene steuern:\n\n  rm '{}' && akua up", laptop::servers_file()?.display());

    let cello = setup::unpack_cello()?;
    let settings = match fs::read_to_string(state("cello.env")) {
        Ok(known) => {
            let wanted = env::var("AKUA_BUCKET").ok();
            ensure!(wanted.is_none_or(|wanted| setup::line(&known, "CELLO_BUCKET") == Some(&wanted)), "Diese Cloud hat ihre Daten schon an einem anderen Ort. Ihn zu wechseln, geht noch nicht");
            known
        }
        Err(_) => {
            let new = setup::settings(None)?;
            wire::write_private(&state("cello.env"), new.as_bytes())?;
            new
        }
    };
    wire::write_private(&state("owner"), laptop::key()?.public().to_string().as_bytes())?;

    // Another version of either program starts anew, the same one just keeps running.
    let program = env::current_exe()?;
    let programs = setup::about(&[&program, &cello])?;
    if running().is_some() && fs::read_to_string(state("started")).ok().as_ref() != Some(&programs) {
        stop().await?;
    }
    let mut started = None;
    if running().is_none() {
        started = Some(start(&program, &settings)?);
        wire::write_private(&state("started"), programs.as_bytes())?;
    }
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let ended = started.as_mut().map_or(Ok(None), |akua| akua.try_wait())?;
        ensure!(ended.is_none(), "Deine Cloud startet nicht. Den Grund zeigt: tail {}", state("log").display());
        ensure!(Instant::now() < deadline, "Deine Cloud ist nach 30 Sekunden noch nicht bereit. Mehr dazu: tail {}", state("log").display());
        if let Ok(address) = fs::read_to_string(state("app")) && Cello::serves_at(&address).await {
            break;
        }
        sleep(Duration::from_millis(20)).await;
    }
    fs::copy(state("address"), laptop::servers_file()?)?;
    println!("✓ Deine Cloud läuft, auf diesem Rechner. Klappst du ihn zu, steht sie.\n\nJetzt im Ordner deiner App:\n\n  akua deploy\n\nAnhalten: akua down");
    Ok(())
}

pub async fn down() -> Result<()> {
    ensure!(ALONE, "akua down hält die Cloud auf deinem Laptop an. Auf einem Server: systemctl stop akua akua-cello");
    if running().is_none() {
        println!("Hier läuft keine Cloud.");
        return Ok(());
    }
    stop().await?;
    println!("✓ Deine Cloud ist aus. Alles ist noch da: akua up");
    Ok(())
}

/// In the background, and not a child of this terminal: closing the window does not end it.
fn start(program: &std::path::Path, settings: &str) -> Result<std::process::Child> {
    let log = fs::File::create(state("log"))?;
    for old in ["address", "app"] {
        let _ = fs::remove_file(state(old));
    }
    // Any free ones: on a laptop the usual ones are often taken. Held until both are known, so that they differ.
    let (app, inner) = (TcpListener::bind("127.0.0.1:0")?, TcpListener::bind("127.0.0.1:0")?);
    let (app, inner) = (app.local_addr()?.to_string(), inner.local_addr()?.to_string());
    let mut command = std::process::Command::new(program);
    command.arg("serve").envs(settings.lines().filter_map(|line| line.split_once('='))).env("AKUA_APP", &app).env("AKUA_INNER", inner);
    // Not from the folder somebody happened to be in: it could not be deleted or its disk ejected.
    command.env("AKUA_HOME", fs::canonicalize(laptop::home()?)?).current_dir("/");
    let child = command.stdin(Stdio::null()).stdout(log.try_clone()?).stderr(log).process_group(0).spawn().context("akua startet nicht")?;
    fs::write(state("app"), app)?;
    Ok(child)
}

/// `akua serve` holds this for as long as it lives, however it ends. So there is never a second one on the same data, and
/// everybody can see whether there is one.
pub async fn only_one() -> Result<fs::File> {
    let mut file = fs::File::options().create(true).truncate(false).write(true).open(state("pid"))?;
    let deadline = Instant::now() + Duration::from_secs(1);
    // Somebody may just be looking.
    while file.try_lock().is_err() {
        ensure!(Instant::now() < deadline, "Diese Cloud läuft schon");
        sleep(Duration::from_millis(5)).await;
    }
    file.set_len(0)?;
    write!(file, "{}", std::process::id())?;
    Ok(file)
}

/// The number of the `akua` that runs this cloud.
fn running() -> Option<u32> {
    let mut file = fs::File::open(state("pid")).ok()?;
    if file.try_lock_shared().is_ok() {
        return None;
    }
    read_number(&mut file)
}

/// Between taking the lock and writing the number there is a moment, in which the number is missing or still that of an
/// earlier `akua`, which may be anybody's by now. So it only counts when it stays the same.
fn read_number(file: &mut fs::File) -> Option<u32> {
    let mut before = None;
    for _ in 0..25 {
        let mut number = String::new();
        file.rewind().ok()?;
        file.read_to_string(&mut number).ok()?;
        let number = number.parse().ok();
        if number.is_some() && number == before {
            return number;
        }
        before = number;
        std::thread::sleep(Duration::from_millis(20));
    }
    None
}

/// Whether what this laptop steers, if anything, is its own cloud.
fn steers_own() -> Result<bool> {
    let own = wire::load_or_create_key(&state("key"))?.public().to_string();
    Ok(fs::read_to_string(laptop::servers_file()?).unwrap_or_default().lines().all(|server| server.starts_with(&own)))
}

async fn stop() -> Result<()> {
    let Some(number) = running() else { return Ok(()) };
    ensure!(std::process::Command::new("kill").arg(number.to_string()).status()?.success(), "akua lässt sich nicht anhalten (Nummer {number})");
    let deadline = Instant::now() + Duration::from_secs(30);
    while running().is_some() {
        ensure!(Instant::now() < deadline, "Deine Cloud hört nicht auf (Nummer {number})");
        sleep(Duration::from_millis(20)).await;
    }
    Ok(())
}

/// Whether this laptop has a cloud of its own that is off right now.
pub fn is_off() -> bool {
    ALONE && state("cello.env").exists() && steers_own().unwrap_or(true) && running().is_none()
}

/// Starts cello as soon as there is a door, and again whenever it dies. It ends when `akua` ends, however that happens.
pub async fn keep_cello(own: EndpointId) {
    loop {
        if state("online").exists() {
            let address = own_address(&own).to_string();
            let ended = Command::new(setup::cello_file()).args(["--listen", &app_address(), "--internal-listen", &address]).env("CELLO_EXIT_WITH_PARENT", "1").envs(setup::RULES).stdin(Stdio::null()).kill_on_drop(true).status().await;
            crate::say(format_args!("cello ist zu Ende: {}", ended.map_or_else(|error| error.to_string(), |status| status.to_string())));
            sleep(Duration::from_secs(1)).await;
        }
        sleep(Duration::from_millis(10)).await;
    }
}

/// `akua down`, or the laptop shuts down: cello puts everything on the disk first.
pub async fn ended(cello: &Cello) -> Result<()> {
    use tokio::signal::unix::{SignalKind, signal};
    let mut ask = signal(SignalKind::terminate())?;
    ask.recv().await;
    if let Err(error) = cello.stop().await {
        bail!("cello antwortet nicht: {error:#}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_number_of_an_earlier_akua_does_not_count() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("pid");
        fs::write(&path, "11").unwrap();
        let mut file = fs::File::open(&path).unwrap();
        let writer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(5));
            fs::write(&path, "22").unwrap();
        });
        assert_eq!(read_number(&mut file), Some(22));
        writer.join().unwrap();
    }
}
