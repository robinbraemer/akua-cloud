//! Runs on every server: takes apps from the owner's laptop and hands them to cello.
use std::{collections::BTreeSet, env, fs, net::SocketAddr, path::Path, str::FromStr, sync::Arc, time::Duration};

use anyhow::{Context, Result, anyhow, bail, ensure};
use iroh::{
    EndpointId,
    endpoint::{Connection, RecvStream, SendStream},
};
use tokio::{net::TcpStream, time::timeout};

use crate::{
    bundle,
    cello::{activate, active, upload},
    alone::{self, ALONE},
    cloud::{Cloud, own_address},
    door::{self, DOOR},
    setup::{PORT, SETTINGS, app_address, state},
    wire::{self, ALPN, MAX_BUNDLE, Request, Response},
};

struct Server {
    id: EndpointId,
    owner: EndpointId,
    cloud: Arc<Cloud>,
}

pub async fn serve() -> Result<()> {
    let _only_one = if ALONE { Some(alone::only_one().await?) } else { None };
    let owner = EndpointId::from_str(fs::read_to_string(state("owner"))?.trim())?;
    let endpoint = wire::endpoint(wire::load_or_create_key(&state("key"))?)
        .alpns(vec![ALPN.to_vec()])
        .clear_ip_transports()
        .bind_addr(SocketAddr::from(if ALONE { ([127, 0, 0, 1], 0) } else { ([0, 0, 0, 0], PORT) }))?
        .bind()
        .await?;
    let server = Arc::new(Server {
        id: endpoint.id(),
        owner,
        cloud: Cloud::start(endpoint.clone())?,
    });

    let hanging = server.clone();
    tokio::spawn(async move {
        while let Err(error) = hanging.hang_door().await {
            crate::say(format_args!("Haustür: {error:#}"));
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    });

    if ALONE {
        tokio::spawn(alone::keep_cello(server.id));
        let server = server.clone();
        tokio::spawn(async move {
            if let Err(error) = alone::ended(&server.cloud.cello).await {
                crate::say(format_args!("{error:#}"));
            }
            std::process::exit(0);
        });
    }

    while let Some(incoming) = endpoint.accept().await {
        let server = server.clone();
        tokio::spawn(async move {
            let Ok(connection) = incoming.await else { return };
            let caller = connection.remote_id();
            if caller == server.owner || server.cloud.is_member(&caller) {
                server.handle(connection).await;
            } else if let Err(error) = timeout(Duration::from_secs(5), server.stranger(&connection)).await.context("zu langsam").and_then(|r| r) {
                crate::say(format_args!("abgelehnt: {caller}, {error:#}"));
                connection.close(1u32.into(), b"unknown key");
            }
        });
    }
    Ok(())
}

impl Server {
    async fn handle(self: Arc<Self>, connection: Connection) {
        let caller = connection.remote_id();
        while let Ok((send, receive)) = connection.accept_bi().await {
            let server = self.clone();
            tokio::spawn(async move {
                if let Err(error) = server.answer(caller, send, receive).await {
                    crate::say(format_args!("Verbindung: {error:#}"));
                }
            });
        }
    }

    async fn answer(&self, caller: EndpointId, mut send: SendStream, mut receive: RecvStream) -> Result<()> {
        let request = wire::receive(&mut receive).await?;
        let response = match request {
            // The answer to the first try got lost.
            Request::Join { secret } if self.cloud.is_member(&caller) => self.join(&secret, caller),
            Request::Status if caller == self.owner => Ok(Response::Status { facts: self.cloud.facts().await }),
            Request::Servers if caller == self.owner => Ok(Response::Servers { servers: self.cloud.addresses() }),
            Request::Sync { shared, running, started } if self.cloud.is_member(&caller) => {
                self.cloud.met(caller, started);
                self.cloud.learn(shared)?;
                self.cloud.catch_up(&running).await;
                Ok(Response::Synced { shared: self.cloud.shared(), running: self.cloud.running(), serving: self.cloud.cello.serving().await })
            }
            Request::Neighbour if self.cloud.is_member(&caller) => return forward(own_address(&self.id), send, receive).await,
            Request::Tunnel if caller == self.owner => return forward(app_address().parse()?, send, receive).await,
            Request::Invite if caller == self.owner => self.cloud.invite().map(|invitation| Response::Invited { invitation }),
            Request::Deploy { app } if caller == self.owner => {
                let package = receive.read_to_end(MAX_BUNDLE as usize).await?;
                self.deploy(&app, &package).await.map(|version| Response::Deployed { version })
            }
            _ => Err(anyhow!("Das darf dieser Schlüssel nicht")),
        };
        reply(&mut send, response).await
    }

    /// Somebody without a known key. Only an invitation opens the door.
    async fn stranger(&self, connection: &Connection) -> Result<()> {
        let (mut send, mut receive) = connection.accept_bi().await?;
        let answer = match wire::receive(&mut receive).await? {
            Request::Join { secret } => self.join(&secret, connection.remote_id()),
            _ => Err(anyhow!("Diese Cloud kennt dich nicht")),
        };
        let refused = answer.as_ref().err().map(|e| format!("{e:#}"));
        reply(&mut send, answer).await?;
        // Hang up only when the answer has arrived. Many leave without confirming it, and that must not hide the reason.
        let _ = timeout(Duration::from_secs(2), send.stopped()).await;
        refused.map_or(Ok(()), |reason| bail!("{reason}"))
    }

    fn join(&self, secret: &str, server: EndpointId) -> Result<Response> {
        let shared = self.cloud.redeem(secret, server)?;
        crate::say(format_args!("neuer Server: {server}"));
        let settings = SETTINGS.iter().filter_map(|name| Some(format!("{name}={}\n", env::var(name).ok()?))).collect();
        Ok(Response::Joined { owner: self.owner, settings, shared })
    }

    /// Rehearse first, then let it count. So whatever is in the bucket was seen to start, and there is never anything to undo,
    /// no matter who dies when. Any server can do this, also several at once.
    async fn deploy(&self, app: &str, package: &[u8]) -> Result<String> {
        let folder = tempfile::tempdir()?;
        bundle::unpack(package, folder.path())?;
        check(app, folder.path())?;
        let version = upload(folder.path()).await?;
        for _ in 0..20 {
            let seen = active().await?;
            ensure!(seen.contains_key(DOOR), "Dieser Server startet noch. Versuch es gleich noch einmal");
            let mut apps: BTreeSet<_> = seen.keys().filter(|script| *script != DOOR).cloned().collect();
            let known = !apps.insert(app.to_owned());
            let next = [(app.to_owned(), version.clone()), (DOOR.to_owned(), upload_door(&apps).await?)].into();
            if let Err(error) = self.cloud.cello.rehearse(&next).await {
                let others = apps.len() > 1;
                return Err(if known { error.context("Die alte Version läuft weiter") } else if others { error.context("Deine anderen Apps laufen weiter") } else { error });
            }
            if activate(&next, &seen).await? {
                self.cloud.announce().await.context("Die neue Version gilt, aber dieser Server konnte sie noch nicht übernehmen")?;
                return Ok(version);
            }
        }
        bail!("Es kommen gerade zu viele neue Apps zugleich. Versuch es noch einmal")
    }

    /// Sees to it that there is a door, and that it is the one this `akua` brought along. After that cello can start.
    /// Also when it hangs there already: cello then finishes what a server left half done that died while activating.
    async fn hang_door(&self) -> Result<()> {
        loop {
            let seen = active().await?;
            let door = upload_door(&seen.keys().filter(|script| *script != DOOR).cloned().collect()).await?;
            if activate(&[(DOOR.to_owned(), door)].into(), &seen).await? {
                break;
            }
        }
        if !state("online").exists() {
            wire::write_private(&state("online"), b"[]")?;
        }
        Ok(())
    }
}

/// The door is ours: no app takes its name, and none goes through it to reach the others.
fn check(app: &str, folder: &Path) -> Result<()> {
    // cello would read this one instead of what we check here.
    ensure!(!folder.join("wrangler.jsonc").exists(), "Im Paket liegen zwei wrangler-Dateien");
    let config: serde_json::Value = serde_json::from_slice(&fs::read(folder.join("wrangler.json"))?)?;
    ensure!(app != DOOR, "{DOOR} heißt schon die Haustür. Nimm einen anderen Namen");
    ensure!(config["name"] == app, "Im Paket liegt eine andere App als {app}");
    let list = |value: &serde_json::Value| value.as_array().cloned().unwrap_or_default();
    let reached = list(&config["services"]).into_iter().chain(list(&config["durable_objects"]["bindings"]));
    ensure!(!reached.into_iter().any(|b| b["service"] == DOOR || b["script_name"] == DOOR), "{DOOR} ist die Haustür. Trag die App selbst ein, die du erreichen willst");
    Ok(())
}

async fn upload_door(apps: &BTreeSet<String>) -> Result<String> {
    let folder = tempfile::tempdir()?;
    door::write(folder.path(), apps)?;
    upload(folder.path()).await
}

async fn forward(target: SocketAddr, send: SendStream, receive: RecvStream) -> Result<()> {
    let mut local = TcpStream::connect(target).await?;
    tokio::io::copy_bidirectional(&mut tokio::io::join(receive, send), &mut local).await?;
    Ok(())
}

async fn reply(send: &mut SendStream, answer: Result<Response>) -> Result<()> {
    wire::send(send, &answer.unwrap_or_else(|error| Response::Failed { reason: format!("{error:#}") })).await?;
    Ok(send.finish()?)
}
