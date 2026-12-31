// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
// Modified by Ryuz Corp (Cello): peers tell each other what their monotonic
// clocks read.

//! Asks every peer now and then what its monotonic clock reads, and tells the
//! core. With it the core knows to the millisecond when the lease of a peer
//! that lost power ends (`cello_logic::lease_life`), without trusting a wall
//! clock and without waiting.

use crate::actor::Message;
use crate::peer_auth::PeerAuth;
use crate::peer_probe::{probe, ProbeTarget};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc::UnboundedSender;

/// One answer serves for the life of the peer's process. Asking again keeps
/// the allowance for two clocks that drift apart at a few milliseconds.
const ASK_AGAIN_MS: u64 = 60_000;
const ANSWER_WITHIN: Duration = Duration::from_secs(2);
/// How long a question that got no answer yet stands.
const ASK_ONCE_MS: u64 = ANSWER_WITHIN.as_millis() as u64;
/// Wall clocks further apart than this deserve a look by whoever runs them.
const WALL_CLOCKS_APART_MS: u64 = 1_000;

/// For each peer the process asked last, by its probe key, and when to ask it
/// again.
#[derive(Default)]
struct Due(BTreeMap<String, (String, u64)>);

impl Due {
    /// Whether to ask now. A yes counts as asked.
    fn take(&mut self, node: &str, key: &str, now_mono_ms: u64) -> bool {
        let waits = (self.0.get(node)).is_some_and(|(k, at)| k == key && now_mono_ms < *at);
        if !waits {
            self.next(node, key, now_mono_ms + ASK_ONCE_MS);
        }
        !waits
    }

    fn next(&mut self, node: &str, key: &str, at_mono_ms: u64) {
        (self.0).insert(node.to_string(), (key.to_string(), at_mono_ms));
    }
}

pub struct PeerClocks {
    node: String,
    http: reqwest::Client,
    auth: Arc<PeerAuth>,
    core: UnboundedSender<Message>,
    due: Arc<Mutex<Due>>,
}

impl PeerClocks {
    pub fn new(
        node: String,
        http: reqwest::Client,
        auth: Arc<PeerAuth>,
        core: UnboundedSender<Message>,
    ) -> Self {
        Self {
            node,
            http,
            auth,
            core,
            due: Arc::default(),
        }
    }

    /// Ask every peer that has not answered lately. Returns at once: a peer
    /// that is gone must not delay the questions to the others.
    ///
    /// The fleet sample asks everyone, but it can fail for many seconds after
    /// a restart. So whoever reads a peer's lease asks too: a cell is only
    /// ever forwarded to a peer whose clock was asked for by then.
    pub fn ask(&self, peers: impl IntoIterator<Item = ProbeTarget>) {
        let now = crate::asyncrt::mono_ms();
        for peer in peers.into_iter().filter(|peer| peer.node != self.node) {
            let key = &peer.probe_public_key;
            if key.is_empty() || !self.due.lock().unwrap().take(&peer.node, key, now) {
                continue;
            }
            let (http, auth) = (self.http.clone(), self.auth.clone());
            let (core, due) = (self.core.clone(), self.due.clone());
            crate::asyncrt::spawn(async move {
                let asked_ms = crate::ownership_store::now_ms();
                let answer =
                    crate::asyncrt::timeout(ANSWER_WITHIN, probe(&http, &peer, &auth)).await;
                let clocks = match answer {
                    Ok(Ok(Some(clocks))) => clocks,
                    // A node that predates the clocks. Its leases are judged by
                    // how long they stand still.
                    Ok(Ok(None)) => return,
                    Ok(Err(error)) => {
                        tracing::debug!(node = %peer.node, error = format!("{error:#}"), "peer clock unknown");
                        return;
                    }
                    Err(_) => {
                        tracing::debug!(node = %peer.node, "peer clock unknown: no answer in time");
                        return;
                    }
                };
                // Taken after the answer: the peer's clock reads at least what
                // it said by now.
                let heard_mono_ms = crate::asyncrt::mono_ms();
                let answered_ms = crate::ownership_store::now_ms();
                let apart = (asked_ms.saturating_sub(clocks.wall_ms))
                    .max(clocks.wall_ms.saturating_sub(answered_ms));
                if apart > WALL_CLOCKS_APART_MS {
                    tracing::warn!(
                        event = "peer_wall_clocks_apart",
                        node = %peer.node,
                        apart_ms = apart,
                        "the wall clock of this node and a peer's differ; check time \
                         synchronization on both"
                    );
                }
                let _ = core.send(Message::PeerClockHeard {
                    node: peer.node.clone(),
                    clock: clocks.id,
                    said_ms: clocks.mono_ms,
                    heard_mono_ms,
                });
                let again = heard_mono_ms + ASK_AGAIN_MS;
                (due.lock().unwrap()).next(&peer.node, &peer.probe_public_key, again);
            })
            .detach();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_readers_ask_a_process_once_and_a_new_process_at_once() {
        let mut due = Due::default();
        assert!(due.take("a", "k1", 10));
        assert!(!due.take("a", "k1", 10), "the question is on its way");
        assert!(due.take("b", "k1", 10), "another peer");
        assert!(due.take("a", "k2", 11), "a new process has a new clock");
        assert!(!due.take("a", "k2", 10 + ASK_ONCE_MS));
        assert!(due.take("a", "k2", 11 + ASK_ONCE_MS), "no answer came");
        due.next("a", "k2", 100_000);
        assert!(!due.take("a", "k2", 99_999));
        assert!(due.take("a", "k2", 100_000));
    }
}
