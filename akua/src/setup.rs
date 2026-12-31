//! `akua up`: turns a plain Linux server into a part of the cloud.
use std::{env, fs, io::Read, net::SocketAddr, os::unix::fs::PermissionsExt, path::{Path, PathBuf}, process::Command, str::FromStr, time::Duration};

use anyhow::{Context, Result, bail, ensure};
use clap::Args;
use flate2::read::GzDecoder;
use iroh::{EndpointId, SecretKey};
use tokio::time::Instant;

use crate::{
    alone::{self, ALONE},
    cello::Cello,
    cloud::{self, Shared},
    laptop,
    status::{ONLY_THERE, reason},
    wire::{self, Request, Response, ServerAddress},
};

pub const PORT: u16 = 7443;
const STATE: &str = "/var/lib/akua";
const CELLO: &str = "/opt/akua/cello";
const AKUA: &str = "/opt/akua/akua";
const ENV_FILE: &str = "/etc/akua/cello.env";

/// The apps, only reachable on the machine itself.
pub fn app_address() -> String {
    env::var("AKUA_APP").unwrap_or_else(|_| "127.0.0.1:8080".into())
}

/// What this machine remembers about its cloud:
/// - `key`: who it is. `owner`: who may command it. `address`: where it is.
/// - `cloud.json`: what all servers know. `invitations`: who may join.
/// - `online`: the apps. cello starts as soon as this file exists: from then on there is a door in the bucket.
pub fn state(name: &str) -> PathBuf {
    // On a laptop next to the key of the laptop. Without a home there is no laptop.
    let folder = if ALONE { laptop::home().map(|home| home.join("cloud")).unwrap_or_default() } else { STATE.into() };
    folder.join(name)
}

pub fn cello_file() -> PathBuf {
    if ALONE { state("programm/cello") } else { CELLO.into() }
}

/// What cello needs to know, the same on every server.
pub const SETTINGS: [&str; 8] =
    ["CELLO_BUCKET", "S3_ENDPOINT", "AWS_REGION", "AWS_ACCESS_KEY_ID", "AWS_SECRET_ACCESS_KEY", "CELLO_OPERATOR_TOKEN", "CELLO_WATCH", "CELLO_EGRESS"];

/// Rules of the house for cello, no question for anybody. They come with every start and not from the file, so a cloud of old gets them too.
/// What a newer state replaced goes after 30 days. The JavaScript of an object nobody asks for leaves the memory after 2 minutes,
/// unless it still works on something. Cloudflare: 70 to 140 seconds, and up to 15 minutes for each piece of open work.
/// Not CELLO_IDLE_EVICT_S: it frees a little more, but an object uploads its whole database each time it falls asleep.
/// After both servers were off, one that is back waits this long for a sign of life of the other, whose disk may have the last confirmed orders. Then it starts alone.
pub const RULES: [(&str, &str); 3] = [("CELLO_LTX_RETENTION_SECS", "2592000"), ("CELLO_IDLE_ISOLATE_S", "120"), ("CELLO_LOG_WITNESS_GRACE_S", "300")];

/// What the first `akua up` needs to know about the bucket.
pub const BUCKET_HINT: &str = "AKUA_BUCKET=s3://… S3_ENDPOINT=https://… AWS_ACCESS_KEY_ID=… AWS_SECRET_ACCESS_KEY=…";

/// Our cello travels inside this program: one file to bring, and the two always fit together.
#[cfg(with_cello)]
const CELLO_PACKED: &[u8] = include_bytes!(env!("AKUA_CELLO"));
#[cfg(not(with_cello))]
const CELLO_PACKED: &[u8] = &[];

#[derive(Args)]
pub struct UpArgs {
    /// Die Einladung in eine Cloud, die es schon gibt. `akua invite` auf dem Laptop zeigt sie an
    #[arg(conflicts_with = "owner")]
    pub invitation: Option<String>,
    /// Für den ersten Server: der Schlüssel deines Laptops, `akua` zeigt ihn dort an
    #[arg(long)]
    pub owner: Option<String>,
}

pub async fn up(args: UpArgs) -> Result<()> {
    if ALONE {
        return alone::up(args).await;
    }
    ensure!(run("id", &["-u"])?.trim() == "0", "akua up braucht root. Versuche: sudo akua up …");
    let key = wire::load_or_create_key(&state("key"))?;
    let cloud = Shared::load()?;
    let joining = args.invitation.is_some();
    let (owner, settings) = match (args.invitation, args.owner, fs::read_to_string(state("owner"))) {
        (Some(invitation), _, known) => {
            let (secret, inviter) = cloud::parse_invitation(&invitation)?;
            match known {
                Ok(owner) if cloud.servers.contains_key(&inviter.0.id) => (owner, None),
                Ok(_) => bail!("Dieser Server gehört schon zu einer anderen Cloud"),
                Err(_) => {
                    let (owner, settings) = join(&key, &secret, &inviter).await?;
                    (owner.to_string(), Some(settings))
                }
            }
        }
        (None, Some(owner), _) => (EndpointId::from_str(&owner).context("Der Schlüssel des Laptops stimmt nicht")?.to_string(), new_bucket()?),
        (None, None, Ok(owner)) => (owner, new_bucket()?),
        (None, None, Err(_)) => bail!("Es fehlt eine Einladung. Auf dem Laptop zeigt sie: akua invite"),
    };

    if run("id", &["akua"]).is_err() {
        run("useradd", &["--system", "--home-dir", STATE, "--shell", "/usr/sbin/nologin", "akua"])?;
    }
    fs::create_dir_all(STATE)?;
    unpack_cello()?;
    install(Path::new(AKUA), &fs::read(env::current_exe()?)?)?;
    for path in ["/opt/akua", AKUA] {
        fs::set_permissions(path, fs::Permissions::from_mode(0o755))?;
    }

    if let Some(settings) = settings {
        // `diagnose` also tries to write, but fails if a neighbour is away. A new server does not know them yet.
        let check: &[&str] = if cloud.servers.is_empty() && !joining { &["diagnose", "--listen", "127.0.0.1:0", "--internal-listen", "127.0.0.1:0"] } else { &["versions"] };
        check_bucket(&settings, check)?;
        wire::write_private(Path::new(ENV_FILE), settings.as_bytes())?;
    }
    if fs::read_to_string(state("owner")).ok().as_ref() != Some(&owner) {
        wire::write_private(&state("owner"), owner.as_bytes())?;
    }
    run("chown", &["-R", "akua:akua", STATE])?;
    fs::set_permissions(STATE, fs::Permissions::from_mode(0o700))?;

    install(Path::new("/etc/systemd/system/akua.service"), unit("akua", &format!("{AKUA} serve"), 1, "").as_bytes())?;
    // cello wants at least one lease lifetime (5 s) between two starts.
    let cello = format!("{CELLO} --listen {} --internal-listen {}", app_address(), cloud::own_address(&key.public()));
    install(Path::new("/etc/systemd/system/akua-cello.service"), unit("cello für akua", &cello, 6, "akua.service").as_bytes())?;
    // Started without a door in the bucket, cello would look for one only every two seconds.
    fs::write(
        "/etc/systemd/system/akua-cello.path",
        format!("[Unit]\nDescription=Startet cello, sobald es etwas zu tun gibt\n\n[Path]\nPathExists={}\n\n[Install]\nWantedBy=multi-user.target\n", state("online").display()),
    )?;
    run("systemctl", &["daemon-reload"])?;
    run("systemctl", &["enable", "--quiet", "akua", "akua-cello.path"])?;
    // Only what changed restarts: repeating the command must not cost a single visitor.
    restart_if_changed("akua-cello", "try-restart", &[CELLO, ENV_FILE, "/etc/systemd/system/akua-cello.service"])?;
    restart_if_changed("akua", "restart", &[AKUA, ENV_FILE, &format!("{STATE}/owner"), "/etc/systemd/system/akua.service"])?;
    run("systemctl", &["start", "akua", "akua-cello.path"])?;

    let deadline = Instant::now() + Duration::from_secs(10);
    let address = loop {
        if let Ok(address) = fs::read_to_string(state("address")) {
            break address;
        }
        ensure!(Instant::now() < deadline, "akua startet nicht. Mehr dazu: journalctl -u akua");
        tokio::time::sleep(Duration::from_millis(20)).await;
    };
    let cloud = Shared::load()?;
    let token = fs::read_to_string(ENV_FILE)?;
    wait_until_serving(&Cello::with(&key.public(), line(&token, "CELLO_OPERATOR_TOKEN").unwrap_or_default().to_owned())?, &cloud, cloud::own_address(&key.public())).await?;
    if cloud.servers.len() > 1 {
        println!("✓ Dieser Server gehört zu deiner Cloud. Sie hat jetzt {} Server.", cloud.servers.len());
        return Ok(());
    }
    println!("✓ Deine Cloud ist bereit.\n\nJetzt auf dem Laptop, im Ordner deiner App:\n\n  akua deploy --server {address}\n");
    Ok(())
}

/// Shows the invitation and gets everything a server needs. Refused, it leaves nothing behind but a key.
async fn join(key: &SecretKey, secret: &str, inviter: &ServerAddress) -> Result<(EndpointId, String)> {
    let endpoint = wire::endpoint(key.clone()).bind().await?;
    let connection = wire::connect(&endpoint, inviter).await?;
    let answer = wire::ask(&connection, &Request::Join { secret: secret.to_owned() }).await;
    connection.close(0u32.into(), b"done");
    endpoint.close().await;
    let Response::Joined { owner, settings, shared } = answer? else { bail!("Der Server antwortet unverständlich") };
    ensure!(settings.lines().all(|l| l.split_once('=').is_some_and(|(name, _)| SETTINGS.contains(&name))), "Der Server schickt unbekannte Einstellungen");
    shared.save()?;
    Ok((owner, settings))
}

/// A cello that says nothing for a minute does not start. One that talks may need longer: up to two minutes until a neighbour has
/// room, and as long as it takes while only the disk of another server may have the last confirmed orders.
async fn wait_until_serving(cello: &Cello, cloud: &Shared, address: SocketAddr) -> Result<()> {
    const PATIENCE: Duration = Duration::from_secs(60);
    let (mut deadline, mut told, mut told_bucket, mut asked) = (Instant::now() + PATIENCE, false, false, Instant::now());
    let room = Instant::now() + Duration::from_secs(150);
    while !Cello::serves_at(&app_address()).await {
        ensure!(Instant::now() < deadline, "cello startet nicht. Mehr dazu: journalctl -u akua -u akua-cello");
        tokio::time::sleep(Duration::from_millis(50)).await;
        if asked.elapsed() < Duration::from_secs(1) {
            continue;
        }
        asked = Instant::now();
        let Ok(said) = cello.recovery(address).await else { continue };
        deadline = deadline.max(room);
        if let Some(error) = said.bucket_error {
            deadline = deadline.max(Instant::now() + PATIENCE);
            if !told_bucket {
                println!("Dieser Server startet noch nicht: Der gemeinsame Speicher nimmt nichts an. Von dort kommt: {}. Nimmt er wieder etwas an, geht es von selbst weiter.", reason(&error));
                told_bucket = true;
            }
        } else if let Some(waiting) = said.waiting {
            deadline = deadline.max(Instant::now() + PATIENCE);
            let others = waiting.servers.iter().filter_map(|other| cloud.at(&other.addr)).collect::<Vec<_>>().join(" und ");
            if !told && !others.is_empty() {
                let run = waiting.servers.iter().all(|other| other.gives_up_in_ms.is_none());
                let what = if run { format!("{others} läuft, aber dieser Server erreicht ihn nicht. Prüfe, ob UDP-Port 7443 auf beiden offen ist.") } else { format!("Ist {others} wieder an, geht es sofort weiter.") };
                println!("Dieser Server wartet auf {others}. {ONLY_THERE} {what}");
                told = true;
            }
        }
    }
    Ok(())
}

/// Remembers which files a service started with, so an interrupted `akua up` is finished by the next one.
fn restart_if_changed(service: &str, how: &str, files: &[&str]) -> Result<()> {
    let now = about(files)?;
    let remembered = format!("/etc/akua/{service}.started");
    if fs::read_to_string(&remembered).ok().as_ref() == Some(&now) {
        return Ok(());
    }
    if service == "akua" {
        // Its new start writes the address again.
        let _ = fs::remove_file(state("address"));
    }
    run("systemctl", &[how, service])?;
    wire::write_private(Path::new(&remembered), now.as_bytes())
}

/// Changes whenever one of the files does.
pub fn about(files: &[impl AsRef<Path>]) -> Result<String> {
    let mut all = String::new();
    for file in files.iter().map(AsRef::as_ref) {
        let about = fs::metadata(file)?;
        all += &format!("{} {} {:?}\n", file.display(), about.len(), about.modified()?);
    }
    Ok(all)
}

pub fn unpack_cello() -> Result<PathBuf> {
    ensure!(!CELLO_PACKED.is_empty(), "Dieses akua wurde ohne cello gebaut. Damit geht nur die Fernbedienung");
    let (file, mut cello) = (cello_file(), vec![]);
    GzDecoder::new(CELLO_PACKED).read_to_end(&mut cello)?;
    fs::create_dir_all(file.parent().context("Pfad ohne Ordner")?)?;
    install(&file, &cello)?;
    fs::set_permissions(&file, fs::Permissions::from_mode(0o755))?;
    Ok(file)
}

/// Rename instead of overwrite: a running program must not change underneath itself.
fn install(path: &Path, content: &[u8]) -> Result<()> {
    if fs::read(path).is_ok_and(|old| old == content) {
        return Ok(());
    }
    let new = path.with_extension("new");
    fs::write(&new, content)?;
    Ok(fs::rename(new, path)?)
}

/// The settings for cello if this call brings any. Without, the ones from before stay.
fn new_bucket() -> Result<Option<String>> {
    let old = fs::read_to_string(ENV_FILE).ok();
    if old.is_some() && env::var("AKUA_BUCKET").is_err() {
        return Ok(None);
    }
    let old = old.unwrap_or_default();
    let new = settings(line(&old, "CELLO_OPERATOR_TOKEN"))?;
    ensure!(
        cloud::apps_before().is_empty() || line(&old, "CELLO_BUCKET") == line(&new, "CELLO_BUCKET"),
        "Hier laufen schon Apps mit einem anderen Speicher. Ihn zu wechseln, geht noch nicht"
    );
    // Known settings were checked when they came.
    Ok((new != old).then_some(new))
}

fn check_bucket(settings: &str, command: &[&str]) -> Result<()> {
    let settings = settings.lines().filter_map(|l| l.split_once('='));
    let check = Command::new(CELLO).args(command).env_clear().envs(settings).output()?;
    let said = String::from_utf8_lossy(&check.stderr);
    // Storage answers with pages of XML. The beginning says what is wrong.
    let said: Vec<String> = said.lines().take(6).map(|l| l.chars().take(200).collect()).collect();
    ensure!(check.status.success(), "Der Speicher antwortet nicht, wie er soll. Stimmen Adresse und Schlüssel?\n\n{}", said.join("\n"));
    Ok(())
}

pub fn line<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    text.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix('='))
}

/// Without a bucket everything stays on the disk of the laptop.
pub fn settings(token: Option<&str>) -> Result<String> {
    let need = |name: &str| env::var(name).ok().filter(|v| !v.is_empty() && !v.contains('\n')).with_context(|| format!("{name} fehlt. So geht es:\n\n  sudo {BUCKET_HINT} akua up --owner …"));
    let mut lines = vec![];
    if ALONE && env::var("AKUA_BUCKET").is_err() {
        lines.push(format!("CELLO_BUCKET=file://{}", state("speicher.sqlite3").display()));
    } else {
        lines.push(format!("CELLO_BUCKET={}", need("AKUA_BUCKET")?));
        for name in ["AWS_ACCESS_KEY_ID", "AWS_SECRET_ACCESS_KEY"] {
            lines.push(format!("{name}={}", need(name)?));
        }
        for name in ["S3_ENDPOINT", "AWS_REGION"] {
            if let Ok(value) = need(name) {
                lines.push(format!("{name}={value}"));
            }
        }
    }
    let token = token.map_or_else(|| SecretKey::generate().to_bytes().iter().map(|b| format!("{b:02x}")).collect(), str::to_owned);
    lines.push(format!("CELLO_OPERATOR_TOKEN={token}"));
    lines.push(format!("CELLO_WATCH={}", state("cello").display()));
    if ALONE {
        // Its usual two lines a second would fill the disk.
        lines.push("RUST_LOG=warn".into());
    }
    // Apps reach the internet, but no private address: not cello itself, not the network behind it.
    lines.push("CELLO_EGRESS=public".into());
    Ok(lines.join("\n") + "\n")
}

/// `after` also means: stopped before. cello says goodbye to its neighbours through akua.
fn unit(description: &str, command: &str, restart_after: u8, after: &str) -> String {
    let rules = RULES.map(|(name, value)| format!("{name}={value}")).join(" ");
    format!(
        "[Unit]
Description={description}
Wants=network-online.target
After=network-online.target {after}
StartLimitIntervalSec=0

[Service]
User=akua
Environment={rules}
EnvironmentFile={ENV_FILE}
ExecStart={command}
LimitNOFILE=1048576
Restart=always
RestartSec={restart_after}
TimeoutStopSec=60
NoNewPrivileges=yes
ProtectSystem=strict
ProtectHome=yes
PrivateTmp=yes
ReadWritePaths={STATE}

[Install]
WantedBy=multi-user.target
"
    )
}

fn run(program: &str, args: &[&str]) -> Result<String> {
    let output = Command::new(program).args(args).output().with_context(|| format!("{program} fehlt"))?;
    ensure!(output.status.success(), "{program} {}: {}", args.join(" "), String::from_utf8_lossy(&output.stderr).trim());
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_server_gets_the_rules_with_the_unit() {
        let unit = unit("cello", "cello", 6, "");
        assert!(unit.contains("\nEnvironment=CELLO_LTX_RETENTION_SECS=2592000 CELLO_IDLE_ISOLATE_S=120 CELLO_LOG_WITNESS_GRACE_S=300\n"), "{unit}");
    }
}
