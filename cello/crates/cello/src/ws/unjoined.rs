// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
//! Upgrades whose client end JavaScript holds and nobody joined yet.
//!
//! A 101 enters an isolate as a plain number. Nothing ties that number to the
//! connection behind it, so the host keeps the connection here until the
//! caller accepts its end or passes the response on. A Worker's end belongs to
//! its request and an object's end to the object, as in workerd: when the
//! owner ends first, the other side sees its peer disconnect.

use crate::engine_api::{HttpResponseWebSocket, WsTarget};
use crate::ws_registry::{
    ws_consume_bind_token, ws_mint_bind_token, ws_take_join_handoff, OutboundWsReq,
};
use hyper::upgrade::OnUpgrade;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

#[derive(Default)]
struct Unjoined {
    /// The caller's side of an upgrade that an object on another node answered.
    tunnels: HashMap<u64, OnUpgrade>,
    /// What an object keeps, by the number that joins it, with its scope.
    objects: HashMap<u64, (String, WsTarget)>,
}

static UNJOINED: LazyLock<Mutex<Unjoined>> = LazyLock::new(Default::default);

/// The number that joins `target`, once.
fn key(target: &WsTarget) -> Option<u64> {
    target.tunnel.or(target.bind)
}

/// Turn a 101 into what its caller's JavaScript gets to hold. `None` when the
/// socket is already gone.
pub(crate) fn hand_out(websocket: HttpResponseWebSocket) -> Option<WsTarget> {
    Some(match websocket {
        HttpResponseWebSocket::Cell(mut target) => {
            target.bind = ws_mint_bind_token(target.id);
            target
        }
        HttpResponseWebSocket::Worker(worker) => {
            crate::http_streams::joinable_worker_target(worker)?
        }
        HttpResponseWebSocket::Tunnel { scope, upgrade } => {
            let parked = crate::ws_registry::random_socket_number();
            UNJOINED.lock().unwrap().tunnels.insert(parked, upgrade);
            WsTarget {
                id: 0,
                scope,
                tunnel: Some(parked),
                bind: None,
            }
        }
    })
}

/// Keep `target` for the object `scope` until it joins, is collected, or ends.
pub(crate) fn keep_for_object(scope: &str, target: WsTarget) {
    if let Some(key) = key(&target) {
        let kept = (scope.to_string(), target);
        UNJOINED.lock().unwrap().objects.insert(key, kept);
    }
}

/// Take a parked upgrade, once.
pub(crate) fn take_tunnel(parked: u64) -> Option<OnUpgrade> {
    let mut unjoined = UNJOINED.lock().unwrap();
    unjoined.objects.remove(&parked);
    unjoined.tunnels.remove(&parked)
}

/// Spend the token that joins a socket of this node, once.
pub(crate) fn take_local(id: u64, token: u64) -> bool {
    let joined = ws_consume_bind_token(id, token);
    if joined {
        UNJOINED.lock().unwrap().objects.remove(&token);
    }
    joined
}

/// Nobody will join `target` any more: disconnect its other side. Without
/// effect on a target that someone joined or passed on.
pub(crate) fn release(target: &WsTarget) {
    if let Some(parked) = target.tunnel {
        // Dropping the upgrade closes the connection to the other node.
        drop(take_tunnel(parked));
        return;
    }
    if !target
        .bind
        .is_some_and(|token| take_local(target.id, token))
    {
        return;
    }
    // A loaded worker's socket goes with its handoff. An object must hear of
    // it, which takes the host.
    if ws_take_join_handoff(target.id).is_none() {
        if let Some(host) = crate::host_channels::outbound_ws_tx() {
            let _ = host.send(OutboundWsReq::release(target.clone()));
        }
    }
}

/// Release what an event was handed and nobody took over.
pub(crate) fn release_event(targets: &[WsTarget]) {
    for target in targets {
        let kept = |key| UNJOINED.lock().unwrap().objects.contains_key(&key);
        if !key(target).is_some_and(kept) {
            release(target);
        }
    }
}

/// Release what the object `scope` still kept when it ended.
pub(crate) fn release_object(scope: &str) {
    let kept: Vec<WsTarget> = UNJOINED
        .lock()
        .unwrap()
        .objects
        .extract_if(|_, (object, _)| object == scope)
        .map(|(_, (_, target))| target)
        .collect();
    kept.iter().for_each(release);
}
