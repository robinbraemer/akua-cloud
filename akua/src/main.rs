//! `akua`: one program for the laptop and the server.
mod alone;
mod bundle;
mod cello;
mod cloud;
mod door;
mod laptop;
mod server;
mod setup;
mod status;
mod wire;

use std::io::{Write, stderr};

use clap::{Parser, Subcommand};

/// For the log. `eprintln!` would end the task when the disk is full, and with it whatever that task looks after.
pub fn say(text: std::fmt::Arguments) {
    let _ = writeln!(stderr(), "{text}");
}

#[derive(Parser)]
#[command(name = "akua", version, about = "Deine eigene Cloud auf eigenen Servern")]
struct Cli {
    /// Dieselben Angaben für Programme und Agenten, nur ohne Befehl
    #[arg(long)]
    json: bool,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Auf dem Laptop: startet deine Cloud. Auf einem Linux-Server: macht ihn zum Teil davon
    Up(setup::UpArgs),
    /// Auf dem Laptop: hält deine Cloud an. Es bleibt alles da
    Down,
    /// Auf dem Laptop: bringt die App in diesem Ordner online
    Deploy(laptop::DeployArgs),
    /// Auf dem Laptop: öffnet deine Apps im Browser, ohne Domain
    Open(laptop::OpenArgs),
    /// Auf dem Laptop: lädt einen weiteren Server in deine Cloud ein
    Invite(laptop::InviteArgs),
    /// Auf dem Laptop: öffnet ein Objekt wieder, das zu ist, weil es zwei Fassungen davon gibt
    Reopen(laptop::ReopenArgs),
    /// Läuft auf dem Server unter systemd
    #[command(hide = true)]
    Serve,
}

#[tokio::main]
async fn main() {
    // Only fails if a provider is already set, and nothing else sets one.
    let _ = (*iroh_relay::tls::default_provider()).clone().install_default();
    let cli = Cli::parse();
    let result = match cli.command {
        None => laptop::status(cli.json).await,
        Some(Command::Up(args)) => setup::up(args).await,
        Some(Command::Down) => alone::down().await,
        Some(Command::Deploy(args)) => laptop::deploy(args).await,
        Some(Command::Open(args)) => laptop::open(args).await,
        Some(Command::Invite(args)) => laptop::invite(args).await,
        Some(Command::Reopen(args)) => laptop::reopen(args).await,
        Some(Command::Serve) => server::serve().await,
    };
    if let Err(error) = result {
        eprintln!("\n✗ {error:#}");
        std::process::exit(1);
    }
}
