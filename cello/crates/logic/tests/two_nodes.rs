// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
//! Two nodes share a bucket, and whatever happens to them, no confirmed write
//! is lost and no answer is older than what somebody was told before.
//!
//! Both nodes decide with the real core. The dice pick what happens next:
//! requests, writes, alarms, sockets, restarts, new generations, evictions, a
//! drain with its handoff, a crash, a process that stands still past its lease,
//! and which outstanding effect acts now and when its answer arrives. Around
//! the cores stand a bucket, and followers that hold what a node confirmed
//! before the bucket had it.

use cello_logic::{
    on_event_at, pressure, wake::AlarmSnapshot, AdoptedCell, CasGuard, CasOutcome, Channel, Config,
    Effect, Event, Failure, LeaseCasOutcome, NodeLeaseRecord, NodeLeaseSpec, OwnerRecord,
    OwnershipOnEvict, ProofSource, RestoreOutcome, RestoredAlarm, Route, State, StopCause, Timer,
    WebSocketKind, Written,
};
use proptest::prelude::*;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const WALL_MS: u64 = 1_800_000_000_000;
const CELLS: [&str; 3] = ["a", "b", "c"];
const NODES: [&str; 2] = ["n0", "n1"];
const LEASE_MS: u64 = 10_000;
const GAP_MS: u64 = 500;

#[derive(Clone, Debug)]
enum Step {
    /// A node that is not there starts first.
    Request(usize, usize),
    /// An open request writes, and the first time it also answers.
    Write(usize, usize),
    Read(usize, usize),
    Finish(usize, usize),
    /// An open request sets the alarm, this far ahead. Its wake entry takes
    /// that long to reach the bucket.
    Alarm(usize, usize, u64, u64),
    Socket(usize, usize, WebSocketKind),
    SocketCloses(usize, usize),
    Message(usize, usize),
    Restart(usize, usize, bool),
    Generation(usize),
    Evict(usize, usize),
    /// An eviction that has its proof, and then the stop does not work out.
    EvictInVain(usize, usize),
    Rebalance(usize),
    Drain(usize),
    /// A drain that finds the cell between two isolates.
    DrainBetween(usize, usize),
    Crash(usize),
    /// The process stands still, or goes on.
    Stall(usize),
    /// The bucket takes no renewal from this node, or takes them again.
    Cut(usize),
    /// While a node stands still, the other one is asked for its cell. Then the
    /// node goes on, and is asked first.
    Nap(usize, usize, u64),
    Time(u64),
    /// From now on, isolates let go this way.
    Closes(Closing),
    /// One outstanding effect acts, and its answer arrives now or later.
    Act(usize, usize, How),
    /// The next few act and answer in order.
    Go(usize, usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum How {
    Answers,
    AnswersLater,
    Fails,
    /// The bucket proves the write, not the followers.
    Bucket,
}

/// How an isolate lets a cell go.
#[derive(Clone, Copy, Debug, Default)]
struct Closing {
    /// A cursor that nobody read to its end commits its row only now.
    writes: bool,
    /// Nobody can say how far it wrote.
    unseen: bool,
    /// What does not work out was called off, and did not fail.
    cancelled: bool,
}

fn step() -> impl Strategy<Value = Step> {
    let node = || 0..NODES.len();
    let cell = || 0..CELLS.len();
    let many = any::<usize>;
    let kind = prop_oneof![
        Just(WebSocketKind::Hibernatable),
        Just(WebSocketKind::Regular),
        Just(WebSocketKind::Outbound),
    ];
    let how = prop_oneof![
        6 => Just(How::Answers),
        2 => Just(How::AnswersLater),
        2 => Just(How::Bucket),
        1 => Just(How::Fails),
    ];
    prop_oneof![
        8 => (node(), cell()).prop_map(|(n, cell)| Step::Request(n, cell)),
        8 => (node(), many()).prop_map(|(n, i)| Step::Write(n, i)),
        2 => (node(), many()).prop_map(|(n, i)| Step::Read(n, i)),
        6 => (node(), many()).prop_map(|(n, i)| Step::Finish(n, i)),
        4 => (node(), many(), prop_oneof![0..20_000_u64, Just(50_000_000)], prop_oneof![Just(0), 0..4_000_u64, 0..20_000_u64]).prop_map(|(n, i, ms, takes)| Step::Alarm(n, i, ms, takes)),
        2 => (node(), many(), kind).prop_map(|(n, i, kind)| Step::Socket(n, i, kind)),
        1 => (node(), many()).prop_map(|(n, i)| Step::SocketCloses(n, i)),
        1 => (node(), many()).prop_map(|(n, i)| Step::Message(n, i)),
        3 => (node(), cell(), any::<bool>()).prop_map(|(n, cell, now)| Step::Restart(n, cell, now)),
        2 => node().prop_map(Step::Generation),
        2 => (node(), cell()).prop_map(|(n, cell)| Step::Evict(n, cell)),
        2 => (node(), cell()).prop_map(|(n, cell)| Step::EvictInVain(n, cell)),
        1 => node().prop_map(Step::Rebalance),
        2 => node().prop_map(Step::Drain),
        1 => (node(), cell()).prop_map(|(n, cell)| Step::DrainBetween(n, cell)),
        1 => node().prop_map(Step::Crash),
        1 => node().prop_map(Step::Stall),
        1 => node().prop_map(Step::Cut),
        2 => (node(), cell(), 0..25_000_u64).prop_map(|(n, cell, ms)| Step::Nap(n, cell, ms)),
        3 => prop_oneof![0..200_u64, 0..3_000_u64, 0..40_000_u64].prop_map(Step::Time),
        3 => (any::<bool>(), any::<bool>(), any::<bool>()).prop_map(|(writes, unseen, cancelled)| Step::Closes(Closing { writes, unseen, cancelled })),
        40 => (node(), many(), how).prop_map(|(n, i, how)| Step::Act(n, i, how)),
        12 => (node(), 1..12_usize).prop_map(|(n, count)| Step::Go(n, count)),
    ]
}

/// One committed write. Its place in the list is its position.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Row {
    id: u64,
    /// The alarm, if this write changed it.
    alarm: Option<Option<u64>>,
}
type Rows = Vec<Row>;

fn ids(rows: &[Row]) -> BTreeSet<u64> {
    rows.iter().map(|row| row.id).collect()
}

/// What a node holds open of a cell.
#[derive(Clone, Debug)]
struct Open {
    epoch: u64,
    rows: Rows,
    /// How many there were when the isolate began. A read names only what came
    /// since.
    began: usize,
    /// An isolate has it.
    runs: bool,
}

#[derive(Clone, Debug)]
struct Running {
    request: u64,
    cell: String,
    /// The core let it in.
    serves: bool,
    answered: bool,
    /// What somebody had been told of this cell when the request came in.
    told: BTreeSet<u64>,
}

/// An answer that waits until the core lets it out, and what it reveals.
#[derive(Clone, Debug)]
struct Held {
    cell: String,
    epoch: u64,
    shows: BTreeSet<u64>,
    told: BTreeSet<u64>,
}

#[derive(Clone, Debug)]
enum Flight {
    /// Not carried out yet, with the writes that its cell had then.
    Effect(Effect, usize),
    Answer(Event),
    /// The store has the wake entry of this cell's alarm.
    Covered(String),
}

/// A lease in the bucket, and whether the log of that session is sealed.
#[derive(Clone, Debug)]
struct Lease {
    record: NodeLeaseRecord,
    sealed: bool,
}

struct Node {
    core: State,
    session: u64,
    stalled: bool,
    /// Its lease does not reach the bucket, and everything else does.
    cut: bool,
    timers: Vec<(Timer, u64)>,
    /// When the wake entry of a cell reaches the bucket.
    entries: BTreeMap<String, u64>,
    flights: Vec<Flight>,
    open: BTreeMap<String, Open>,
    running: Vec<Running>,
    held: BTreeMap<u64, Held>,
    sockets: BTreeMap<u64, (String, WebSocketKind)>,
    generation: u64,
    draining: bool,
}

#[derive(Default)]
struct World {
    /// How many cells a node holds, and how many may leave it or start at once.
    max_resident: usize,
    max_releases: usize,
    max_activations: usize,
    /// In which order everything that is left settles. Zero is the old order.
    order: u64,
    now_ms: u64,
    nodes: [Option<Node>; 2],
    sessions: u64,
    next: u64,
    leases: [Option<Lease>; 2],
    owners: BTreeMap<String, OwnerRecord>,
    /// What lies under each epoch of a cell.
    bucket: BTreeMap<String, BTreeMap<u64, Rows>>,
    /// What the followers hold of each session.
    logs: BTreeMap<u64, BTreeMap<(String, u64), Rows>>,
    /// What somebody was told of each cell.
    told: BTreeMap<String, BTreeSet<u64>>,
    /// The newest epoch that was opened anywhere, and what it began with.
    newest: BTreeMap<String, (u64, BTreeSet<u64>)>,
    /// Requests that ask a node to take a cell over from another one.
    handoffs: BTreeSet<u64>,
    closing: Closing,
}

impl World {
    fn id(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    /// Each process counts from its own start.
    fn mono(&self, n: usize) -> u64 {
        self.now_ms + 1_000 + 70_000 * n as u64
    }

    fn config(&self) -> Config {
        Config {
            max_resident: self.max_resident,
            max_activations: self.max_activations,
            max_evictions: 2,
            max_releases: self.max_releases,
            max_outbound_websockets: 32,
            ownership_on_evict: OwnershipOnEvict::Release,
            require_node_lease: true,
            peer_protocol: 1,
            operation_deadline_ms: Some(15_000),
            owner_log_recovery_backoff_ms: 1_000,
            owner_log_recovery_attempts: 240,
            alarm_resident_ms: 5_000,
            idle_isolate_ms: Some(10_000),
            idle_evict_ms: Some(60_000),
            resume_dormant_local: false,
            pressure: pressure::PressureConfig::from_limits(None, Some(0)),
        }
    }

    /// A process starts: it brings in what the last one under its name left.
    fn start(&mut self, n: usize) {
        if let Some(lease) = self.leases[n].clone() {
            self.recover(n, lease.record.clock.id);
        }
        self.sessions += 1;
        let session = self.sessions;
        self.nodes[n] = Some(Node {
            core: State::new(NODES[n], self.config()),
            session,
            stalled: false,
            cut: false,
            timers: Vec::new(),
            entries: BTreeMap::new(),
            flights: Vec::new(),
            open: BTreeMap::new(),
            running: Vec::new(),
            held: BTreeMap::new(),
            sockets: BTreeMap::new(),
            generation: 0,
            draining: false,
        });
        let (now_ms, now_mono_ms) = (WALL_MS + self.now_ms, self.mono(n));
        let spec = NodeLeaseSpec {
            addr: NODES[n].into(),
            peer_protocol: 1,
            generation: session.to_string(),
            resume_generation: None,
            ttl_ms: LEASE_MS,
            gap_ms: GAP_MS,
            clock_id: session,
        };
        self.send(
            n,
            Event::StartNodeLease {
                now_ms,
                now_mono_ms,
                spec,
            },
        );
    }

    fn node(&mut self, n: usize) -> &mut Node {
        self.nodes[n].as_mut().expect("a running node")
    }

    fn awake(&self, n: usize) -> bool {
        self.nodes[n].as_ref().is_some_and(|node| !node.stalled)
    }

    fn upload(&mut self, cell: &str, epoch: u64, rows: &[Row]) {
        let there = self.bucket.entry(cell.into()).or_default();
        let there = there.entry(epoch).or_default();
        if rows.len() > there.len() {
            *there = rows.to_vec();
        }
    }

    /// Seal the log of a session whose lease is over, and bring in what its
    /// followers hold.
    fn recover(&mut self, n: usize, session: u64) {
        for ((cell, epoch), rows) in self.logs.remove(&session).unwrap_or_default() {
            self.upload(&cell, epoch, &rows);
        }
        if let Some(lease) = self.leases[n].as_mut() {
            if lease.record.clock.id == session {
                lease.sealed = true;
                lease.record.log_state = Some(cello_logic::log_tier::LogState::Sealed);
                lease.record.etag = format!("{}s", lease.record.etag);
            }
        }
    }

    /// Hand the node an event, and carry out at once what takes no time.
    fn send(&mut self, n: usize, event: Event) {
        let mut events = VecDeque::from([event]);
        while let Some(event) = events.pop_front() {
            let (now_ms, now_mono_ms) = (WALL_MS + self.now_ms, self.mono(n));
            let Some(node) = self.nodes[n].as_mut() else {
                return;
            };
            let effects = on_event_at(&mut node.core, now_ms, now_mono_ms, event);
            node.core.validate().expect("state invariant");
            for effect in effects {
                if matches!(effect, Effect::Halt { .. }) {
                    self.nodes[n] = None;
                    return;
                }
                self.take(n, effect, &mut events);
            }
        }
    }

    fn take(&mut self, n: usize, effect: Effect, events: &mut VecDeque<Event>) {
        let now_ms = WALL_MS + self.now_ms;
        let now_mono_ms = self.mono(n);
        match effect {
            Effect::ScheduleTimer { timer, at_mono_ms } => {
                let node = self.node(n);
                if matches!(
                    timer,
                    Timer::NodeLeaseRenew { .. } | Timer::NodeLeaseFence { .. }
                ) {
                    let kind = std::mem::discriminant(&timer);
                    node.timers
                        .retain(|(there, _)| std::mem::discriminant(there) != kind);
                }
                node.timers.push((timer, at_mono_ms));
            }
            // Only a process that stands still misses its renewal.
            Effect::ReadSelfNodeLease { op, .. } => events.push_back(Event::SelfNodeLeaseRead {
                op,
                now_ms,
                now_mono_ms,
                result: Ok(self.leases[n].as_ref().map(|lease| lease.record.clone())),
            }),
            Effect::CasNodeLease { op, .. } if self.node(n).cut => {
                events.push_back(Event::NodeLeaseCasCompleted {
                    op,
                    now_mono_ms,
                    result: Err(Failure::Definite),
                    stamped_log_state: None,
                });
            }
            Effect::CasNodeLease {
                op,
                guard,
                mut record,
                ..
            } => {
                let there = self.leases[n].as_ref().map(|lease| &lease.record.etag);
                let fits = fits(&guard, there);
                let etag = self.id().to_string();
                if fits {
                    record.log_state = Some(cello_logic::log_tier::LogState::Open);
                    record.etag = etag.clone();
                    self.leases[n] = Some(Lease {
                        record,
                        sealed: false,
                    });
                }
                events.push_back(Event::NodeLeaseCasCompleted {
                    op,
                    now_mono_ms,
                    result: Ok(if fits {
                        LeaseCasOutcome::Applied { etag }
                    } else {
                        LeaseCasOutcome::Rejected
                    }),
                    stamped_log_state: Some(cello_logic::log_tier::LogState::Open),
                });
            }
            Effect::ReadLocalCells => events.push_back(Event::LocalCellsRead {
                result: Ok(Vec::new()),
            }),
            Effect::Complete { request, result } => {
                let handoff = self.handoffs.remove(&request);
                let node = self.node(n);
                let Some(at) = node.running.iter().position(|one| one.request == request) else {
                    assert!(handoff, "an answer nobody waits for");
                    if result == Ok(Route::Local) {
                        events.push_back(Event::ActivityFinished { request });
                    }
                    return;
                };
                if result != Ok(Route::Local) {
                    node.running.remove(at);
                    return;
                }
                let cell = &node.running[at].cell;
                assert!(node.open.contains_key(cell), "{cell} serves without data");
                node.running[at].serves = true;
            }
            Effect::Release {
                request, result, ..
            } => {
                let Some(held) = self.node(n).held.remove(&request) else {
                    return;
                };
                if result.is_ok() {
                    self.leaves(held);
                }
            }
            Effect::CancelCellActivity {
                cell,
                websockets,
                requests,
                ..
            } => {
                let node = self.node(n);
                node.running.retain(|one| !requests.contains(&one.request));
                let ended = requests.into_iter();
                let ended = ended.map(|request| Event::ActivityFinished { request });
                node.flights.extend(ended.map(Flight::Answer));
                node.flights.push(Flight::Covered(cell.clone()));
                for websocket in websockets {
                    self.node(n).sockets.remove(&websocket);
                    events.push_back(Event::WebSocketClosed {
                        cell: cell.clone(),
                        websocket,
                    });
                }
            }
            Effect::CloseWebSocket { websocket, .. } => {
                self.node(n).sockets.remove(&websocket);
            }
            Effect::StopRuntime {
                ref cell, cause, ..
            } => {
                let node = self.node(n);
                if matches!(
                    cause,
                    StopCause::Evict { .. } | StopCause::Park | StopCause::Swap
                ) {
                    let busy = node
                        .running
                        .iter()
                        .find(|one| one.cell == *cell && one.serves);
                    assert!(busy.is_none(), "{cause:?} cuts a request: {busy:?}");
                    let socket = (node.sockets.values())
                        .find(|(on, kind)| on == cell && *kind != WebSocketKind::Hibernatable);
                    assert!(socket.is_none(), "{cause:?} cuts a socket: {socket:?}");
                }
                node.running.retain(|one| one.cell != *cell || !one.serves);
                node.sockets.retain(|_, (on, kind)| {
                    on != cell || cause == StopCause::Swap && *kind == WebSocketKind::Hibernatable
                });
                node.flights.push(Flight::Effect(effect, 0));
            }
            Effect::ReleaseOwner { ref cell, .. } => {
                assert!(
                    !self.node(n).open.contains_key(cell),
                    "{cell} goes to a successor while its data is open"
                );
                self.node(n).flights.push(Flight::Effect(effect, 0));
            }
            Effect::ReconcileWakeEntry { .. }
            | Effect::EvictionAdmission { .. }
            | Effect::EvictionFinished { .. }
            | Effect::AbandonEvictionStop { .. }
            | Effect::CompleteWorker { .. } => {}
            effect => {
                let node = self.node(n);
                let made = match &effect {
                    Effect::EnsureDurable { cell, .. } | Effect::AwaitDurable { cell, .. } => {
                        node.open.get(cell).map_or(0, |open| open.rows.len())
                    }
                    _ => 0,
                };
                node.flights.push(Flight::Effect(effect, made));
            }
        }
    }

    /// An answer leaves the node. What it shows counts from now on.
    fn leaves(&mut self, held: Held) {
        let Held {
            cell,
            epoch,
            shows,
            told,
        } = held;
        assert!(
            shows.is_superset(&told),
            "an answer for {cell} is older than what somebody was told before"
        );
        if let Some((newest, began)) = self.newest.get(&cell) {
            assert!(
                *newest <= epoch || began.is_superset(&shows),
                "{cell} confirms in epoch {epoch} what its successor in {newest} lacks"
            );
        }
        self.told.entry(cell).or_default().extend(shows);
    }

    /// The `i`th outstanding effect of a node acts, or its answer arrives.
    fn act(&mut self, n: usize, i: usize, how: How) {
        let Some(node) = self.nodes[n].as_mut() else {
            return;
        };
        if node.flights.is_empty() {
            return;
        }
        let at = i % node.flights.len();
        let (effect, made) = match node.flights.remove(at) {
            waits if node.stalled && !matches!(waits, Flight::Effect(..)) => {
                return node.flights.push(waits);
            }
            Flight::Answer(event) => return self.send(n, event),
            Flight::Covered(cell) => {
                if node.entries.get(&cell).is_some_and(|at| *at > self.now_ms) {
                    return node.flights.push(Flight::Covered(cell));
                }
                return self.observe_alarm(n, cell, true);
            }
            Flight::Effect(effect, made) => (effect, made),
        };
        let Some(event) = self.carry_out(n, effect.clone(), made, how) else {
            // It goes on trying.
            if let Some(node) = self.nodes[n].as_mut() {
                node.flights.push(Flight::Effect(effect, made));
            }
            return;
        };
        if self.awake(n) && how != How::AnswersLater {
            self.send(n, event);
        } else {
            self.node(n).flights.push(Flight::Answer(event));
        }
    }

    /// The isolate that has the cell closes its database, and says what it left.
    fn closes(&mut self, n: usize, cell: &str) -> Written {
        let (id, closing) = (self.id(), self.closing);
        let open = self.node(n).open.get_mut(cell);
        let Some(open) = open.filter(|open| open.runs) else {
            return Written::Unknown;
        };
        open.runs = false;
        if closing.writes {
            open.rows.push(Row { id, alarm: None });
        }
        match open.rows.len() {
            _ if closing.unseen => Written::Unknown,
            rows if rows > open.began => Written::UpTo(rows as u64),
            _ => Written::Nothing,
        }
    }

    fn carry_out(&mut self, n: usize, effect: Effect, made: usize, how: How) -> Option<Event> {
        let now_ms = WALL_MS + self.now_ms;
        let good = how != How::Fails;
        let outcome = if good {
            Ok(())
        } else {
            Err(Failure::Ambiguous)
        };
        let session = self.node(n).session;
        Some(match effect {
            Effect::ReadCapacityPeers { op, .. } => Event::CapacityPeersRead {
                op,
                now_ms,
                result: Ok(Vec::new()),
            },
            Effect::ReadOwner { op, cell } => Event::OwnerRead {
                op,
                now_ms,
                result: Ok(self.owners.get(&cell).cloned()),
            },
            Effect::ReadNodeLease { op, owner, .. } => {
                let m = NODES.iter().position(|name| *name == owner).unwrap();
                Event::NodeLeaseRead {
                    op,
                    now_ms,
                    result: Ok(self.leases[m].as_ref().map(|lease| lease.record.clone())),
                }
            }
            // A seal needs no consent. Too early, and it takes writes away from
            // a node that still answers.
            Effect::RecoverNodeLog { op, owner, .. } => {
                let m = NODES.iter().position(|name| *name == owner).unwrap();
                if let Some(lease) = self.leases[m].clone().filter(|_| good) {
                    self.recover(m, lease.record.clock.id);
                }
                Event::NodeLogRecovered {
                    op,
                    result: outcome,
                }
            }
            Effect::CasOwner {
                op,
                cell,
                guard,
                epoch,
                ..
            } => {
                let fits = fits(&guard, self.owners.get(&cell).map(|record| &record.etag));
                if fits {
                    let etag = self.id().to_string();
                    let node = Some(NODES[n].to_string());
                    self.owners.insert(cell, OwnerRecord { node, epoch, etag });
                }
                Event::OwnerCasCompleted {
                    op,
                    // A lost answer: the write may have happened.
                    result: outcome.map(|()| {
                        if fits {
                            CasOutcome::Applied
                        } else {
                            CasOutcome::Rejected
                        }
                    }),
                }
            }
            Effect::ReleaseOwner { op, cell, epoch } => {
                let fits = self.owners.get(&cell).is_some_and(|record| {
                    record.node.as_deref() == Some(NODES[n]) && record.epoch == epoch
                });
                if fits {
                    let etag = self.id().to_string();
                    self.owners.insert(
                        cell,
                        OwnerRecord {
                            node: None,
                            epoch,
                            etag,
                        },
                    );
                }
                Event::OwnerReleased {
                    op,
                    result: Ok(if fits {
                        CasOutcome::Applied
                    } else {
                        CasOutcome::Rejected
                    }),
                }
            }
            Effect::AdoptReleased {
                op,
                cell,
                released_epoch,
                rebalance,
            } => {
                let m = 1 - n;
                if good && self.awake(m) {
                    let owned = |world: &Self| {
                        let node = world.nodes[m].as_ref()?;
                        let epoch = node.core.accepted_epoch(&cell)?;
                        (epoch > released_epoch).then_some(epoch)
                    };
                    if let Some(epoch) = owned(self) {
                        return Some(Event::SuccessorAdopted {
                            op,
                            result: Ok(AdoptedCell {
                                node: NODES[m].into(),
                                addr: NODES[m].into(),
                                epoch,
                                peer_protocol: 1,
                            }),
                        });
                    }
                    let request = self.id();
                    self.handoffs.insert(request);
                    let now_mono_ms = self.mono(m);
                    self.send(
                        m,
                        Event::HandoffRequestAt {
                            request,
                            cell,
                            now_ms,
                            now_mono_ms,
                        },
                    );
                    return None;
                }
                // A drain asks until the process ends, a balancing move gives up.
                if !rebalance {
                    return None;
                }
                Event::SuccessorAdopted {
                    op,
                    result: Err(Failure::Definite),
                }
            }
            Effect::Restore { op, cell, spec } => {
                let there = self.bucket.entry(cell.clone()).or_default();
                let rows = there.range(..=spec.epoch).next_back();
                let rows = rows.map_or_else(Vec::new, |(_, rows)| rows.clone());
                let has = ids(&rows);
                assert!(!spec.fresh || rows.is_empty(), "{cell} is not fresh");
                let newest = self.newest.entry(cell.clone()).or_default();
                if spec.epoch >= newest.0 {
                    *newest = (spec.epoch, has.clone());
                    let told = self.told.entry(cell.clone()).or_default();
                    assert!(
                        has.is_superset(told),
                        "{cell} opens in epoch {} without confirmed writes",
                        spec.epoch
                    );
                }
                let alarm = rows.iter().rev().find_map(|row| row.alarm).flatten();
                let restored = !rows.is_empty();
                let epoch = spec.epoch;
                self.node(n).open.insert(
                    cell,
                    Open {
                        epoch,
                        began: rows.len(),
                        runs: false,
                        rows,
                    },
                );
                Event::RestoreCompleted {
                    op,
                    result: Ok(RestoreOutcome {
                        restored,
                        alarm: alarm.map(|at_ms| RestoredAlarm {
                            at_ms: at_ms as i64,
                            covered: good,
                        }),
                    }),
                }
            }
            Effect::StartRuntime { op, cell, .. } => {
                if let Some(open) = self.node(n).open.get_mut(&cell) {
                    open.began = open.rows.len();
                    open.runs = good;
                }
                Event::RuntimeStarted {
                    op,
                    isolate: None,
                    generation: self.node(n).core.current_generation(),
                    result: outcome,
                }
            }
            Effect::Publish { op, .. } => Event::Published {
                op,
                result: outcome,
            },
            Effect::EnsureDurable {
                op, cell, epoch, ..
            } => {
                let open = self.node(n).open.get(&cell).cloned();
                let open = open.filter(|open| open.epoch == epoch);
                if let Some(open) = open.filter(|_| good) {
                    self.upload(&cell, epoch, &open.rows[..made]);
                    Event::DurabilityChecked { op, result: Ok(()) }
                } else {
                    Event::DurabilityChecked {
                        op,
                        result: Err(Failure::Ambiguous),
                    }
                }
            }
            Effect::AwaitDurable {
                op,
                cell,
                epoch,
                position,
            } => {
                let open = self.node(n).open.get(&cell).cloned();
                let rows = open
                    .filter(|open| open.epoch == epoch && good)
                    .map(|open| open.rows[..made.max(position as usize)].to_vec());
                let sealed = self.leases[n]
                    .as_ref()
                    .is_none_or(|lease| lease.sealed || lease.record.clock.id != session);
                let source = if how == How::Bucket || sealed {
                    ProofSource::Bucket
                } else {
                    ProofSource::Fleet
                };
                let result = match rows {
                    None => Err(Failure::Ambiguous),
                    Some(rows) => {
                        if source == ProofSource::Bucket {
                            self.upload(&cell, epoch, &rows);
                        } else {
                            let log = self.logs.entry(session).or_default();
                            let there = log.entry((cell, epoch)).or_default();
                            if rows.len() > there.len() {
                                *there = rows;
                            }
                        }
                        Ok(position)
                    }
                };
                Event::DurableReached { op, result, source }
            }
            Effect::VerifyOwnership { op, cell, epoch } => {
                let ours = self.owners.get(&cell).is_some_and(|record| {
                    record.node.as_deref() == Some(NODES[n]) && record.epoch == epoch
                });
                Event::OwnershipVerified {
                    op,
                    result: match (ours, good) {
                        (_, false) => Err(Failure::Ambiguous),
                        (true, _) => Ok(()),
                        _ => Err(Failure::Definite),
                    },
                }
            }
            Effect::StopRuntime {
                op,
                cell,
                epoch,
                cause,
                bounded,
            } => {
                let made = self
                    .node(n)
                    .open
                    .get(&cell)
                    .map_or(0, |open| open.rows.len());
                let written = self.closes(n, &cell);
                if bounded && !good {
                    return Some(if self.closing.cancelled {
                        Event::RuntimeStopCancelled { op, written }
                    } else {
                        Event::RuntimeStopFailed { op, written }
                    });
                }
                let open = self.node(n).open.get(&cell).cloned();
                match cause {
                    // The data stays open for the next isolate. Nothing is proven.
                    StopCause::Swap | StopCause::Park => {
                        return Some(Event::RuntimeStopped { op, written });
                    }
                    // It closes the database on a proof of its own.
                    StopCause::Cleanup => {
                        if let Some(open) = &open {
                            self.upload(&cell, epoch, &open.rows);
                        }
                    }
                    StopCause::Evict { .. } => {
                        let there = self.bucket.get(&cell).and_then(|there| there.get(&epoch));
                        let there = there.map_or(0, Vec::len);
                        let began = self.newest.get(&cell).map_or(0, |(_, began)| began.len());
                        assert!(
                            made <= there || made <= began,
                            "{cell} closes with {made} writes, and the bucket has {there}"
                        );
                        if let Some(open) = &open {
                            self.upload(&cell, epoch, &open.rows);
                        }
                    }
                    // What the followers hold of it goes up before it opens again.
                    StopCause::Reset => {
                        let log = self.logs.get(&session);
                        if let Some(rows) = log.and_then(|log| log.get(&(cell.clone(), epoch))) {
                            let rows = rows.clone();
                            self.upload(&cell, epoch, &rows);
                        }
                    }
                    StopCause::Fence => {}
                }
                self.node(n).open.remove(&cell);
                Event::RuntimeStopped { op, written }
            }
            Effect::FireAlarm {
                op, cell, epoch, ..
            } => {
                let id = self.id();
                let now_mono_ms = self.mono(n);
                let open = self.node(n).open.get_mut(&cell);
                let result = match open.filter(|open| open.epoch == epoch && good) {
                    Some(open) => {
                        open.rows.push(Row {
                            id,
                            alarm: Some(None),
                        });
                        let position = open.rows.len() as u64;
                        Ok((AlarmSnapshot::without_wake(None), true, Some(position)))
                    }
                    None => Err(Failure::Definite),
                };
                Event::AlarmFinished {
                    op,
                    cell,
                    epoch,
                    now_ms,
                    now_mono_ms,
                    result,
                }
            }
            effect => panic!("the test does not know {effect:?}"),
        })
    }

    /// Time passes, and each process that runs hears its timers on the dot.
    fn time(&mut self, ms: u64) {
        let until = self.now_ms + ms;
        loop {
            let due = (0..NODES.len())
                .filter(|n| self.awake(*n))
                .flat_map(|n| {
                    let base = self.mono(n) - self.now_ms;
                    let timers = &self.nodes[n].as_ref().unwrap().timers;
                    let timers = timers.iter().enumerate();
                    timers.map(move |(i, (_, at))| (at.saturating_sub(base), n, i))
                })
                .min();
            let Some((at, n, i)) = due.filter(|(at, _, _)| *at <= until) else {
                break;
            };
            self.now_ms = self.now_ms.max(at);
            let (timer, _) = self.node(n).timers.remove(i);
            let (now_ms, now_mono_ms) = (WALL_MS + self.now_ms, self.mono(n));
            self.send(
                n,
                Event::TimerFired {
                    timer,
                    now_ms,
                    now_mono_ms,
                },
            );
        }
        self.now_ms = until;
        for n in 0..NODES.len() {
            self.look_around(n);
        }
    }

    /// Now and then a node looks at its load, and hears the other one's clock.
    fn look_around(&mut self, n: usize) {
        if !self.awake(n) {
            return;
        }
        let now_mono_ms = self.mono(n);
        let m = 1 - n;
        if self.awake(m) {
            let clock = self.node(m).session;
            let said_ms = self.mono(m);
            self.send(
                n,
                Event::PeerClockHeard {
                    node: NODES[m].into(),
                    clock,
                    said_ms,
                    heard_mono_ms: now_mono_ms,
                },
            );
        }
        self.send(
            n,
            Event::LoadSampled {
                load: pressure::Load {
                    resident_cells: 0,
                    rss_bytes: 0,
                    in_use_bytes: 0,
                    cgroup_working_set_bytes: None,
                    cgroup_current_bytes: None,
                    container_reserved_bytes: 0,
                },
                now_mono_ms,
            },
        );
        // A drained process ends.
        if self.nodes[n].as_ref().is_some_and(|node| {
            node.draining && node.open.is_empty() && node.core.handoffs_in_flight() == 0
        }) {
            self.nodes[n] = None;
        }
    }

    fn request(&mut self, n: usize, cell: &str, websocket: Option<u64>) -> u64 {
        let request = self.id();
        let told = self.told.get(cell).cloned().unwrap_or_default();
        let (now_ms, now_mono_ms) = (WALL_MS + self.now_ms, self.mono(n));
        let cell = cell.to_string();
        self.node(n).running.push(Running {
            request,
            cell: cell.clone(),
            serves: false,
            answered: false,
            told,
        });
        let event = match websocket {
            Some(websocket) => Event::WebSocketRequestAt {
                request,
                cell,
                websocket,
                now_ms,
                now_mono_ms,
            },
            None => Event::RequestAt {
                request,
                cell,
                now_mono_ms,
            },
        };
        self.send(n, event);
        request
    }

    /// A request that runs, and the data under it.
    fn running(&mut self, n: usize, i: usize) -> Option<(usize, Running)> {
        if !self.awake(n) {
            return None;
        }
        let node = self.node(n);
        let here: Vec<usize> = (0..node.running.len())
            .filter(|at| node.running[*at].serves)
            .collect();
        let at = *here.get(i.checked_rem(here.len())?)?;
        Some((at, node.running[at].clone()))
    }

    /// The request commits a write, and answers if it has not yet.
    fn write(&mut self, n: usize, i: usize, alarm: Option<Option<u64>>) -> Option<String> {
        let (at, running) = self.running(n, i)?;
        let id = self.id();
        let open = self.node(n).open.get_mut(&running.cell)?;
        open.rows.push(Row { id, alarm });
        let position = Some(open.rows.len() as u64);
        self.answer(n, at, &running, position);
        Some(running.cell)
    }

    fn answer(&mut self, n: usize, at: usize, running: &Running, position: Option<u64>) {
        if running.answered {
            return;
        }
        let now_mono_ms = self.mono(n);
        let node = self.node(n);
        let Some(open) = node.open.get(&running.cell) else {
            return;
        };
        let held = Held {
            cell: running.cell.clone(),
            epoch: open.epoch,
            shows: ids(&open.rows),
            told: running.told.clone(),
        };
        let observed =
            (position.is_none() && open.rows.len() > open.began).then_some(open.rows.len() as u64);
        node.held.insert(running.request, held);
        node.running[at].answered = true;
        self.send(
            n,
            Event::OutputAt {
                request: running.request,
                channel: Channel::Response,
                position,
                observed,
                epoch: None,
                now_mono_ms,
            },
        );
    }

    fn step(&mut self, step: Step) {
        self.now_ms += 1;
        let pick = |list: &BTreeMap<u64, (String, WebSocketKind)>, i: usize| {
            let at = i.checked_rem(list.len())?;
            list.iter()
                .nth(at)
                .map(|(id, (cell, _))| (*id, cell.clone()))
        };
        match step {
            Step::Request(n, cell) => {
                if self.nodes[n].is_none() {
                    self.start(n);
                }
                if self.awake(n) {
                    self.request(n, CELLS[cell], None);
                }
            }
            Step::Write(n, i) => {
                self.write(n, i, None);
            }
            Step::Read(n, i) => {
                if let Some((at, running)) = self.running(n, i) {
                    self.answer(n, at, &running, None);
                }
            }
            Step::Finish(n, i) => {
                if let Some((at, running)) = self.running(n, i) {
                    self.node(n).running.remove(at);
                    let request = running.request;
                    self.send(n, Event::ActivityFinished { request });
                }
            }
            Step::Alarm(n, i, ms, takes) => {
                let at_ms = WALL_MS + self.now_ms + ms;
                if let Some(cell) = self.write(n, i, Some(Some(at_ms))) {
                    self.observe_alarm(n, cell.clone(), takes == 0);
                    if let Some(node) = self.nodes[n].as_mut() {
                        node.entries.insert(cell.clone(), self.now_ms + takes);
                        node.flights.push(Flight::Covered(cell));
                    }
                }
            }
            Step::Socket(n, i, kind) => {
                if let Some((_, running)) = self.running(n, i) {
                    let websocket = self.id();
                    let cell = running.cell;
                    self.node(n).sockets.insert(websocket, (cell.clone(), kind));
                    self.send(
                        n,
                        Event::WebSocketOpened {
                            cell,
                            websocket,
                            kind,
                        },
                    );
                }
            }
            Step::SocketCloses(n, i) if self.awake(n) => {
                if let Some((websocket, cell)) = pick(&self.node(n).sockets, i) {
                    self.node(n).sockets.remove(&websocket);
                    self.send(n, Event::WebSocketClosed { cell, websocket });
                }
            }
            Step::Message(n, i) if self.awake(n) => {
                if let Some((websocket, cell)) = pick(&self.node(n).sockets, i) {
                    self.request(n, &cell, Some(websocket));
                }
            }
            Step::Restart(n, cell, now) if self.awake(n) => {
                let cell = CELLS[cell].into();
                self.send(n, Event::RestartRuntime { cell, now });
            }
            Step::Generation(n) if self.awake(n) => {
                let now_mono_ms = self.mono(n);
                let node = self.node(n);
                node.generation += 1;
                let generation = node.generation;
                self.send(
                    n,
                    Event::GenerationChanged {
                        generation,
                        now_mono_ms,
                        max_age_ms: 60_000,
                        eager_classes: Vec::new(),
                        unchanged: BTreeMap::new(),
                    },
                );
            }
            Step::Evict(n, cell) if self.awake(n) => {
                let cell = CELLS[cell].into();
                self.send(n, Event::Evict { cell });
            }
            Step::EvictInVain(n, cell) if self.awake(n) => {
                self.finish(n, CELLS[cell]);
                self.step(Step::Evict(n, cell));
                let nothing = String::new();
                for stops in [false, true] {
                    let flights = self.nodes[n].iter().flat_map(|node| &node.flights);
                    let mut effects = flights.map(|flight| match flight {
                        Flight::Effect(Effect::EnsureDurable { cell, .. }, _) => (false, cell),
                        Flight::Effect(Effect::StopRuntime { cell, .. }, _) => (true, cell),
                        _ => (stops, &nothing),
                    });
                    let at = effects.position(|(stop, of)| stop == stops && of == CELLS[cell]);
                    let how = if stops { How::Fails } else { How::Answers };
                    if let Some(at) = at {
                        self.act(n, at, how);
                    }
                }
            }
            Step::Rebalance(n) if self.awake(n) => self.send(n, Event::Rebalance { cells: 1 }),
            Step::Drain(n) if self.awake(n) => {
                self.node(n).draining = true;
                self.send(n, Event::ReleaseAll);
            }
            Step::DrainBetween(n, cell) if self.awake(n) => {
                self.finish(n, CELLS[cell]);
                self.step(Step::Restart(n, cell, true));
                self.step(Step::Drain(n));
            }
            Step::Crash(n) => self.nodes[n] = None,
            Step::Stall(n) => {
                if let Some(node) = self.nodes[n].as_mut() {
                    node.stalled = !node.stalled;
                }
            }
            Step::Cut(n) => {
                if let Some(node) = self.nodes[n].as_mut() {
                    node.cut = !node.cut;
                }
            }
            Step::Nap(n, cell, ms) if self.awake(n) && self.awake(1 - n) => {
                let m = 1 - n;
                self.node(n).stalled = true;
                self.request(m, CELLS[cell], None);
                self.step(Step::Go(m, 12));
                self.step(Step::Time(ms));
                // Its first answer can have been the way to the node that hangs.
                if self.awake(m) {
                    self.request(m, CELLS[cell], None);
                }
                self.step(Step::Go(m, 12));
                self.step(Step::Write(m, 0));
                self.step(Step::Go(m, 4));
                self.node(n).stalled = false;
                // Nothing told it yet what happened meanwhile.
                self.request(n, CELLS[cell], None);
                for i in 0..self.nodes[n].as_ref().map_or(0, |node| node.running.len()) {
                    self.step(Step::Read(n, i));
                }
            }
            Step::Time(ms) => {
                for from in (0..=ms).step_by(4_000) {
                    self.time((ms - from).min(4_000));
                }
            }
            Step::Closes(closing) => self.closing = closing,
            Step::Act(n, i, how) => self.act(n, i, how),
            Step::Go(n, count) => {
                for _ in 0..count {
                    if self.awake(n) {
                        self.act(n, 0, How::Answers);
                    }
                }
            }
            _ => {}
        }
    }

    /// What runs on this cell ends.
    fn finish(&mut self, n: usize, cell: &str) {
        for i in (0..self.node(n).running.len()).rev() {
            if self.running(n, i).is_some_and(|(_, one)| one.cell == cell) {
                self.step(Step::Finish(n, i));
            }
        }
    }

    /// The core hears of the alarm that the cell has now.
    fn observe_alarm(&mut self, n: usize, cell: String, covered: bool) {
        let (now_ms, now_mono_ms) = (WALL_MS + self.now_ms, self.mono(n));
        let Some(open) = self.node(n).open.get(&cell) else {
            return;
        };
        let alarm = open.rows.iter().rev().find_map(|row| row.alarm).flatten();
        self.send(
            n,
            Event::AlarmObserved {
                cell,
                alarm: AlarmSnapshot::without_wake(alarm.map(|at_ms| at_ms as i64)),
                covered,
                now_ms,
                now_mono_ms,
            },
        );
    }

    /// The first node drains while the second one serves, and ends.
    fn drain_to_the_end(&mut self) {
        if self.nodes[0].is_none() {
            return;
        }
        if self.nodes[1]
            .as_ref()
            .is_none_or(|node| node.stalled || node.draining)
        {
            self.start(1);
        }
        self.node(0).stalled = false;
        self.step(Step::Drain(0));
        for _ in 0..60 {
            self.settle();
            self.time(500);
            if self.nodes[1].is_none() {
                self.start(1);
            }
            let Some(node) = &self.nodes[0] else {
                return;
            };
            if node.core.is_fenced() {
                return;
            }
        }
        let node = self.node(0);
        panic!(
            "the drain does not end: {:?}, waiting for {:?}",
            node.core.phase_census(),
            node.flights
        );
    }

    /// Everything that is outstanding acts and answers, and time goes by.
    fn settle(&mut self) {
        for n in 0..NODES.len() {
            // Some go on trying, so a round without an answer is the end.
            let mut left = 40;
            while left > 0 && self.awake(n) && !self.node(n).flights.is_empty() {
                let before = self.node(n).flights.len();
                self.order = self.order.wrapping_mul(6_364_136_223_846_793_005);
                self.act(n, (self.order >> 32) as usize, How::Answers);
                let now = self.nodes[n].as_ref().map_or(0, |node| node.flights.len());
                left = if now < before {
                    left.max(now + 1)
                } else {
                    left - 1
                };
            }
        }
    }
}

fn fits(guard: &CasGuard, there: Option<&String>) -> bool {
    match (guard, there) {
        (CasGuard::Absent, None) => true,
        (CasGuard::Match(etag), Some(there)) => etag == there,
        _ => false,
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: std::env::var("PROPTEST_CASES").ok().and_then(|n| n.parse().ok()).unwrap_or(4_096),
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn what_was_confirmed_stays_and_every_cell_opens_again(
        max_resident in 2..=CELLS.len(),
        max_releases in 1..=CELLS.len(),
        max_activations in 1..=CELLS.len(),
        order in prop_oneof![Just(0), any::<u64>()],
        steps in prop::collection::vec(step(), 1..200),
        drains in any::<bool>(),
    ) {
        let mut world = World { max_resident, max_releases, max_activations, order, ..World::default() };
        world.start(0);
        world.start(1);
        for step in steps {
            world.step(step);
        }
        // Then the first node leaves for good, in order or not, and the second
        // serves every cell with everything that anybody was told.
        if drains {
            world.drain_to_the_end();
        }
        world.nodes[0] = None;
        if world.nodes[1].as_ref().is_none_or(|node| node.stalled || node.draining) {
            world.start(1);
        }
        // Its sockets go, because they may hold every place it has.
        while world.nodes[1].as_ref().is_some_and(|node| !node.sockets.is_empty()) {
            world.step(Step::SocketCloses(1, 0));
        }
        for cell in CELLS {
            let mut open = false;
            for _ in 0..40 {
                if world.nodes[1].is_none() {
                    world.start(1);
                }
                let request = world.request(1, cell, None);
                for _ in 0..8 {
                    world.settle();
                    world.time(500);
                }
                let Some(node) = world.nodes[1].as_ref() else { continue };
                if node.running.iter().any(|one| one.request == request && one.serves) {
                    open = true;
                }
                while !world.node(1).running.is_empty() && world.running(1, 0).is_some() {
                    world.step(Step::Read(1, 0));
                    world.settle();
                    world.step(Step::Finish(1, 0));
                }
                if open {
                    break;
                }
            }
            prop_assert!(open, "{cell} does not open any more: {:?}", world.nodes[1].as_ref().and_then(|node| node.core.phase(cell).cloned()));
        }
    }
}
