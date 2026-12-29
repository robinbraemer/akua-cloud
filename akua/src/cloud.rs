//! What every server of a cloud knows, and how servers stay connected.
//!
//! cello talks to its neighbours in plain text. So each server gets an address that exists only
//! inside the machines (`127.…`), and `akua` carries what arrives there to the right neighbour.
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    net::{Ipv4Addr, SocketAddr},
    path::Path,
    str::FromStr,
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, bail, ensure};
use iroh::{Endpoint, EndpointAddr, EndpointId, SecretKey, Watcher, endpoint::Connection};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::{
    net::{TcpListener, TcpStream},
    time::{sleep, timeout},
};

use crate::{
    cello::{Cello, Versions},
    door::DOOR,
    alone::ALONE,
    setup::state,
    status::{Facts, Server, ServerState},
    wire::{self, ALPN, Request, Response, ServerAddress},
};

/// Neighbours talk every second.
const GONE_AFTER: Duration = Duration::from_secs(3);
const REST: Duration = Duration::from_secs(5);
const LONGEST_REST: Duration = Duration::from_secs(300);
const INVITATION_SECONDS: u64 = 60 * 60;

/// The same on every server. Whoever hears something new passes it on.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Shared {
    pub servers: BTreeMap<EndpointId, Place>,
}

/// Where a server is. Only the server itself changes this, and counts `edition` up.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub edition: u64,
    pub name: String,
    pub addresses: Vec<SocketAddr>,
}

impl Shared {
    pub fn load() -> Result<Self> {
        match fs::read(state("cloud.json")) {
            Ok(text) => serde_json::from_slice(&text).with_context(|| format!("{} ist beschädigt", state("cloud.json").display())),
            Err(_) => Ok(Self::default()),
        }
    }

    pub fn save(&self) -> Result<()> {
        wire::write_private(&state("cloud.json"), &serde_json::to_vec_pretty(self)?)
    }

    fn learn(&mut self, news: Self) {
        for (id, place) in news.servers {
            if self.servers.get(&id).is_none_or(|known| known.edition < place.edition) {
                self.servers.insert(id, place);
            }
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Invitation {
    until: u64,
    used_by: Option<EndpointId>,
}

/// Where cello of this server listens for its neighbours.
pub fn inner_address(server: &EndpointId) -> SocketAddr {
    let key = server.as_bytes();
    (Ipv4Addr::new(127, 128 | (key[0] >> 2), key[1], key[2]), 8081).into()
}

/// Where cello of this very machine listens. Alone it has no neighbours, and a Mac has only one inner address.
pub fn own_address(own: &EndpointId) -> SocketAddr {
    std::env::var("AKUA_INNER").ok().and_then(|address| address.parse().ok()).unwrap_or_else(|| inner_address(own))
}

pub struct Cloud {
    pub cello: Cello,
    endpoint: Endpoint,
    shared: Mutex<Shared>,
    /// The connections this server opened. The neighbours open their own.
    links: Mutex<HashMap<EndpointId, Connection>>,
    since: Instant,
    started: u64,
    neighbours_started: Mutex<HashMap<EndpointId, u64>>,
    /// What cello here ran when it was last asked.
    running: Mutex<Versions>,
    /// Holds what cello refused, and how long to leave it alone with that. Locked while it takes something.
    catching_up: tokio::sync::Mutex<Option<(String, Instant, Duration)>>,
    /// When a neighbour answered last, and whether cello ran there.
    seen: Mutex<HashMap<EndpointId, (Instant, bool)>>,
}

impl Cloud {
    pub fn start(endpoint: Endpoint) -> Result<Arc<Self>> {
        let shared = Shared::load()?;
        let started = u64::from_le_bytes(*SecretKey::generate().to_bytes().first_chunk().context("Zufall fehlt")?);
        let cloud = Arc::new(Self { cello: Cello::on(&endpoint.id())?, endpoint, shared: Mutex::default(), links: Mutex::default(), since: Instant::now(), started, neighbours_started: Mutex::default(), running: Mutex::default(), catching_up: tokio::sync::Mutex::default(), seen: Mutex::default() });
        cloud.learn(shared)?;
        let mut address = cloud.endpoint.watch_addr();
        cloud.moved(&address.get())?;
        tokio::spawn({
            let cloud = cloud.clone();
            async move {
                while let Ok(address) = address.updated().await {
                    if let Err(error) = cloud.moved(&address) {
                        crate::say(format_args!("Neue Adresse: {error:#}"));
                    }
                }
            }
        });
        Ok(cloud)
    }

    /// The key is who a server is. The address only says where it is right now, and may change.
    fn moved(self: &Arc<Self>, address: &EndpointAddr) -> Result<()> {
        let mut place = self.shared().servers.remove(&address.id).unwrap_or_default();
        let here: Vec<_> = address.ip_addrs().copied().filter(|a| !a.ip().is_loopback()).collect();
        // Nobody outside may even knock there.
        let here = if ALONE { self.endpoint.bound_sockets() } else { here };
        // Without a network there is nothing to say, and nobody to say it to.
        if here.is_empty() {
            return Ok(());
        }
        fs::write(state("address"), ServerAddress::new(address.id, here.clone()).to_string())?;
        let name = std::process::Command::new("uname").arg("-n").output().map(|said| String::from_utf8_lossy(&said.stdout).trim().to_owned()).unwrap_or_default();
        let name = name.trim_end_matches(".local").to_owned();
        if place.addresses == here && place.name == name {
            return Ok(());
        }
        place = Place { edition: place.edition + 1, name, addresses: here };
        self.learn(Shared { servers: [(address.id, place)].into() })
    }

    pub fn shared(&self) -> Shared {
        self.shared.lock().unwrap().clone()
    }

    /// Where the laptop finds them.
    pub fn addresses(&self) -> Vec<String> {
        self.shared().servers.into_iter().filter(|(_, p)| !p.addresses.is_empty()).map(|(id, p)| ServerAddress::new(id, p.addresses).to_string()).collect()
    }

    pub async fn facts(&self) -> Facts {
        let shared = self.shared();
        let serving_here = self.cello.serving().await;
        // While cello does not answer, those it had before.
        let _ = timeout(Duration::from_secs(2), self.reload()).await;
        let seen = self.seen.lock().unwrap();
        let servers = shared.servers.into_iter().map(|(id, place)| {
            let last = if id == self.endpoint.id() { Some((Duration::ZERO, serving_here)) } else { seen.get(&id).map(|(at, serving)| (at.elapsed(), *serving)) };
            let state = match last {
                Some((ago, serving)) if ago < GONE_AFTER => if serving { ServerState::Running } else { ServerState::Starting },
                // Right after our own start we have not heard from anybody. And who has no address yet is still joining.
                None if self.since.elapsed() < GONE_AFTER || place.addresses.is_empty() => ServerState::Starting,
                _ => ServerState::Gone,
            };
            Server {
                name: if place.name.is_empty() { id.fmt_short().to_string() } else { place.name },
                id: id.to_string(),
                state,
                gone_seconds: last.filter(|_| state == ServerState::Gone).map(|(ago, _)| ago.as_secs()),
            }
        });
        let mut servers: Vec<_> = servers.collect();
        servers.sort_by(|a, b| a.name.cmp(&b.name));
        Facts { apps: apps_before(), servers }
    }

    pub fn is_member(&self, id: &EndpointId) -> bool {
        self.shared.lock().unwrap().servers.contains_key(id)
    }

    /// Lets cello take what the bucket names now.
    async fn reload(&self) -> Result<()> {
        let running = self.cello.reload().await?;
        let apps: Vec<_> = running.keys().filter(|script| *script != DOOR).collect();
        // The list is only for `akua` to show while cello is away.
        if apps_before().iter().ne(apps.iter().copied())
            && let Err(error) = wire::write_private(&state("online"), &serde_json::to_vec(&apps)?)
        {
            crate::say(format_args!("Liste der Apps: {error:#}"));
        }
        *self.running.lock().unwrap() = running;
        Ok(())
    }

    /// Short, however many apps there are.
    pub fn running(&self) -> String {
        let hash = Sha256::digest(format!("{:?}", self.running.lock().unwrap()));
        hash[..8].iter().map(|b| format!("{b:02x}")).collect()
    }

    /// A neighbour runs something else. The bucket says who is right, and the other one looks there as well.
    ///
    /// Taking it can last longer than a neighbour waits for an answer, so it goes on by itself.
    pub async fn catch_up(self: &Arc<Self>, neighbour: &str) {
        if neighbour == self.running() {
            return;
        }
        let (cloud, wanted) = (self.clone(), neighbour.to_owned());
        let work = tokio::spawn(async move {
            let Ok(mut resting) = cloud.catching_up.try_lock() else { return };
            // Something newer may work.
            let before = resting.take().filter(|(what, ..)| *what == wanted);
            if before.as_ref().is_some_and(|(_, since, pause)| since.elapsed() < *pause) {
                *resting = before;
                return;
            }
            // Whatever does not start only here must not be built again every second. No answer is not a no: cello is just starting.
            let refused = cloud.reload().await.is_err_and(|error| !error.is::<reqwest::Error>());
            let pause = before.map_or(REST, |(_, _, pause)| (pause * 2).min(LONGEST_REST));
            *resting = refused.then(|| (wanted, Instant::now(), pause));
        });
        let _ = timeout(Duration::from_secs(1), work).await;
    }

    /// Something new counts. Every server in reach takes it now and usually runs it when this returns, the others see it as soon as they are back.
    pub async fn announce(self: &Arc<Self>) -> Result<()> {
        self.reload().await?;
        let calls: Vec<_> = self.shared().servers.into_keys().filter(|id| *id != self.endpoint.id()).map(|id| {
            let cloud = self.clone();
            tokio::spawn(async move { timeout(Duration::from_secs(3), cloud.exchange(id)).await })
        }).collect();
        for call in calls {
            let _ = call.await;
        }
        Ok(())
    }

    pub fn learn(self: &Arc<Self>, news: Shared) -> Result<()> {
        let mut shared = self.shared.lock().unwrap();
        let old = shared.clone();
        shared.learn(news);
        if *shared == old {
            return Ok(());
        }
        for id in shared.servers.keys().copied().filter(|id| !old.servers.contains_key(id) && *id != self.endpoint.id()) {
            tokio::spawn(self.clone().stay_connected(id));
            tokio::spawn(self.clone().carry(id));
        }
        shared.save()
    }

    /// After a restart our old connection leads nowhere. Without this it would take seconds to notice.
    pub fn met(&self, id: EndpointId, started: u64) {
        if self.neighbours_started.lock().unwrap().insert(id, started).is_some_and(|before| before != started)
            && let Some(old) = self.links.lock().unwrap().remove(&id)
        {
            old.close(0u32.into(), b"restarted");
        }
    }

    pub fn link(&self, id: &EndpointId) -> Option<Connection> {
        self.links.lock().unwrap().get(id).filter(|c| c.close_reason().is_none()).cloned()
    }

    async fn stay_connected(self: Arc<Self>, id: EndpointId) {
        let mut reachable = true;
        loop {
            let result = timeout(Duration::from_secs(5), self.exchange(id)).await.context("keine Antwort").and_then(|r| r);
            // Say it once, not every second.
            if result.is_ok() != reachable {
                reachable = result.is_ok();
                crate::say(format_args!("Server {}: {}", id.fmt_short(), result.map_or_else(|e| format!("nicht erreichbar, {e:#}"), |()| "wieder da".into())));
            }
            sleep(Duration::from_secs(1)).await;
        }
    }

    async fn exchange(self: &Arc<Self>, id: EndpointId) -> Result<()> {
        let connection = match self.link(&id) {
            Some(connection) => connection,
            None => {
                let place = self.shared().servers.remove(&id).unwrap_or_default();
                ensure!(!place.addresses.is_empty(), "noch keine Adresse");
                let connection = self.endpoint.connect(ServerAddress::new(id, place.addresses).0, ALPN).await?;
                self.links.lock().unwrap().insert(id, connection.clone());
                connection
            }
        };
        match wire::ask(&connection, &Request::Sync { shared: self.shared(), running: self.running(), started: self.started }).await? {
            Response::Synced { shared, running, serving } => {
                self.seen.lock().unwrap().insert(id, (Instant::now(), serving));
                self.catch_up(&running).await;
                self.learn(shared)
            }
            _ => bail!("unerwartete Antwort"),
        }
    }

    /// Takes what cello has for a neighbour and carries it there, encrypted.
    async fn carry(self: Arc<Self>, id: EndpointId) {
        let listener = match TcpListener::bind(inner_address(&id)).await {
            Ok(listener) => listener,
            Err(error) => return crate::say(format_args!("Server {}: {error}", id.fmt_short())),
        };
        loop {
            let Ok((cello, _)) = listener.accept().await else {
                sleep(Duration::from_millis(100)).await;
                continue;
            };
            // Without a link cello hears "no" at once and can look elsewhere.
            let Some(connection) = self.link(&id) else { continue };
            tokio::spawn(tunnel(connection, Request::Neighbour, cello));
        }
    }

    pub fn invite(&self) -> Result<String> {
        ensure!(!ALONE, "Einen Server dazunehmen, das kommt als Nächstes");
        fs::create_dir_all(state("invitations"))?;
        for old in fs::read_dir(state("invitations"))? {
            let old = old?.path();
            if read_invitation(&old).is_none_or(|i| i.until + 24 * 60 * 60 < now()) {
                fs::remove_file(old)?;
            }
        }
        let secret: String = SecretKey::generate().to_bytes()[..16].iter().map(|b| format!("{b:02x}")).collect();
        write_invitation(&secret, &Invitation { until: now() + INVITATION_SECONDS, used_by: None })?;
        Ok(format!("{secret}@{}", ServerAddress(self.endpoint.addr())))
    }

    /// Lets a new server in. The same server may ask again if the answer got lost.
    pub fn redeem(self: &Arc<Self>, secret: &str, server: EndpointId) -> Result<Shared> {
        {
            let _one_at_a_time = self.shared.lock().unwrap();
            let mut invitation = read_invitation(&invitation_file(secret)).context("Diese Einladung gibt es nicht")?;
            ensure!(now() < invitation.until, "Diese Einladung ist abgelaufen");
            ensure!(invitation.used_by.is_none_or(|by| by == server), "Diese Einladung wurde schon benutzt");
            invitation.used_by = Some(server);
            write_invitation(secret, &invitation)?;
        }
        if !self.is_member(&server) {
            self.learn(Shared { servers: [(server, Place::default())].into() })?;
        }
        Ok(self.shared())
    }
}

/// The apps this server had online when it last looked.
pub fn apps_before() -> Vec<String> {
    fs::read(state("online")).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default()
}

/// Only the hash is on the disk, so reading the disk invites nobody.
fn invitation_file(secret: &str) -> std::path::PathBuf {
    let hash: String = Sha256::digest(secret).iter().map(|b| format!("{b:02x}")).collect();
    state("invitations").join(hash)
}

fn read_invitation(file: &Path) -> Option<Invitation> {
    serde_json::from_slice(&fs::read(file).ok()?).ok()
}

fn write_invitation(secret: &str, invitation: &Invitation) -> Result<()> {
    wire::write_private(&invitation_file(secret), &serde_json::to_vec(invitation)?)
}

pub fn parse_invitation(text: &str) -> Result<(String, ServerAddress)> {
    let (secret, inviter) = text.trim().split_once('@').context("Das ist keine Einladung. Eine neue zeigt auf dem Laptop: akua invite")?;
    Ok((secret.to_owned(), ServerAddress::from_str(inviter)?))
}

pub async fn tunnel(connection: Connection, purpose: Request, mut local: TcpStream) -> Result<()> {
    let (mut send, receive) = connection.open_bi().await?;
    wire::send(&mut send, &purpose).await?;
    tokio::io::copy_bidirectional(&mut local, &mut tokio::io::join(receive, send)).await?;
    Ok(())
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn servers_learn_from_each_other() {
        let id = |n| SecretKey::from_bytes(&[n; 32]).public();
        let place = |edition, port| Place { edition, name: String::new(), addresses: vec![([192, 0, 2, 1], port).into()] };
        let mut a = Shared { servers: [(id(1), place(2, 10))].into() };
        let b = Shared { servers: [(id(1), place(1, 99)), (id(2), place(1, 20))].into() };
        a.learn(b.clone());
        assert_eq!(a, Shared { servers: [(id(1), place(2, 10)), (id(2), place(1, 20))].into() });
        let known = a.clone();
        a.learn(b);
        assert_eq!(a, known);
    }

    #[test]
    fn inner_addresses_stay_inside_the_machine() {
        for n in 0..=255 {
            let address = inner_address(&SecretKey::from_bytes(&[n; 32]).public());
            assert!(address.ip().is_loopback() && address.ip() != Ipv4Addr::LOCALHOST);
        }
    }
}
