//! What a person or an agent types on the laptop.
use std::{env, fs, io::{ErrorKind, IsTerminal, Write, stdin, stdout}, path::PathBuf, str::FromStr, time::Duration};

use anyhow::{Context, Result, anyhow, bail, ensure};
use clap::Args;
use iroh::{Endpoint, SecretKey, endpoint::Connection};
use tokio::{
    net::TcpListener,
    task::JoinSet,
    time::{Instant, timeout},
};

use crate::{
    bundle,
    cloud::tunnel,
    setup::BUCKET_HINT,
    alone::{self, ALONE},
    status::{Facts, Report, State, Todo, spoken},
    wire::{self, Request, Response, ServerAddress},
};

#[derive(Args)]
pub struct DeployArgs {
    /// Die Adresse aus `akua up`. Nur beim ersten Mal nötig
    #[arg(long)]
    server: Option<ServerAddress>,
    /// Eine zweite Ausgabe derselben App, zum Beispiel staging. Eigener Name, eigene Daten
    #[arg(long)]
    env: Option<String>,
    /// Ordner der App
    #[arg(default_value = ".")]
    project: PathBuf,
}

#[derive(Args)]
pub struct InviteArgs {
    /// Die Adresse aus `akua up`. Nur beim ersten Mal nötig
    #[arg(long)]
    server: Option<ServerAddress>,
}

#[derive(Args)]
pub struct ReopenArgs {
    /// Welches Objekt. Den ganzen Befehl zeigt: akua
    object: String,
    /// Nicht nachfragen
    #[arg(long)]
    yes: bool,
}

#[derive(Args)]
pub struct OpenArgs {
    /// Welche App. Ohne Angabe die einzige, sonst die Liste
    app: Option<String>,
    /// Port auf dem Laptop
    #[arg(long, default_value_t = 4400)]
    port: u16,
    /// Nur die Adresse zeigen, keinen Browser öffnen
    #[arg(long)]
    no_browser: bool,
}

/// Not `~/.config/akua`: that belongs to another program of the same name, with its own settings and secrets.
pub fn home() -> Result<PathBuf> {
    if let Ok(path) = env::var("AKUA_HOME") {
        return Ok(path.into());
    }
    Ok(PathBuf::from(env::var("HOME").context("HOME fehlt")?).join(".config/akua-cloud"))
}

pub fn key() -> Result<SecretKey> {
    wire::load_or_create_key(&home()?.join("key"))
}

/// Where the servers of this cloud are.
pub fn servers_file() -> Result<PathBuf> {
    Ok(home()?.join("servers"))
}

pub async fn status(json: bool) -> Result<()> {
    let report = if alone::is_off() {
        Report::without_servers(State::NoServerAnswers, "Deine Cloud auf diesem Rechner ist aus.", "Schalte sie ein. Es ist noch alles da.", Some("akua up".into()))
    } else if servers_file()?.exists() {
        match ask_status().await {
            Ok(facts) => Report::new(facts),
            Err(error) => Report::without_servers(State::NoServerAnswers, "Kein Server antwortet.", &format!("Prüfe, ob sie an sind und dieser Laptop Netz hat. ({error:#})"), None),
        }
    } else {
        let command = format!("sudo {BUCKET_HINT} akua up --owner {}", key()?.public());
        let mut report = Report::without_servers(State::NoCloud, "Noch keine Cloud.", "Mach aus einem Linux-Server deine Cloud. Dort:", Some(command));
        if ALONE {
            report.todo.insert(0, Todo { text: "Fang auf diesem Rechner an, ohne Konto:".into(), command: Some("akua up".into()) });
        }
        report
    };
    let text = if json { serde_json::to_string_pretty(&report)? + "\n" } else { report.to_string() };
    // The reader may have seen enough: `akua | head -1`. Anything else means that nobody got the answer.
    match stdout().write_all(text.as_bytes()).and_then(|()| stdout().flush()) {
        Err(error) if error.kind() != ErrorKind::BrokenPipe => Err(error).context("Die Ausgabe kam nicht an"),
        _ => Ok(()),
    }
}

async fn ask_status() -> Result<Facts> {
    let (_endpoint, connection) = connect(None).await?;
    let Response::Status { facts } = wire::ask(&connection, &Request::Status).await? else { bail!("Der Server antwortet unverständlich") };
    connection.close(0u32.into(), b"done");
    Ok(facts)
}

pub async fn deploy(args: DeployArgs) -> Result<()> {
    let started = Instant::now();
    let bundle = bundle::pack(&args.project, args.env.as_deref())?;
    let (endpoint, connection) = connect(args.server).await?;

    let (mut send, mut receive) = connection.open_bi().await?;
    wire::send(&mut send, &Request::Deploy { app: bundle.app.clone() }).await?;
    send.write_all(&bundle.bytes).await?;
    send.finish()?;
    let Response::Deployed { version } = wire::answer(&mut receive).await? else { bail!("Der Server antwortet unverständlich") };
    connection.close(0u32.into(), b"done");
    println!("✓ {app} läuft, nach {:.1} s (Version {version})\n\n  akua open {app}", started.elapsed().as_secs_f32(), app = bundle.app);
    // Saying goodbye is polite, but nobody has to wait for it.
    let _ = timeout(Duration::from_millis(50), endpoint.close()).await;
    Ok(())
}

pub async fn invite(args: InviteArgs) -> Result<()> {
    let (endpoint, connection) = connect(args.server).await?;
    let Response::Invited { invitation } = wire::ask(&connection, &Request::Invite).await? else { bail!("Der Server antwortet unverständlich") };
    connection.close(0u32.into(), b"done");
    println!("Auf dem neuen Server:\n\n  sudo akua up {invitation}\n\nDie Einladung gilt eine Stunde und nur für einen Server.");
    let _ = timeout(Duration::from_millis(50), endpoint.close()).await;
    Ok(())
}

pub async fn reopen(ReopenArgs { object, yes }: ReopenArgs) -> Result<()> {
    let (_endpoint, connection) = connect(None).await?;
    let Response::Status { facts } = wire::ask(&connection, &Request::Status).await? else { bail!("Der Server antwortet unverständlich") };
    let disputed = facts.disputed.get(&object).with_context(|| format!("Von {object} weiß gerade kein Server, dass es zu ist. Was zu ist, zeigt: akua"))?;
    println!("{}: {}", spoken(&object).1, disputed.given_up());
    if !yes {
        ensure!(stdin().is_terminal(), "Das braucht ein Ja. Ohne Nachfrage geht es so: akua reopen {object} --yes");
        print!("Wirklich? (ja/nein) ");
        stdout().flush()?;
        let mut answer = String::new();
        stdin().read_line(&mut answer)?;
        ensure!(answer.trim() == "ja", "Es bleibt zu");
    }
    let Response::Reopened = wire::ask(&connection, &Request::Reopen { object }).await? else { bail!("Der Server antwortet unverständlich") };
    connection.close(0u32.into(), b"done");
    println!("✓ Es öffnet beim nächsten Aufruf");
    Ok(())
}

pub async fn open(args: OpenArgs) -> Result<()> {
    let (mut endpoint, mut connection) = connect(None).await?;
    let Response::Status { facts } = wire::ask(&connection, &Request::Status).await? else { bail!("Der Server antwortet unverständlich") };
    let app = match (&args.app, &facts.apps[..]) {
        (Some(app), apps) => {
            ensure!(apps.contains(app), "{app} gibt es hier nicht. {}", if apps.is_empty() { "Noch ist keine App online".into() } else { format!("Es gibt: {}", apps.join(", ")) });
            format!("{app}.")
        }
        (None, [only]) => format!("{only}."),
        (None, _) => String::new(),
    };
    let listener = TcpListener::bind(("127.0.0.1", args.port)).await.with_context(|| format!("Port {} ist belegt. Versuche: akua open --port 4401", args.port))?;
    let url = format!("http://{app}localhost:{}", args.port);
    println!("{url}\n\nOffen, solange dieses Fenster läuft.");
    if !args.no_browser {
        let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
        let _ = tokio::process::Command::new(opener).arg(&url).spawn();
    }
    loop {
        let (browser, _) = listener.accept().await?;
        if connection.close_reason().is_some() {
            endpoint.close().await;
            match connect(None).await {
                Ok(fresh) => (endpoint, connection) = fresh,
                Err(error) => {
                    eprintln!("{error:#}");
                    continue;
                }
            }
        }
        tokio::spawn(tunnel(connection.clone(), Request::Tunnel, browser));
    }
}

/// Whichever server answers first. Then asks it which others there are, for the day it is gone.
async fn connect(first: Option<ServerAddress>) -> Result<(Endpoint, Connection)> {
    let servers = first.map_or_else(saved_servers, |server| Ok(vec![server]))?;
    // A new endpoint each time: the old one remembers ways to the servers that no longer work.
    let endpoint = wire::endpoint(key()?).bind().await?;
    let mut attempts = JoinSet::new();
    for server in servers {
        let endpoint = endpoint.clone();
        attempts.spawn(async move { wire::connect(&endpoint, &server).await });
    }
    let mut answer = Err(anyhow!("Kein Server bekannt"));
    while let Some(attempt) = attempts.join_next().await {
        answer = attempt?;
        if answer.is_ok() {
            break;
        }
    }
    let connection = answer?;
    let Response::Servers { servers } = wire::ask(&connection, &Request::Servers).await? else { bail!("Der Server antwortet unverständlich") };
    wire::write_private(&servers_file()?, servers.join("\n").as_bytes())?;
    Ok((endpoint, connection))
}

fn saved_servers() -> Result<Vec<ServerAddress>> {
    let text = fs::read_to_string(servers_file()?)
        .map_err(|_| anyhow!("Noch keine Cloud verbunden. Die Adresse zeigt dein Server: sudo akua up. Dann hier: akua deploy --server ADRESSE"))?;
    text.lines().map(ServerAddress::from_str).collect()
}
