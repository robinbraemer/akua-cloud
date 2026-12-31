//! How `akua` talks to the cello next to it.
use std::{collections::BTreeMap, env, net::SocketAddr, path::Path, process::Stdio, time::Duration};

use anyhow::{Context, Result, bail, ensure};
use iroh::EndpointId;
use serde::Deserialize;
use tokio::{process::Command, time::Instant};

use crate::{
    cloud::own_address,
    door::DOOR,
    setup::{app_address, cello_file},
};

/// Which version of which script.
pub type Versions = BTreeMap<String, String>;

/// What cello says about confirmed orders that only the disk of one server may hold.
#[derive(Deserialize)]
pub struct Recovery {
    /// It does not start before these servers are back, or before it gives up.
    pub waiting: Option<Waiting>,
    /// It does not start, because the bucket takes nothing from it or does not answer. This is what the bucket says.
    pub bucket_error: Option<String>,
    /// Objects of an app that it does not open, because something confirmed of theirs is not safe, and why.
    #[serde(default)]
    pub closed: BTreeMap<String, String>,
    /// Objects that nobody can open, on any server: two sound copies of one of their writes differ.
    #[serde(default)]
    pub disputed: BTreeMap<String, Disputed>,
    /// Servers that are gone and whose objects it cannot bring back, and why.
    #[serde(default)]
    pub failing: BTreeMap<String, String>,
    /// The last time it gave something up, for each server. The bucket remembers this forever, so every server says the same.
    /// Nothing while the bucket fails.
    pub losses: Option<Vec<Loss>>,
    /// Which servers the bucket shows as running, also those this one does not reach.
    pub alive: Vec<String>,
}

#[derive(Deserialize)]
pub struct Waiting {
    pub servers: Vec<Awaited>,
}

#[derive(Deserialize)]
pub struct Awaited {
    pub addr: String,
    /// Nothing while the bucket shows that it runs, or while it answers.
    pub gives_up_in_ms: Option<u64>,
    /// What it answers instead of what is on its disk.
    pub error: Option<String>,
}

#[derive(Deserialize)]
pub struct Disputed {
    pub since_ms: u64,
    pub writes: u64,
}

#[derive(Deserialize)]
pub struct Loss {
    pub server: Option<String>,
    pub at_ms: u64,
}

/// How cello says that somebody else was faster.
const LOST_RACE: &str = "lost a race";
/// How cello says that it stumbled only after the new versions counted.
const COMMITTED: &str = "the generation committed";
/// How cello says that it could not even try: starting, stopping, busy, or somebody deployed at the same moment.
const NOT_TRIED: [&str; 7] =
    ["no node leases", "no node in the fleet", "no live node at", "reach the staged script", "draining", "invoke overloaded", "pointer moved"];

pub struct Cello {
    http: reqwest::Client,
    address: String,
    token: String,
}

impl Cello {
    pub fn on(server: &EndpointId) -> Result<Self> {
        Self::with(server, env::var("CELLO_OPERATOR_TOKEN").context("CELLO_OPERATOR_TOKEN fehlt")?)
    }

    pub fn with(server: &EndpointId, token: String) -> Result<Self> {
        Ok(Self {
            http: reqwest::Client::builder().no_proxy().timeout(Duration::from_secs(20)).build()?,
            address: own_address(server).to_string(),
            token,
        })
    }

    /// Starts everything as it would run with these versions, and lets the door answer once. No visitor and no other server
    /// gets to see it. An app that does not start fails here, before it counts anywhere.
    pub async fn rehearse(&self, versions: &Versions) -> Result<()> {
        let scripts: Vec<_> = versions.iter().map(|(script, version)| format!("{script}={version}")).collect();
        let mut command = vec!["invoke"];
        command.extend(scripts.iter().map(String::as_str));
        command.extend(["--target", DOOR, "--path", "/", "--at", &self.address]);
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            match cello(&command, Path::new("/")).await {
                Ok(_) => return Ok(()),
                Err(error) if !NOT_TRIED.iter().any(|reason| error.to_string().contains(reason)) => return Err(error.context("Die neue Version startet nicht")),
                Err(error) if Instant::now() > deadline => return Err(error.context("Dieser Server konnte die neue Version 30 Sekunden lang nicht proben")),
                Err(_) => tokio::time::sleep(Duration::from_millis(100)).await,
            }
        }
    }

    /// Healthy also means: cello could write to the bucket within the last seconds.
    pub async fn serving(&self) -> bool {
        Self::serves_at(&app_address()).await
    }

    pub async fn serves_at(address: &str) -> bool {
        let ask = async { reqwest::Client::builder().no_proxy().build()?.get(format!("http://{address}/.well-known/cello/health")).timeout(Duration::from_secs(1)).send().await };
        ask.await.is_ok_and(|r| r.status().is_success())
    }

    /// Any server may be asked, also a neighbour. It answers this even while it does not run any app yet.
    pub async fn recovery(&self, address: SocketAddr) -> Result<Recovery> {
        let reply = self.http.get(format!("http://{address}/recovery")).bearer_auth(&self.token).send().await?;
        Ok(reply.error_for_status()?.json().await?)
    }

    /// From now on this object opens with the state before its disputed writes. cello keeps their copies.
    pub async fn reopen(&self, object: &str) -> Result<()> {
        let url = reqwest::Url::parse_with_params(&format!("http://{}/recovery/reopen", self.address), [("cell", object)])?;
        let reply = self.http.post(url).bearer_auth(&self.token).send().await?;
        ensure!(reply.status().is_success(), "{}", reply.text().await?);
        Ok(())
    }

    /// Everything goes to the disk, then cello ends.
    pub async fn stop(&self) -> Result<()> {
        self.http.post(format!("http://{}/shutdown?handoff=preserve", self.address)).bearer_auth(&self.token).send().await?.error_for_status()?;
        let deadline = Instant::now() + Duration::from_secs(15);
        while self.serving().await && Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        Ok(())
    }

    /// Takes the versions the bucket names now, and says which ones run here after that.
    pub async fn reload(&self) -> Result<Versions> {
        #[derive(Deserialize)]
        struct Answer {
            error: Option<String>,
            #[serde(default)]
            scripts: Versions,
        }
        // Only if there is something new: otherwise every app would start its objects again.
        let reply = self.http.post(format!("http://{}/reload?if=changed", self.address)).bearer_auth(&self.token).send().await?;
        let answer: Answer = reply.json().await?;
        answer.error.map_or(Ok(answer.scripts), |error| bail!("{error}"))
    }
}

/// What the bucket tells all servers to run.
pub async fn active() -> Result<Versions> {
    // After the versions it also lists the servers.
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Line {
        Version { script: String, version: String, current: bool },
        Server {},
    }
    let list = cello(&["versions", "--json"], Path::new("/")).await?;
    let lines = list.lines().map(serde_json::from_str).collect::<Result<Vec<_>, _>>().context("cello antwortet unverständlich")?;
    Ok(lines.into_iter().filter_map(|line| if let Line::Version { script, version, current: true } = line { Some((script, version)) } else { None }).collect())
}

/// Uploads what lies in `folder`. Nobody sees it before `activate`.
pub async fn upload(folder: &Path) -> Result<String> {
    let report = cello(&["deploy", ".", "--no-activate", "--json"], folder).await?;
    let report: serde_json::Value = serde_json::from_str(&report).context("cello antwortet unverständlich")?;
    Ok(report["version"].as_str().context("cello nennt keine Version")?.to_owned())
}

/// From now on these versions count, on all servers: all of them at once, or none. `false` if `seen` is no longer what the
/// bucket names: somebody else was faster, and nobody knows yet whether theirs and ours start together.
pub async fn activate(versions: &Versions, seen: &Versions) -> Result<bool> {
    let named = |versions: &Versions| versions.iter().map(|(script, version)| format!("{script}={version}")).collect::<Vec<_>>();
    let (scripts, expected) = (named(versions), named(seen));
    let mut command = vec!["activate"];
    command.extend(scripts.iter().map(String::as_str));
    command.extend(["--primary", DOOR]);
    command.extend(expected.iter().flat_map(|one| ["--expect", one]));
    let Err(error) = cello(&command, Path::new("/")).await else { return Ok(true) };
    if error.to_string().contains(COMMITTED) {
        return Ok(true);
    }
    // The answer of the bucket may have got lost after they counted.
    let now = active().await?;
    if versions.iter().all(|(script, version)| now.get(script) == Some(version)) {
        return Ok(true);
    }
    if error.to_string().contains(LOST_RACE) { Ok(false) } else { Err(error.context("cello schaltet nicht um")) }
}

pub async fn cello(args: &[&str], folder: &Path) -> Result<String> {
    let output = Command::new(cello_file()).args(args).current_dir(folder).stdin(Stdio::null()).kill_on_drop(true).output().await?;
    ensure!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr).trim());
    Ok(String::from_utf8(output.stdout)?)
}
