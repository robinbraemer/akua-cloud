// Modified from ryuzcorp/cello 0f9b2b1. See MODIFICATIONS.md.
// Modified by Ryuz Corp (Cello): operator token for the internal listener.
// Copyright 2026 Deno Land Inc. Apache-2.0 license.

// Peer probing is a real-wire diagnostic outside the Actor execution domain.
#![allow(clippy::disallowed_types)]

//! Challenge-bound proof that a diagnostic reached the node named by a lease.

use anyhow::{anyhow, Context};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use rand::Rng;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

const PROBE_DOMAIN: &str = "cells-peer-probe-v1";
const CLOCK_DOMAIN: &str = "cells-peer-clock-v1";
const CHALLENGE_BYTES: usize = 32;
const MAX_RESPONSE_BYTES: usize = 4096;
pub(crate) const REEXEC_SIGNER_ENV: &str = "CELLO_REEXEC_PROBE_SIGNING_KEY";
static INSTALLED_SIGNER: OnceLock<PeerProbeSigner> = OnceLock::new();

pub struct PeerProbeSigner {
    key: SigningKey,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct PeerProbeResponse {
    version: u8,
    node: String,
    advertise: String,
    challenge: String,
    signature: String,
    /// Signed apart from the rest, so that a node that predates it still
    /// accepts this answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    clocks: Option<SignedClocks>,
}

/// What the clocks of a node read while it answered a probe.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct Clocks {
    /// See [`cello_logic::lease_life::LeaseClock::id`].
    pub id: u64,
    pub mono_ms: u64,
    pub wall_ms: u64,
}

#[derive(Debug, Deserialize, Serialize)]
struct SignedClocks {
    #[serde(flatten)]
    clocks: Clocks,
    signature: String,
}

/// The node a probe goes to, as its lease names it.
#[derive(Clone, Debug)]
pub struct ProbeTarget {
    pub node: String,
    pub addr: String,
    pub probe_public_key: String,
    pub peer_protocol: u16,
}

impl From<&cello_logic::CapacityPeer> for ProbeTarget {
    fn from(peer: &cello_logic::CapacityPeer) -> Self {
        Self {
            node: peer.node.clone(),
            addr: peer.addr.clone(),
            probe_public_key: peer.probe_public_key.clone(),
            peer_protocol: peer.peer_protocol,
        }
    }
}

impl From<&cello_logic::NodeLeaseRecord> for ProbeTarget {
    fn from(lease: &cello_logic::NodeLeaseRecord) -> Self {
        Self {
            node: lease.node.clone(),
            addr: lease.addr.clone(),
            probe_public_key: lease.generation.clone(),
            peer_protocol: lease.peer_protocol,
        }
    }
}

impl From<&crate::ownership_store::NodeLeaseWire> for ProbeTarget {
    fn from(lease: &crate::ownership_store::NodeLeaseWire) -> Self {
        Self {
            node: lease.node.clone(),
            addr: lease.addr.clone(),
            probe_public_key: lease.probe_public_key.clone(),
            peer_protocol: lease.peer_protocol,
        }
    }
}

impl PeerProbeSigner {
    fn generate() -> Self {
        let mut secret = [0_u8; 32];
        crate::OsRng.fill_bytes(&mut secret);
        Self::from_secret(secret)
    }

    fn from_secret(mut secret: [u8; 32]) -> Self {
        let key = SigningKey::from_bytes(&secret);
        secret.fill(0);
        Self { key }
    }

    fn public_key_hex(&self) -> String {
        encode_hex(&self.key.verifying_key().to_bytes())
    }

    fn respond(
        &self,
        node: &str,
        advertise: &str,
        challenge: &str,
        clocks: Clocks,
    ) -> anyhow::Result<PeerProbeResponse> {
        validate_challenge(challenge)?;
        let signature = self
            .key
            .sign(probe_payload(node, advertise, challenge).as_bytes());
        Ok(PeerProbeResponse {
            version: 1,
            node: node.to_string(),
            advertise: advertise.to_string(),
            challenge: challenge.to_string(),
            signature: encode_hex(&signature.to_bytes()),
            clocks: Some(SignedClocks {
                clocks,
                signature: encode_hex(
                    &self
                        .key
                        .sign(clock_payload(node, challenge, clocks).as_bytes())
                        .to_bytes(),
                ),
            }),
        })
    }
}

pub fn install_signer() -> anyhow::Result<String> {
    let signer = match std::env::var(REEXEC_SIGNER_ENV) {
        Ok(encoded) => {
            // The handoff exists only in the new image's initial environment.
            // Remove it before any adapter subprocess is launched.
            std::env::remove_var(REEXEC_SIGNER_ENV);
            PeerProbeSigner::from_secret(
                decode_hex(&encoded).context("invalid re-exec peer probe signing key")?,
            )
        }
        Err(std::env::VarError::NotPresent) => PeerProbeSigner::generate(),
        Err(std::env::VarError::NotUnicode(_)) => {
            std::env::remove_var(REEXEC_SIGNER_ENV);
            return Err(anyhow!("re-exec peer probe signing key is not UTF-8"));
        }
    };
    let public_key = signer.public_key_hex();
    INSTALLED_SIGNER
        .set(signer)
        .map_err(|_| anyhow!("peer probe signer is already installed"))?;
    Ok(public_key)
}

pub(crate) fn reexec_signer_secret() -> anyhow::Result<String> {
    let signer = INSTALLED_SIGNER
        .get()
        .context("peer probe signer is not installed")?;
    let mut secret = signer.key.to_bytes();
    let encoded = encode_hex(&secret);
    secret.fill(0);
    Ok(encoded)
}

pub fn respond(node: &str, advertise: &str, challenge: &str) -> anyhow::Result<PeerProbeResponse> {
    INSTALLED_SIGNER
        .get()
        .context("peer probe signer is not installed")?
        .respond(
            node,
            advertise,
            challenge,
            Clocks {
                id: crate::asyncrt::mono_clock_id(),
                mono_ms: crate::asyncrt::mono_ms(),
                wall_ms: crate::ownership_store::now_ms(),
            },
        )
}

/// Ask `node` to prove who it is. Its clocks come with the answer, unless it
/// predates them.
pub async fn probe(
    client: &reqwest::Client,
    node: &ProbeTarget,
    auth: &crate::peer_auth::PeerAuth,
) -> anyhow::Result<Option<Clocks>> {
    if node.probe_public_key.is_empty() {
        return Err(anyhow!(
            "node {} has no signed-probe key; restart it with a current cello",
            node.node
        ));
    }
    if node.peer_protocol != crate::peer_auth::PROTOCOL_VERSION {
        return Err(anyhow!(
            "node {} speaks incompatible peer protocol {}",
            node.node,
            node.peer_protocol,
        ));
    }
    let challenge = random_challenge();
    let path = "/peer/probe";
    let request = auth.sign(
        client.get(format!("http://{}{path}", node.addr)),
        "GET",
        path,
        &[],
        &node.node,
    )?;
    let request = crate::operator_token::authenticate(request)?;
    let mut response = request
        .header("x-cells-probe-challenge", &challenge)
        .send()
        .await
        .with_context(|| format!("connect directly to node {} at {}", node.node, node.addr))?;
    let status = response.status();
    if !status.is_success() {
        return Err(if status.as_u16() == 401 || status.as_u16() == 403 {
            anyhow!(
                "node {} rejected the signed probe (HTTP {status})",
                node.node
            )
        } else {
            anyhow!(
                "node {} probe failed with HTTP {status}; an intermediary may have answered instead of the node",
                node.node
            )
        });
    }
    crate::peer_auth::validate_response(response.headers())?;
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.context("read signed peer probe")? {
        if body.len().saturating_add(chunk.len()) > MAX_RESPONSE_BYTES {
            return Err(anyhow!("node {} returned an oversized probe", node.node));
        }
        body.extend_from_slice(&chunk);
    }
    let response: PeerProbeResponse =
        serde_json::from_slice(&body).context("decode signed peer probe")?;
    verify(node, &challenge, &response)
}

fn verify(
    expected: &ProbeTarget,
    challenge: &str,
    response: &PeerProbeResponse,
) -> anyhow::Result<Option<Clocks>> {
    if response.version != 1
        || response.node != expected.node
        || response.advertise != expected.addr
        || response.challenge != challenge
    {
        return Err(anyhow!("signed peer probe identity or challenge mismatch"));
    }
    let public_key = decode_hex::<32>(&expected.probe_public_key)
        .context("invalid peer probe public key in node lease")?;
    let signature =
        decode_hex::<64>(&response.signature).context("invalid peer probe signature encoding")?;
    let public_key =
        VerifyingKey::from_bytes(&public_key).context("invalid peer probe public key")?;
    public_key
        .verify(
            probe_payload(&response.node, &response.advertise, &response.challenge).as_bytes(),
            &Signature::from_bytes(&signature),
        )
        .context("peer probe signature verification failed")?;
    let Some(signed) = &response.clocks else {
        return Ok(None);
    };
    let signature =
        decode_hex::<64>(&signed.signature).context("invalid peer clock signature encoding")?;
    public_key
        .verify(
            clock_payload(&response.node, challenge, signed.clocks).as_bytes(),
            &Signature::from_bytes(&signature),
        )
        .context("peer clock signature verification failed")?;
    Ok(Some(signed.clocks))
}

/// The challenge binds the reading to this probe: it was taken after the probe
/// left, and nobody can keep an old one for later.
fn clock_payload(node: &str, challenge: &str, clocks: Clocks) -> String {
    let Clocks {
        id,
        mono_ms,
        wall_ms,
    } = clocks;
    format!("{CLOCK_DOMAIN}\n{node}\n{challenge}\n{id}\n{mono_ms}\n{wall_ms}")
}

fn probe_payload(node: &str, advertise: &str, challenge: &str) -> String {
    format!("{PROBE_DOMAIN}\n{node}\n{advertise}\n{challenge}")
}

fn random_challenge() -> String {
    let mut challenge = [0_u8; CHALLENGE_BYTES];
    crate::OsRng.fill_bytes(&mut challenge);
    encode_hex(&challenge)
}

fn validate_challenge(challenge: &str) -> anyhow::Result<()> {
    decode_hex::<CHALLENGE_BYTES>(challenge)
        .map(|_| ())
        .context("probe challenge must be 32 lowercase hexadecimal bytes")
}

fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        encoded.push(HEX[(byte >> 4) as usize] as char);
        encoded.push(HEX[(byte & 0x0f) as usize] as char);
    }
    encoded
}

fn decode_hex<const N: usize>(encoded: &str) -> anyhow::Result<[u8; N]> {
    if encoded.len() != N * 2 {
        return Err(anyhow!("incorrect hexadecimal length"));
    }
    let mut decoded = [0_u8; N];
    for (index, pair) in encoded.as_bytes().as_chunks::<2>().0.iter().enumerate() {
        decoded[index] = (hex_nibble(pair[0])? << 4) | hex_nibble(pair[1])?;
    }
    Ok(decoded)
}

fn hex_nibble(value: u8) -> anyhow::Result<u8> {
    match value {
        b'0'..=b'9' => Ok(value - b'0'),
        b'a'..=b'f' => Ok(value - b'a' + 10),
        _ => Err(anyhow!("hexadecimal must be lowercase ASCII")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLOCKS: Clocks = Clocks {
        id: 7,
        mono_ms: 1_000,
        wall_ms: 2_000,
    };

    fn asked() -> (ProbeTarget, String, PeerProbeResponse) {
        let signer = PeerProbeSigner::generate();
        let target = ProbeTarget {
            node: "n1".into(),
            addr: "127.0.0.1:9".into(),
            probe_public_key: signer.public_key_hex(),
            peer_protocol: crate::peer_auth::PROTOCOL_VERSION,
        };
        let challenge = random_challenge();
        let answer = signer
            .respond(&target.node, &target.addr, &challenge, CLOCKS)
            .expect("answers");
        (target, challenge, answer)
    }

    #[test]
    fn a_probe_brings_the_clocks_of_the_peer() {
        let (target, challenge, answer) = asked();
        let wire = serde_json::to_vec(&answer).expect("encodes");
        let answer = serde_json::from_slice(&wire).expect("decodes");
        assert_eq!(
            verify(&target, &challenge, &answer).expect("signed"),
            Some(CLOCKS)
        );
    }

    /// Whoever could change a reading could have a living node taken over.
    #[test]
    fn a_changed_or_repeated_reading_is_refused() {
        let (target, challenge, mut answer) = asked();
        answer.clocks.as_mut().unwrap().clocks.mono_ms += 1;
        assert!(verify(&target, &challenge, &answer).is_err());

        let (target, _, old) = asked();
        let challenge = random_challenge();
        let repeated = PeerProbeResponse {
            challenge: challenge.clone(),
            ..old
        };
        assert!(verify(&target, &challenge, &repeated).is_err());
    }

    #[test]
    fn a_node_that_names_no_clocks_still_proves_who_it_is() {
        let (target, challenge, mut answer) = asked();
        answer.clocks = None;
        assert_eq!(verify(&target, &challenge, &answer).expect("signed"), None);
    }
}
