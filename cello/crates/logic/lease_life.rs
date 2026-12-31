// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
// Modified by Ryuz Corp (Cello): a peer's lease is judged without comparing
// two wall clocks.

//! When may this node believe that another node's lease has run out?
//!
//! A node serves its cells until its own monotonic clock reaches the end of
//! its lease. Comparing the `expires_ms` it wrote with a different machine's
//! wall clock is no proof of that: a wall clock that jumps ahead makes every
//! lease in the fleet look dead while its holder still answers.
//!
//! Two proofs need no wall clock, and the earlier one counts:
//!
//! 1. **The peer said what its monotonic clock reads.** The lease names its end
//!    on that same clock. A message only ever arrives after it was sent, so
//!    the peer's clock reads at least what it said plus the time since then.
//!    One message in the life of the process is enough, and a slow one only
//!    makes this node wait longer.
//! 2. **The record stood still.** The peer wrote it before this node first read
//!    it, so a record that has not changed for as long as it grants is over.
//!
//! The wall clock still decides what to do while there is no proof yet:
//! forward the request to a peer that looks alive, or wait for the proof.

use std::collections::BTreeMap;

use crate::types::{NodeId, NodeLeaseRecord};

/// A monotonic clock may run slower than another one by one part in this many.
const MAX_DRIFT: u64 = 1_000;

/// The end of a lease on its holder's own monotonic clock.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LeaseClock {
    /// Names the clock. A random number for each process, because each
    /// process counts from its own start. Zero: the holder predates this field.
    pub id: u64,
    /// The holder stops serving a fixed gap before this. Nothing below needs
    /// the gap: it is there for what no proof covers, such as an answer that
    /// was allowed out in time and is still on its way through a busy machine.
    pub until_ms: u64,
    /// How long before `until_ms` the holder read the clock.
    pub for_ms: u64,
}

/// What a peer said about its monotonic clock, and when this node heard it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Heard {
    id: u64,
    said_ms: u64,
    at_mono_ms: u64,
}

/// A lease record, and since when this node knows it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Seen {
    generation: String,
    expires_ms: u64,
    clock: LeaseClock,
    since_mono_ms: u64,
    /// It replaced a record that had not run out yet: the peer is renewing.
    renewed: bool,
}

/// What this node may do about a peer's lease. `until_mono_ms` is the instant
/// on this node's monotonic clock at which the lease is provably over unless
/// the peer renews it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeaseLife {
    /// Over. The holder has stopped, and cannot renew this lease any more.
    Over,
    /// Forward to the holder.
    Running { until_mono_ms: u64 },
    /// The wall clock says over, and nothing proves it. Read again then.
    Unproven { until_mono_ms: u64 },
}

/// One read of a peer's lease, on this node's clocks. `asked` must be taken
/// before the read started and `answered` after it returned.
#[derive(Clone, Copy, Debug)]
pub struct LeaseRead {
    pub asked_ms: u64,
    pub asked_mono_ms: u64,
    pub answered_mono_ms: u64,
}

impl LeaseRead {
    pub fn before(asked_ms: u64, asked_mono_ms: u64) -> Self {
        Self {
            asked_ms,
            asked_mono_ms,
            answered_mono_ms: asked_mono_ms,
        }
    }

    pub fn answered(self, answered_mono_ms: u64) -> Self {
        Self {
            answered_mono_ms,
            ..self
        }
    }
}

/// Everything this node knows about its peers' leases.
#[derive(Clone, Debug, Default)]
pub struct LeaseLives {
    heard: BTreeMap<NodeId, Heard>,
    seen: BTreeMap<NodeId, Seen>,
}

/// The time on a fast clock by which a slow one has surely counted `ms`.
fn surely(ms: u64) -> u64 {
    ms.saturating_add(ms.div_ceil(MAX_DRIFT - 1))
}

impl LeaseLives {
    /// `node` said that its clock `id` read `said_ms`, and this node heard it
    /// at `at_mono_ms`.
    pub fn heard(&mut self, node: &str, id: u64, said_ms: u64, at_mono_ms: u64) {
        // An earlier message can say more than a new one that was slow.
        if let Some(old) = self.heard.get(node).filter(|old| old.id == id) {
            let since = at_mono_ms.saturating_sub(old.at_mono_ms);
            if old
                .said_ms
                .saturating_add(since - since.div_ceil(MAX_DRIFT))
                >= said_ms
            {
                return;
            }
        }
        let heard = Heard {
            id,
            said_ms,
            at_mono_ms,
        };
        self.heard.insert(node.to_string(), heard);
    }

    /// Judge `lease`, which `read` returned. `ttl_ms` is this node's own time
    /// to live, for a holder that does not say how long its lease runs.
    pub fn judge(&mut self, lease: &NodeLeaseRecord, read: LeaseRead, ttl_ms: u64) -> LeaseLife {
        // The tombstone of a node that was proven dead before.
        if lease.expires_ms == 0 {
            return LeaseLife::Over;
        }
        let known = lease.clock.id != 0;
        let grant_ms = if known { lease.clock.for_ms } else { ttl_ms };
        let looks_over = lease.expires_ms <= read.asked_ms;

        let old = self.seen.get(&lease.node);
        let same = old.is_some_and(|old| {
            old.generation == lease.generation
                && old.expires_ms == lease.expires_ms
                && old.clock == lease.clock
        });
        if !same {
            let renewed = old.is_some_and(|old| {
                let over = old.since_mono_ms.saturating_add(surely(grant_ms));
                old.generation == lease.generation && read.answered_mono_ms < over
            });
            let seen = Seen {
                generation: lease.generation.clone(),
                expires_ms: lease.expires_ms,
                clock: lease.clock,
                since_mono_ms: read.answered_mono_ms,
                renewed,
            };
            self.seen.insert(lease.node.clone(), seen);
        }
        let seen = &self.seen[&lease.node];
        let stood_still = seen.since_mono_ms.saturating_add(surely(grant_ms));
        let said = (self.heard.get(&lease.node))
            .filter(|heard| known && heard.id == lease.clock.id)
            .map(|heard| {
                let left = lease.clock.until_ms.saturating_sub(heard.said_ms);
                heard.at_mono_ms.saturating_add(surely(left))
            });
        let until_mono_ms = said.map_or(stood_still, |said| said.min(stood_still));

        // Judged at the instant before the read: a renewal that lands after
        // it lands after the end of the lease, and its holder stops.
        // A holder that names no clock can have been granted longer than
        // this node's own time to live, so its wall clock must agree.
        if read.asked_mono_ms >= until_mono_ms && (known || looks_over) {
            return LeaseLife::Over;
        }
        // A holder renews three times per lease. One with most of its lease
        // left is alive, whatever the wall clock says.
        let left = until_mono_ms.saturating_sub(read.asked_mono_ms);
        let alive = (said.is_some() || seen.renewed) && left > grant_ms / 3;
        if looks_over && !alive {
            LeaseLife::Unproven { until_mono_ms }
        } else {
            LeaseLife::Running { until_mono_ms }
        }
    }
}
