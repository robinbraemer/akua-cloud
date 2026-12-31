//! What laptop and server say to each other over iroh.
use std::{fs, net::SocketAddr, path::Path, str::FromStr, time::Duration};

use anyhow::{Context, Result, anyhow, bail, ensure};
use iroh::{
    Endpoint, EndpointAddr, EndpointId, RelayMode, SecretKey,
    endpoint::{Builder, Connection, PortmapperConfig, QuicTransportConfig, VarInt, presets},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    time::timeout,
};

use crate::{cloud::Shared, status::Facts};

pub const ALPN: &[u8] = b"akua/0";
/// Largest app package a server accepts.
pub const MAX_BUNDLE: u64 = 64 * 1024 * 1024;
const MAX_MESSAGE: u32 = 64 * 1024;

/// First message on every stream.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", tag = "kind")]
pub enum Request {
    /// Followed by the package (tar.gz) until the end of the stream.
    Deploy { app: String },
    /// Followed by the raw bytes of one HTTP connection to the app.
    Tunnel,
    /// The owner wants to add a server.
    Invite,
    /// The owner gives up the disputed writes of this object.
    Reopen { object: String },
    /// The only thing a stranger may ask.
    Join { secret: String },
    /// What runs?
    Status,
    /// Which servers does this cloud have?
    Servers,
    /// Between servers: this is what I know, what do you know? `running` differs with every version of every app, `started` after every start.
    Sync {
        shared: Shared,
        #[serde(default)]
        running: String,
        started: u64,
    },
    /// Between servers, followed by the raw bytes of one connection from cello to cello.
    Neighbour,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", tag = "kind")]
pub enum Response {
    Deployed { version: String },
    Invited { invitation: String },
    Reopened,
    /// Everything a new server needs, including the access to the bucket.
    Joined { owner: EndpointId, settings: String, shared: Shared },
    Servers { servers: Vec<String> },
    Status { facts: Facts },
    /// `serving`: cello answers here.
    Synced {
        shared: Shared,
        #[serde(default)]
        running: String,
        serving: bool,
    },
    Failed { reason: String },
}

pub async fn send<T: Serialize>(stream: &mut (impl AsyncWrite + Unpin), message: &T) -> Result<()> {
    let body = serde_json::to_vec(message)?;
    stream.write_u32(u32::try_from(body.len())?).await?;
    stream.write_all(&body).await?;
    Ok(())
}

pub async fn receive<T: DeserializeOwned>(stream: &mut (impl AsyncRead + Unpin)) -> Result<T> {
    let length = stream.read_u32().await?;
    ensure!(length <= MAX_MESSAGE, "Nachricht zu groß");
    let mut body = vec![0; length as usize];
    stream.read_exact(&mut body).await?;
    Ok(serde_json::from_slice(&body)?)
}

/// One question, one answer.
pub async fn ask(connection: &Connection, question: &Request) -> Result<Response> {
    let (mut send, mut receive) = connection.open_bi().await?;
    self::send(&mut send, question).await?;
    send.finish()?;
    answer(&mut receive).await
}

pub async fn answer(stream: &mut (impl AsyncRead + Unpin)) -> Result<Response> {
    match receive(stream).await.context("Der Server hat nicht zu Ende geantwortet")? {
        Response::Failed { reason } => bail!("{reason}"),
        response => Ok(response),
    }
}

pub async fn connect(endpoint: &Endpoint, address: &ServerAddress) -> Result<Connection> {
    timeout(Duration::from_secs(10), endpoint.connect(address.0.clone(), ALPN))
        .await
        .map_err(|_| anyhow!("Der Server antwortet nicht. Ist er an, und ist UDP-Port 7443 offen?"))?
        .context("Der Server nimmt die Verbindung nicht an")
}

/// iroh without foreign relays or directories: only the addresses we name.
pub fn endpoint(key: SecretKey) -> Builder {
    // A dead server is noticed after five seconds of silence.
    let quic = QuicTransportConfig::builder()
        .max_idle_timeout(Some(VarInt::from_u32(5_000).into()))
        .keep_alive_interval(Duration::from_secs(1))
        // cello needs one stream for every call and every WebSocket.
        .max_concurrent_bidi_streams(VarInt::from_u32(10_000))
        .build();
    Endpoint::builder(presets::Minimal).transport_config(quic).secret_key(key).relay_mode(RelayMode::Disabled).portmapper_config(PortmapperConfig::Disabled)
}

/// Reads the key of this machine, or creates it. Only its owner can read the file.
pub fn load_or_create_key(path: &Path) -> Result<SecretKey> {
    if let Ok(bytes) = fs::read(path) {
        let bytes: [u8; 32] = bytes.as_slice().try_into().with_context(|| format!("{} ist beschädigt", path.display()))?;
        return Ok(SecretKey::from_bytes(&bytes));
    }
    let key = SecretKey::generate();
    write_private(path, &key.to_bytes())?;
    Ok(key)
}

/// Readable by its owner only, and never half written, even if two programs write at once.
pub fn write_private(path: &Path, content: &[u8]) -> Result<()> {
    use std::io::Write;
    let folder = path.parent().context("Pfad ohne Ordner")?;
    fs::create_dir_all(folder)?;
    let mut file = tempfile::NamedTempFile::new_in(folder).with_context(|| format!("{} lässt sich nicht schreiben", path.display()))?;
    file.write_all(content)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    // After a power cut the new name must be there as well.
    fs::File::open(folder)?.sync_all()?;
    Ok(())
}

/// Where a server is: `KEY@IP:PORT,IP:PORT`. The key proves it is the right one.
#[derive(Clone, Debug, PartialEq)]
pub struct ServerAddress(pub EndpointAddr);

impl ServerAddress {
    pub fn new(id: EndpointId, addresses: impl IntoIterator<Item = SocketAddr>) -> Self {
        Self(addresses.into_iter().fold(EndpointAddr::new(id), EndpointAddr::with_ip_addr))
    }
}

impl FromStr for ServerAddress {
    type Err = anyhow::Error;
    fn from_str(text: &str) -> Result<Self> {
        let Some((id, addresses)) = text.trim().split_once('@') else {
            bail!("Das ist keine Server-Adresse. Sie sieht so aus: SCHLÜSSEL@IP:PORT");
        };
        let id = EndpointId::from_str(id).context("Der Schlüssel in der Adresse stimmt nicht")?;
        let addresses: Vec<SocketAddr> = addresses.split(',').map(|a| a.parse().with_context(|| format!("{a} ist keine Adresse"))).collect::<Result<_>>()?;
        Ok(Self::new(id, addresses))
    }
}

impl std::fmt::Display for ServerAddress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let addresses: Vec<_> = self.0.ip_addrs().map(ToString::to_string).collect();
        write!(f, "{}@{}", self.0.id, addresses.join(","))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_address_survives_the_round_trip() {
        let id = SecretKey::from_bytes(&[7; 32]).public();
        let text = format!("{id}@192.0.2.1:7443,[2001:db8::1]:7443");
        assert_eq!(ServerAddress::from_str(&text).unwrap().to_string(), text);
        assert!(ServerAddress::from_str("192.0.2.1:7443").is_err());
        assert!(ServerAddress::from_str(&format!("{id}@nope")).is_err());
    }
}
