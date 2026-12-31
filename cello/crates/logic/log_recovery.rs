// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
// Modified by Ryuz Corp (Cello): the recovery of a dead session's log as a state machine.
// Copyright 2026 Deno Land Inc. Apache-2.0 license.

//! Who brings the log of a dead session into the bucket, and when may rows
//! be given up?
//!
//! Every node that finds such a log runs one [`Recovery`] for it: the node
//! whose own log it is, while it boots, and any other node beside its work.
//! The executor tells what happened ([`Event`]) and what time it is ([`Now`]),
//! and gets the next thing to do ([`Step`]). Network, disk and clock stay
//! outside, so a model checker can run exactly this code through every order
//! of events.
//!
//! The rules:
//! - Rows on the disk of a node that is up are never given up. Whether it is
//!   up shows in the bucket ([`LifeSign`]), not only on the link to it.
//! - A node that is up and holds a copy always gets on. So the claim belongs
//!   to whoever has something to bring in. A recovery that found no copy gives
//!   it back at once, and asks on without it.
//! - A silent member is given up only after [`Timing::grace_ms`] of asking in
//!   vain, without any sign of life. That proves nothing while the bucket
//!   takes no writes: then nobody can leave a sign there, although it may
//!   still answer. So silence counts only as far as this node's own writes
//!   prove that the bucket takes them ([`Writes`]).
//! - The log is sealed only under the claim, and a loss is recorded first.
//! - No wall clock of this node is ever held against a time that another node
//!   wrote. What another node writes counts by whether it changes, and how long
//!   it stands still is measured here ([`Now::mono_ms`]).

use std::collections::BTreeMap;

use crate::log_tier;
use crate::log_tier::LogRecord;
use crate::log_tier::LogState;
use crate::NodeId;

/// Why this node recovers the log, which says what it does when it cannot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    /// Beside other work. Another node that is on it is left alone, and an
    /// undecided log waits for the next sweep. Every peer used to take the
    /// claim over after a fixed wait and repeat the same gather.
    Sweep,
    /// A cold route that needs the seal. It waits behind a live claim, but a
    /// silent member is an error to it: the route has its own retries and
    /// its own deadline.
    Route,
    /// The node boots, and this is its own log. Nothing here can serve before
    /// the log is sealed, so it waits for whatever is missing.
    Boot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Timing {
    /// How long a member has to be silent before it is given up.
    pub grace_ms: u64,
    /// Two questions further apart than this say nothing about the time
    /// between them, so the silence starts over.
    pub ask_gap_ms: u64,
    /// How often a claimant, and a node that waits, says that it is up.
    pub heartbeat_ms: u64,
    /// A claim that this node saw standing still for this long may be taken
    /// over.
    pub claim_ttl_ms: u64,
}

/// `mono_ms` measures durations inside this process. `wall_ms` is only what
/// this node writes into the bucket's records, for people and for a change.
#[derive(Clone, Copy, Debug)]
pub struct Now {
    pub mono_ms: u64,
    pub wall_ms: u64,
    pub writes: Writes,
}

/// Since when, and until when, the bucket took what this process wrote: its
/// lease while it serves, its heartbeats while it recovers. By `mono_ms`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Writes {
    /// `None` after a failure, until the next write gets through. Then the
    /// proof starts over, and with it every grace: a node that came up during
    /// the failure needs its time to write too.
    pub since_ms: Option<u64>,
    pub until_ms: u64,
}

impl Writes {
    /// A write got through. A client may have retried it for long, so a pause
    /// that lost heartbeats do not explain counts as a failure.
    pub fn took(&mut self, now_ms: u64, timing: &Timing) {
        if now_ms.saturating_sub(self.until_ms) >= 3 * timing.heartbeat_ms {
            self.failed();
        }
        self.since_ms.get_or_insert(now_ms);
        self.until_ms = now_ms;
    }

    /// The bucket did not take a write, or did not answer before it.
    pub fn failed(&mut self) {
        self.since_ms = None;
    }

    /// How much of the time since `from_ms` they prove.
    fn proven_ms(&self, from_ms: u64) -> u64 {
        self.since_ms
            .map_or(0, |since| self.until_ms.saturating_sub(since.max(from_ms)))
    }
}

/// What a node that is up keeps changing in its own lease: the expiry while
/// it serves, and [`LogRecord::owner_ms`] while it boots and waits. Only a
/// change counts, so no two clocks have to agree.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct LifeSign {
    pub expires_ms: u64,
    pub owner_ms: Option<u64>,
}

/// A member of the dead session's ensemble that this node asked and that has
/// not decided anything. Only the time during which this process asked and
/// heard nothing counts: a power cut that took both nodes down also outlasts
/// every lease, and proves nothing about the disk of the node that boots a
/// few seconds later.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Silence {
    pub since_ms: u64,
    pub asked_ms: u64,
    /// What the bucket last said about it, and when that last changed.
    pub sign: Option<LifeSign>,
    pub alive_ms: Option<u64>,
    /// It is given up after this long. `None` while it is known to be up.
    pub left_ms: Option<u64>,
    /// It answers, but not with its rows.
    pub error: Option<String>,
}

impl Silence {
    fn asked_in_vain(&mut self, sign: LifeSign, now: Now, timing: &Timing) {
        if now.mono_ms.saturating_sub(self.asked_ms) > timing.ask_gap_ms {
            self.since_ms = now.mono_ms;
        }
        self.asked_ms = now.mono_ms;
        self.error = None;
        // A node that changed its sign since the last look is up, whether
        // this one reaches it or not.
        if self.sign.replace(sign).is_some_and(|before| before != sign) {
            self.since_ms = now.mono_ms;
            self.alive_ms = Some(now.mono_ms);
        }
        // One heartbeat may get lost.
        let alive = self
            .alive_ms
            .is_some_and(|seen| now.mono_ms.saturating_sub(seen) < 3 * timing.heartbeat_ms);
        let silent_ms = now.writes.proven_ms(self.since_ms);
        self.left_ms = (!alive).then(|| timing.grace_ms.saturating_sub(silent_ms));
    }

    fn given_up(&self) -> bool {
        self.left_ms == Some(0)
    }
}

/// Another node's claim, and since when this node sees it stand still. A
/// claimant that is at work changes it with every heartbeat.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Claim {
    pub claimant: NodeId,
    pub claimed_ms: u64,
    pub since_ms: u64,
}

/// What came back from one member, or did not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// Its fragment is sealed and complete.
    Complete,
    /// Complete as well, but a row is damaged and nobody else handed out a
    /// sound copy. That is enough only if nobody else can still have one.
    Damaged,
    /// All that it has, and that is not a complete fragment: nothing more
    /// will come from it.
    Rest,
    /// It is up, and could not hand out its rows this time.
    Refused(String),
    /// No answer, and the sign of life the bucket shows of it.
    Silent(LifeSign),
    /// This node could not even look where the member is.
    Unread,
}

/// The dead session's record as the bucket has it now.
#[derive(Clone, Copy, Debug)]
pub struct Found<'a> {
    pub record: &'a LogRecord,
    /// The session cannot go on: its lease is provably over
    /// ([`crate::lease_life`]), or its process is known to be gone.
    pub over: bool,
    pub fleet_acks: bool,
}

#[derive(Clone, Debug)]
pub enum Event<'a> {
    /// The answer to [`Step::Read`]. `None`: the session has no log.
    Record(Option<Found<'a>>),
    /// The answer to [`Step::Write`]. `false`: the record had moved.
    Wrote(bool),
    /// The answer to [`Step::Ask`], one for every member.
    Answers(Vec<(NodeId, Answer)>),
    /// [`Step::BringIn`] is durable in the bucket.
    BroughtIn,
    /// Some time after [`Step::Wait`].
    Waited,
    /// The bucket failed the last step, or a heartbeat during it. It may take
    /// nothing at all for a while.
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Step {
    Read,
    /// Replace the record that was read last, if it did not move.
    Write(LogRecord),
    /// Seal the fragment of every member and fetch it. A node that is a
    /// member itself reads its own disk.
    Ask,
    /// Upload everything the members gave, and the bundles. With `loss`, first
    /// write down that acknowledged rows may be missing.
    BringIn {
        loss: bool,
    },
    /// Look again later: behind the claim of this node, or for a member.
    Wait(Option<NodeId>),
    /// The bucket is complete.
    Done,
    Stop(Stop),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stop {
    /// The session may still be running. The caller has to look again.
    LeaseLive,
    AnotherIsOnIt,
    /// A member may still hold rows.
    Undecided,
    /// This node looked dead to another one, which now has the claim.
    TakenOver,
    LostEveryRace,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Phase {
    Look,
    /// Writing the claim, and then asking.
    Claim,
    Ask,
    /// Giving the claim back: reading, then writing.
    Release,
    Released,
    Wait,
    /// Decided without a claim, and now taking it: reading, then writing.
    Decided {
        loss: bool,
    },
    Take {
        loss: bool,
    },
    BringIn,
    /// Sealing the log: reading, then writing.
    Seal,
    Sealing,
}

/// How often one attempt starts over because the record moved.
const RACES: u8 = 5;

/// One node's recovery of one dead session. Keep it between attempts: it
/// remembers how long the members have been silent.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Recovery {
    pub node: NodeId,
    pub timing: Timing,
    pub mode: Mode,
    pub phase: Phase,
    /// This node has the claim, as far as it knows.
    pub held: bool,
    /// This attempt fenced the log itself, so nobody uploaded any of it yet.
    pub fresh: bool,
    /// Without a complete fragment, acknowledged rows can be missing.
    pub needs_copy: bool,
    pub beat_ms: u64,
    pub races: u8,
    pub silent: BTreeMap<NodeId, Silence>,
    pub claim: Option<Claim>,
}

impl Recovery {
    pub fn new(node: NodeId, timing: Timing) -> Self {
        Self {
            node,
            timing,
            mode: Mode::Sweep,
            phase: Phase::Look,
            held: false,
            fresh: false,
            needs_copy: false,
            beat_ms: 0,
            races: 0,
            silent: BTreeMap::new(),
            claim: None,
        }
    }

    /// A new attempt, also after one that was cut off anywhere.
    pub fn begin(&mut self, mode: Mode) -> Step {
        self.mode = mode;
        self.races = 0;
        self.look()
    }

    pub fn step(&mut self, event: Event<'_>, now: Now) -> Step {
        match (self.phase, event) {
            (Phase::Look, Event::Record(found)) => self.looked(found, now),
            (Phase::Claim, Event::Wrote(true)) => {
                self.claimed(now);
                self.ask()
            }
            (Phase::Ask, Event::Answers(answers)) => self.answered(answers, now),
            (Phase::Release, Event::Record(found)) => {
                match found.and_then(|it| log_tier::release_recovery(it.record, &self.node)) {
                    Some(released) => self.write(Phase::Released, released, now),
                    None => {
                        self.held = false;
                        self.pause()
                    }
                }
            }
            (Phase::Released, Event::Wrote(true)) => {
                self.held = false;
                self.pause()
            }
            (Phase::Wait, Event::Waited) => self.look(),
            // A boot stays and tries again, so that its sign of life is there
            // as soon as the bucket takes it.
            (_, Event::Failed) => {
                self.beat_ms = 0;
                self.pause()
            }
            (Phase::Decided { loss }, Event::Record(found)) => {
                match found.and_then(|it| self.take_over(it.record, now)) {
                    Some(taken) => self.write(Phase::Take { loss }, taken, now),
                    None => self.raced(),
                }
            }
            (Phase::Take { loss }, Event::Wrote(true)) => {
                self.claimed(now);
                self.bring_in(loss)
            }
            (Phase::BringIn, Event::BroughtIn) => self.read(Phase::Seal),
            (Phase::Seal, Event::Record(None)) => Step::Done,
            (Phase::Seal, Event::Record(Some(it))) if it.record.state == LogState::Sealed => {
                Step::Done
            }
            (Phase::Seal, Event::Record(Some(it))) => {
                if !log_tier::recovery_claimed_by(it.record, &self.node) {
                    return Step::Stop(Stop::TakenOver);
                }
                match log_tier::finish_recovery(it.record, it.record.tiered) {
                    Some(sealed) => self.write(Phase::Sealing, sealed, now),
                    None => self.raced(),
                }
            }
            (Phase::Sealing, Event::Wrote(true)) => Step::Done,
            // The record moved, but what this node knows still holds: look
            // at it again, without gathering again.
            (Phase::Sealing, Event::Wrote(false)) if self.races + 1 < RACES => {
                self.races += 1;
                self.read(Phase::Seal)
            }
            (Phase::Released, Event::Wrote(false)) if self.races + 1 < RACES => {
                self.races += 1;
                self.read(Phase::Release)
            }
            // A lost write, or an event that does not belong here.
            _ => self.raced(),
        }
    }

    /// Whether [`Self::beat`] has something to say. The claimant beats, and the
    /// node whose own log this is, also while another node has the claim.
    pub fn beat_due(&self, now: Now) -> bool {
        (self.held || self.mode == Mode::Boot)
            && now.mono_ms.saturating_sub(self.beat_ms) >= self.timing.heartbeat_ms
    }

    /// The heartbeat to write over the record that was just read. An error
    /// means that another node took the claim over because this one looked
    /// dead: stop. A node that boots says all the same that it is up, and
    /// sees the other claim at its next look.
    pub fn beat(&mut self, record: &LogRecord, now: Now) -> Result<LogRecord, Stop> {
        let refreshed = self
            .held
            .then(|| log_tier::refresh_recovery(record, &self.node, now.wall_ms))
            .flatten();
        self.held = refreshed.is_some();
        if !self.held && self.mode != Mode::Boot {
            return Err(Stop::TakenOver);
        }
        self.beat_ms = now.mono_ms;
        Ok(self.signed(refreshed.unwrap_or_else(|| record.clone()), now))
    }

    fn look(&mut self) -> Step {
        self.held = false;
        self.fresh = false;
        self.read(Phase::Look)
    }

    fn looked(&mut self, found: Option<Found<'_>>, now: Now) -> Step {
        let Some(found) = found else {
            return Step::Done;
        };
        let record = found.record;
        self.needs_copy = log_tier::may_declare_bounded_loss(record, found.fleet_acks);
        match record.state {
            LogState::Sealed => Step::Done,
            // Judged on the record that is being fenced: the owner can have
            // come back since the caller looked.
            _ if !found.over => Step::Stop(Stop::LeaseLive),
            LogState::Open => {
                self.fresh = true;
                match log_tier::start_recovery(record, &self.node, now.wall_ms) {
                    Some(claimed) => self.write(Phase::Claim, claimed, now),
                    None => self.raced(),
                }
            }
            LogState::Recovering if log_tier::recovery_claimed_by(record, &self.node) => {
                self.held = true;
                self.ask()
            }
            // Whoever fenced it found no copy. Asking needs no claim.
            LogState::Recovering if log_tier::recovery_unclaimed(record) => self.ask(),
            LogState::Recovering => {
                if let Some(taken) = self.take_over(record, now) {
                    return self.write(Phase::Claim, taken, now);
                }
                // The claimant is at work, so it is up, reachable or not.
                let claimant = record.claimant.clone();
                if let Some(claimant) = &claimant {
                    self.silent.remove(claimant);
                }
                if self.mode == Mode::Sweep {
                    return Step::Stop(Stop::AnotherIsOnIt);
                }
                self.races = 0;
                self.phase = Phase::Wait;
                Step::Wait(claimant)
            }
        }
    }

    /// Take the claim, unless another node is at work under it.
    fn take_over(&mut self, record: &LogRecord, now: Now) -> Option<LogRecord> {
        // A release without heartbeats wrote no time: never wait for it.
        if let (Some(claimant), Some(claimed_ms)) = (&record.claimant, record.claimed_ms) {
            let claim = (self.claim.take())
                .filter(|claim| claim.claimant == *claimant && claim.claimed_ms == claimed_ms)
                .unwrap_or_else(|| Claim {
                    claimant: claimant.clone(),
                    claimed_ms,
                    since_ms: now.mono_ms,
                });
            let still_ms = now.mono_ms.saturating_sub(claim.since_ms);
            self.claim = Some(claim);
            if still_ms < self.timing.claim_ttl_ms {
                return None;
            }
        }
        log_tier::take_over_recovery(record, &self.node, now.wall_ms)
    }

    fn answered(&mut self, answers: Vec<(NodeId, Answer)>, now: Now) -> Step {
        let mut complete = false;
        let mut damaged = false;
        let mut undecided = false;
        for (member, answer) in answers {
            match answer {
                Answer::Complete => {
                    complete = true;
                    self.silent.remove(&member);
                }
                Answer::Damaged => {
                    damaged = true;
                    self.silent.remove(&member);
                }
                Answer::Rest => {
                    self.silent.remove(&member);
                }
                Answer::Refused(error) => {
                    undecided = true;
                    let up = Silence {
                        since_ms: now.mono_ms,
                        asked_ms: now.mono_ms,
                        error: Some(error),
                        ..Silence::default()
                    };
                    self.silent.insert(member, up);
                }
                Answer::Silent(sign) => {
                    let silence = self.silent.entry(member).or_insert_with(|| Silence {
                        since_ms: now.mono_ms,
                        asked_ms: now.mono_ms,
                        ..Silence::default()
                    });
                    silence.asked_in_vain(sign, now, &self.timing);
                    undecided |= !silence.given_up();
                }
                Answer::Unread => undecided = true,
            }
        }
        let loss = self.needs_copy && !complete && (undecided || !damaged);
        match (loss && undecided, self.held) {
            // Nothing to bring in yet. Holding the claim now would keep out a
            // node that has a copy, even one that boots itself and that this
            // one does not reach.
            (true, true) => self.read(Phase::Release),
            (true, false) => self.pause(),
            (false, true) => self.bring_in(loss),
            (false, false) => self.read(Phase::Decided { loss }),
        }
    }

    fn pause(&mut self) -> Step {
        if self.mode != Mode::Boot {
            return Step::Stop(Stop::Undecided);
        }
        self.races = 0;
        self.phase = Phase::Wait;
        Step::Wait(None)
    }

    fn raced(&mut self) -> Step {
        self.races += 1;
        if self.races < RACES {
            self.look()
        } else {
            Step::Stop(Stop::LostEveryRace)
        }
    }

    fn claimed(&mut self, now: Now) {
        self.held = true;
        self.beat_ms = now.mono_ms;
    }

    fn ask(&mut self) -> Step {
        self.phase = Phase::Ask;
        Step::Ask
    }

    fn bring_in(&mut self, loss: bool) -> Step {
        self.phase = Phase::BringIn;
        Step::BringIn { loss }
    }

    fn read(&mut self, phase: Phase) -> Step {
        self.phase = phase;
        Step::Read
    }

    fn write(&mut self, phase: Phase, record: LogRecord, now: Now) -> Step {
        self.phase = phase;
        Step::Write(self.signed(record, now))
    }

    fn signed(&self, record: LogRecord, now: Now) -> LogRecord {
        if self.mode == Mode::Boot {
            log_tier::show_owner_up(&record, now.wall_ms)
        } else {
            record
        }
    }
}
