// Modified from ryuzcorp/cello 0f9b2b1. See MODIFICATIONS.md.
// Modified by Ryuz Corp (Cello): ported from meln1k/cello: scripted core-bug reproductions (ea471ee, e46a685, 6d61462, 18d3bf9, 9d4c163, 468b456, 01522b3, 65fdb13); shared bucket-posture ownership reads (0056); round-level fence settlement (0062); bucket-posture group commit: live-lease routing pin (0063); renewal readback authority bound (upstream #264); alarm-deadline expiries only renew the watch on a firing (upstream #256); same-guard retry on lease conflicts (upstream #239); storage-poison restart pump (upstream #291); failed start disarms the restored alarm (upstream #276); zero-capacity dead-owner handoff (upstream #263).
//! Scripted reproductions of core bugs the deterministic simulator
//! (`crates/sim`) found. Each drives the core through a minimal shell that
//! answers every effect at once, except the ones a test holds back to
//! recreate the interleaving.
//!
//! `State::validate` runs after every event in debug builds, which is what
//! these tests rely on; they also call it directly so a release build still
//! checks the final state.

use cello_logic::lease_life::LeaseClock;
use cello_logic::wake::{AlarmSnapshot, AlarmSource, PublicationId};
use cello_logic::{
    on_event, pressure, CasGuard, CasOutcome, Channel, Config, Effect, Event, Failure,
    LeaseCasOutcome, LocalCell, NodeLeaseRecord, NodeLeaseSpec, OwnerRecord, OwnershipOnEvict,
    Probe, ProofSource, RequestError, RestoreOutcome, State, Timer, WakeHintScope, WebSocketKind,
    Written, RUNTIME_START_DEADLINE_MS,
};
use std::collections::{BTreeMap, VecDeque};

const NOW_MS: u64 = 1_800_000_000_000;
const MONO_MS: u64 = 1_000;
const TTL_MS: u64 = 10_000;
const GAP_MS: u64 = 500;

fn config(max_resident: usize) -> Config {
    Config {
        max_resident,
        max_activations: 4,
        max_evictions: 2,
        max_releases: 2,
        max_outbound_websockets: 32,
        ownership_on_evict: OwnershipOnEvict::Release,
        require_node_lease: true,
        peer_protocol: 1,
        operation_deadline_ms: Some(15_000),
        owner_log_recovery_backoff_ms: 1_000,
        owner_log_recovery_attempts: 240,
        alarm_resident_ms: 3_600_000,
        idle_isolate_ms: None,
        idle_evict_ms: None,
        resume_dormant_local: false,
        pressure: pressure::PressureConfig::from_limits(None, Some(0)),
    }
}

/// The clock in the lease of another node, "n1".
const PEER_CLOCK: LeaseClock = LeaseClock {
    id: 9,
    until_ms: 500_000,
    for_ms: TTL_MS,
};

/// A shell that completes every effect immediately against an in-memory
/// ownership table, except those `hold` selects, which it keeps unanswered.
struct Shell {
    state: State,
    owners: BTreeMap<String, OwnerRecord>,
    next_etag: u64,
    local_cells: Vec<LocalCell>,
    hold: fn(&Effect) -> bool,
    held: Vec<Effect>,
    timers: Vec<Timer>,
    timer_at_mono: Vec<u64>,
}

impl Shell {
    fn new(max_resident: usize, hold: fn(&Effect) -> bool) -> Self {
        Self::with_config(hold, config(max_resident))
    }

    fn with_config(hold: fn(&Effect) -> bool, config: Config) -> Self {
        Self {
            state: State::new("n0", config),
            owners: BTreeMap::new(),
            next_etag: 1,
            local_cells: Vec::new(),
            hold,
            held: Vec::new(),
            timers: Vec::new(),
            timer_at_mono: Vec::new(),
        }
    }

    fn start(&mut self) {
        self.send(Event::StartNodeLease {
            now_ms: NOW_MS,
            now_mono_ms: MONO_MS,
            spec: NodeLeaseSpec {
                addr: "n0".into(),
                peer_protocol: 1,
                generation: "g1".into(),
                resume_generation: None,
                ttl_ms: TTL_MS,
                gap_ms: GAP_MS,
                clock_id: 1,
            },
        });
        assert!(self.state.node_authoritative());
    }

    fn hears_the_peer_clock_at(&mut self, said_ms: u64) {
        self.send(Event::PeerClockHeard {
            node: "n1".into(),
            clock: PEER_CLOCK.id,
            said_ms,
            heard_mono_ms: MONO_MS,
        });
    }

    fn send(&mut self, event: Event) -> Vec<Effect> {
        let mut seen = Vec::new();
        let mut queue = VecDeque::from([event]);
        while let Some(event) = queue.pop_front() {
            for effect in on_event(&mut self.state, event) {
                self.state.validate().expect("state invariant");
                if (self.hold)(&effect) {
                    self.held.push(effect.clone());
                } else if let Some(reply) = self.answer(&effect) {
                    queue.push_back(reply);
                }
                seen.push(effect);
            }
            self.state.validate().expect("state invariant");
        }
        seen
    }

    fn answer(&mut self, effect: &Effect) -> Option<Event> {
        Some(match effect.clone() {
            Effect::ScheduleTimer { timer, at_mono_ms } => {
                self.timers.push(timer);
                self.timer_at_mono.push(at_mono_ms);
                return None;
            }
            Effect::ReadSelfNodeLease { op, .. } => Event::SelfNodeLeaseRead {
                op,
                now_ms: NOW_MS,
                now_mono_ms: MONO_MS,
                result: Ok(None),
            },
            Effect::CasNodeLease { op, .. } => Event::NodeLeaseCasCompleted {
                op,
                now_mono_ms: MONO_MS,
                result: Ok(LeaseCasOutcome::Applied {
                    etag: "lease".into(),
                }),
                stamped_log_state: None,
            },
            // A fleet of one: no peer can take a cell this node cannot hold.
            Effect::ReadCapacityPeers { op, .. } => Event::CapacityPeersRead {
                op,
                now_ms: NOW_MS,
                result: Ok(Vec::new()),
            },
            Effect::ReadLocalCells => Event::LocalCellsRead {
                result: Ok(self.local_cells.clone()),
            },
            Effect::ReadOwner { op, cell } => Event::OwnerRead {
                op,
                now_ms: NOW_MS,
                result: Ok(self.owners.get(&cell).cloned()),
            },
            Effect::CasOwner {
                op, cell, epoch, ..
            } => {
                let etag = self.etag();
                self.owners.insert(
                    cell,
                    OwnerRecord {
                        node: Some("n0".into()),
                        epoch,
                        etag,
                    },
                );
                Event::OwnerCasCompleted {
                    op,
                    result: Ok(CasOutcome::Applied),
                }
            }
            Effect::ReleaseOwner { op, cell, epoch } => {
                let current = self.owners.get(&cell).cloned();
                let applies = current.is_some_and(|record| {
                    record.node.as_deref() == Some("n0") && record.epoch == epoch
                });
                if applies {
                    let etag = self.etag();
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
                    result: Ok(if applies {
                        CasOutcome::Applied
                    } else {
                        CasOutcome::Rejected
                    }),
                }
            }
            Effect::Restore { op, .. } => Event::RestoreCompleted {
                op,
                result: Ok(RestoreOutcome {
                    restored: false,
                    alarm: None,
                }),
            },
            Effect::StartRuntime { op, .. } => Event::RuntimeStarted {
                op,
                isolate: None,
                generation: self.state.current_generation(),
                result: Ok(()),
            },
            Effect::Publish { op, .. } => Event::Published { op, result: Ok(()) },
            Effect::EnsureDurable { op, .. } => Event::DurabilityChecked { op, result: Ok(()) },
            // The bucket-posture ownership read: confirmed exactly when the
            // record still names this node at this epoch, as the shell does.
            Effect::VerifyOwnership { op, cell, epoch } => {
                let owned = self.owners.get(&cell).is_some_and(|record| {
                    record.node.as_deref() == Some("n0") && record.epoch == epoch
                });
                Event::OwnershipVerified {
                    op,
                    result: if owned {
                        Ok(())
                    } else {
                        Err(Failure::Definite)
                    },
                }
            }
            Effect::StopRuntime { op, .. } => Event::RuntimeStopped {
                op,
                written: Written::Nothing,
            },
            Effect::Complete { .. }
            | Effect::Release { .. }
            | Effect::Halt { .. }
            | Effect::ReconcileWakeEntry { .. }
            | Effect::EvictionAdmission { .. }
            | Effect::EvictionFinished { .. }
            | Effect::CancelCellActivity { .. } => return None,
            other => panic!("unexpected effect {other:?}"),
        })
    }

    fn etag(&mut self) -> String {
        self.next_etag += 1;
        self.next_etag.to_string()
    }

    /// Report `cell`'s alarm at `at_ms` as its runtime does, covered by a
    /// wake entry.
    fn observe_alarm(&mut self, cell: &str, at_ms: i64) {
        let epoch = self.owners[cell].epoch;
        let alarm = AlarmSnapshot::committed(
            Some(at_ms),
            AlarmSource {
                id: PublicationId { epoch, sequence: 1 },
                position: 1,
            },
        );
        self.send(Event::AlarmObserved {
            cell: cell.into(),
            alarm,
            covered: true,
            now_ms: NOW_MS,
            now_mono_ms: MONO_MS,
        });
    }

    /// Route one request locally and finish its activity.
    fn serve(&mut self, request: u64, cell: &str) {
        let effects = self.send(Event::RequestAt {
            request,
            cell: cell.into(),
            now_mono_ms: MONO_MS,
        });
        assert!(
            effects.iter().any(|effect| matches!(
                effect,
                Effect::Complete { request: r, result: Ok(cello_logic::Route::Local) } if *r == request
            )),
            "request {request} was not served locally: {effects:?}"
        );
        self.send(Event::ActivityFinished { request });
    }

    /// Whether a message on the socket 7 of `cell` runs there now.
    fn says(&mut self, request: u64, cell: &str) -> bool {
        let effects = self.send(Event::WebSocketRequestAt {
            request,
            cell: cell.into(),
            websocket: 7,
            now_ms: NOW_MS,
            now_mono_ms: MONO_MS,
        });
        completes(&effects, request)
    }

    /// The running `request` writes, answers and is done but for the proof.
    fn writes(&mut self, request: u64) {
        self.send(Event::OutputAt {
            request,
            channel: Channel::WsHibernatable,
            position: Some(request),
            observed: None,
            epoch: None,
            now_mono_ms: MONO_MS,
        });
        self.send(Event::ActivityFinished { request });
    }

    /// A cell with a regular socket, and `request` still running on it.
    fn serve_socket(&mut self, request: u64, cell: &str) {
        self.serve(1, cell);
        self.send(Event::WebSocketOpened {
            cell: cell.into(),
            websocket: 7,
            kind: WebSocketKind::Regular,
        });
        assert!(self.says(request, cell));
    }

    /// New code, which the cells have a minute to move to.
    fn deploy(&mut self) {
        self.send(Event::GenerationChanged {
            generation: 1,
            now_mono_ms: MONO_MS,
            max_age_ms: 60_000,
            eager_classes: Vec::new(),
            unchanged: BTreeMap::new(),
        });
    }
}

fn completes(effects: &[Effect], request: u64) -> bool {
    let local =
        |effect: &Effect| matches!(effect, Effect::Complete { request: r, .. } if *r == request);
    effects.iter().any(local)
}

/// A deployment of one script leaves the objects of the others where they are,
/// as on Cloudflare. A cell older than the generation since which its class is
/// unchanged still moves.
#[test]
fn a_deployment_moves_only_the_cells_of_what_changed() {
    let mut shell = Shell::new(4, |_| false);
    shell.start();
    let announce = |shell: &mut Shell, generation, unchanged: &[(&str, u64)]| {
        shell.send(Event::GenerationChanged {
            generation,
            now_mono_ms: MONO_MS,
            max_age_ms: 60_000,
            eager_classes: Vec::new(),
            unchanged: unchanged
                .iter()
                .map(|(class, since)| ((*class).to_string(), *since))
                .collect(),
        });
    };
    announce(&mut shell, 1, &[]);
    shell.serve(1, "Room.shop:a");
    shell.serve(2, "Room.blog:a");
    let on = |shell: &Shell, cell: &str| shell.state.cell_generation(cell);
    announce(&mut shell, 2, &[("Room.shop", 1)]);
    assert_eq!(on(&shell, "Room.shop:a"), Some(1));
    assert_eq!(on(&shell, "Room.blog:a"), Some(2));
    announce(&mut shell, 3, &[("Room.blog", 2)]);
    assert_eq!(on(&shell, "Room.shop:a"), Some(3));
    assert_eq!(on(&shell, "Room.blog:a"), Some(2));
    // Every script has a cron cell of the one cron class.
    shell.serve(3, ".cron:shop");
    shell.serve(4, ".cron:blog");
    announce(&mut shell, 4, &[(".cron:blog", 3)]);
    assert_eq!(on(&shell, ".cron:shop"), Some(4));
    assert_eq!(on(&shell, ".cron:blog"), Some(3));
}

/// A cell whose SQLite destroyed a transaction restarts on its own
/// generation (upstream #291): the swap pump moves it even though its
/// generation is current, and the fresh start opens the database again.
/// Without a matching resident cell nothing moves.
#[test]
fn poisoned_cell_restarts_on_its_generation() {
    let mut shell = Shell::new(4, |_| false);
    shell.start();
    shell.send(Event::GenerationChanged {
        generation: 1,
        now_mono_ms: MONO_MS,
        max_age_ms: 60_000,
        eager_classes: Vec::new(),
        unchanged: Default::default(),
    });
    shell.serve(1, "a");
    // Same generation, unknown cell: nothing moves.
    let quiet = shell.send(Event::RestartRuntime {
        cell: "no-such-cell".into(),
        now: false,
    });
    assert!(
        !quiet.iter().any(|effect| matches!(
            effect,
            Effect::StartRuntime { cell, .. } if cell == "no-such-cell"
        )),
        "an unknown cell never starts: {quiet:?}"
    );
    let effects = shell.send(Event::RestartRuntime {
        cell: "a".into(),
        now: false,
    });
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::StartRuntime { cell, .. } if cell == "a"
        )),
        "the marked cell restarts on its generation: {effects:?}"
    );
    // The restart is consumed: a second mark is needed to move it again.
    let again = shell.send(Event::RestartRuntime {
        cell: "a".into(),
        now: false,
    });
    assert!(
        again.iter().any(|effect| matches!(
            effect,
            Effect::StartRuntime { cell, .. } if cell == "a"
        )),
        "each poison report restarts once: {again:?}"
    );
    shell.state.validate().expect("state invariant");
}

/// A full node sheds a resident to admit another cell, and with
/// `ownership_on_evict = Release` the shed publishes the record as unowned.
/// A request reactivates the shed cell while that release is still in
/// flight, and a second shed ends the new residency first. The second
/// release used to overwrite the first in the cell without retiring it from
/// the operation index: `validate` failed, and release builds leaked the
/// entry.
#[test]
fn a_second_release_supersedes_one_still_in_flight() {
    let releases_of = |held: &[Effect], cell: &str| {
        held.iter()
            .filter(|effect| matches!(effect, Effect::ReleaseOwner { cell: c, .. } if c == cell))
            .count()
    };
    let mut shell = Shell::new(1, |effect| matches!(effect, Effect::ReleaseOwner { .. }));
    shell.start();
    shell.serve(1, "a");
    shell.serve(2, "b");
    assert_eq!(releases_of(&shell.held, "a"), 1, "admitting b sheds a");
    shell.serve(3, "a");
    shell.serve(4, "b");
    assert_eq!(
        releases_of(&shell.held, "a"),
        2,
        "a is shed again while its first release is in flight"
    );

    // The store applies them in order: a's first release finds its epoch
    // superseded, and every later one releases its record.
    let held = std::mem::take(&mut shell.held);
    shell.hold = |_| false;
    for effect in held {
        if let Some(reply) = shell.answer(&effect) {
            shell.send(reply);
        }
    }
    shell.state.validate().expect("state invariant");
    assert_eq!(shell.owners["a"].node, None);
    assert_eq!(shell.owners["a"].epoch, 2);
}

/// A restarted node reads the ownership record of every cell on its disk.
/// If the node lease fences while one of those reads is in flight, the fence
/// used to leave the cell marked as confirming in `Fenced`, and `validate`
/// failed on the very event that halts the node.
#[test]
fn a_fence_settles_startup_confirmation_reads() {
    let mut shell = Shell::new(4, |effect| matches!(effect, Effect::ReadOwner { .. }));
    shell.local_cells = vec![LocalCell {
        id: "c".into(),
        epoch: 3,
        live: false,
    }];
    shell.start();
    assert_eq!(shell.held.len(), 1, "the confirmation read is in flight");
    assert!(!shell.state.ownership_confirmed());

    let fence = shell
        .timers
        .iter()
        .find(|timer| matches!(timer, Timer::NodeLeaseFence { .. }))
        .cloned()
        .expect("the held lease arms its fence");
    let effects = shell.send(Event::TimerFired {
        timer: fence,
        now_ms: NOW_MS + TTL_MS,
        now_mono_ms: MONO_MS + TTL_MS,
    });
    assert!(effects
        .iter()
        .any(|effect| matches!(effect, Effect::Halt { .. })));
    shell.state.validate().expect("state invariant");
}

/// A request's durability proof fails while an alarm handler is running on
/// the same runtime. The reset discards the runtime, and it used to leave the
/// alarm `Firing` on a cell that was no longer resident: `validate` failed,
/// and the firing op stayed half retired until the stop completed.
#[test]
fn a_failed_proof_settles_an_alarm_still_running() {
    let mut shell = Shell::new(4, |effect| {
        matches!(
            effect,
            Effect::AwaitDurable { .. } | Effect::FireAlarm { .. }
        )
    });
    shell.start();
    let effects = shell.send(Event::RequestAt {
        request: 1,
        cell: "a".into(),
        now_mono_ms: MONO_MS,
    });
    assert!(effects
        .iter()
        .any(|effect| matches!(effect, Effect::Complete { request: 1, .. })));
    shell.observe_alarm("a", NOW_MS as i64 - 1);
    shell.send(Event::OutputAt {
        request: 1,
        channel: Channel::Response,
        position: Some(1),
        observed: None,
        epoch: None,
        now_mono_ms: MONO_MS,
    });
    let alarm = shell
        .timers
        .iter()
        .rev()
        .find(|timer| matches!(timer, Timer::CellAlarm { .. }))
        .cloned()
        .expect("the observed alarm arms its timer");
    shell.send(Event::TimerFired {
        timer: alarm,
        now_ms: NOW_MS,
        now_mono_ms: MONO_MS,
    });
    let held = std::mem::take(&mut shell.held);
    let fire = held
        .iter()
        .find_map(|effect| match effect {
            Effect::FireAlarm {
                op, cell, epoch, ..
            } => Some((*op, cell.clone(), *epoch)),
            _ => None,
        })
        .expect("the due alarm fires");
    let proof = held
        .iter()
        .find_map(|effect| match effect {
            Effect::AwaitDurable { op, .. } => Some(*op),
            _ => None,
        })
        .expect("the write waits for its proof");

    shell.hold = |_| false;
    shell.send(Event::DurableReached {
        op: proof,
        result: Err(Failure::Ambiguous),
        source: ProofSource::Bucket,
    });
    // The handler's answer arrives after its runtime is gone.
    let (op, cell, epoch) = fire;
    shell.send(Event::AlarmFinished {
        op,
        cell,
        epoch,
        now_ms: NOW_MS,
        now_mono_ms: MONO_MS,
        result: Ok((AlarmSnapshot::without_wake(None), true, Some(2))),
    });
    shell.state.validate().expect("state invariant");
}

/// An alarm handler fails while a request arms the cell for later, and no
/// wake entry covers that newer alarm yet. The failure re-armed the fired
/// alarm with its own coverage and kept the staged observation out of the
/// cell, so the cell looked covered: shedding for a waiting cell evicted it
/// with an alarm in its database nothing in the bucket would wake
/// (meln1k/cellDST f9ff94e, swarm 7053222). The re-arm is now covered only
/// if the staged state was too.
#[test]
fn a_failed_alarm_handler_keeps_a_newer_uncovered_alarm_from_eviction() {
    let mut shell = Shell::new(1, |effect| matches!(effect, Effect::FireAlarm { .. }));
    shell.start();
    shell.serve(1, "a");
    shell.observe_alarm("a", NOW_MS as i64 - 1);
    let timer = shell
        .timers
        .iter()
        .rev()
        .find(|timer| matches!(timer, Timer::CellAlarm { .. }))
        .cloned()
        .expect("the observed alarm arms its timer");
    shell.send(Event::TimerFired {
        timer,
        now_ms: NOW_MS,
        now_mono_ms: MONO_MS,
    });
    let Some(Effect::FireAlarm {
        op, cell, epoch, ..
    }) = shell.held.pop()
    else {
        panic!("the due alarm fires: {:?}", shell.held);
    };
    // A request arms a newer alarm while the handler runs; its wake entry
    // is not written yet.
    let newer = AlarmSnapshot::committed(
        Some(NOW_MS as i64 + 7_200_000),
        AlarmSource {
            id: PublicationId { epoch, sequence: 2 },
            position: 2,
        },
    );
    shell.send(Event::AlarmObserved {
        cell: cell.clone(),
        alarm: newer,
        covered: false,
        now_ms: NOW_MS,
        now_mono_ms: MONO_MS,
    });
    shell.send(Event::AlarmFinished {
        op,
        cell,
        epoch,
        now_ms: NOW_MS,
        now_mono_ms: MONO_MS,
        result: Err(Failure::Definite),
    });
    // A cell waiting for the only slot makes the node shed.
    let effects = shell.send(Event::RequestAt {
        request: 2,
        cell: "b".into(),
        now_mono_ms: MONO_MS,
    });
    assert!(
        !effects.iter().any(|effect| matches!(
            effect,
            Effect::EnsureDurable { cell, .. } | Effect::StopRuntime { cell, .. } if cell == "a"
        )),
        "a cell whose newest alarm no wake entry covers must not be evicted: {effects:?}"
    );
    shell.state.validate().expect("state invariant");
}

/// Upstream #239: a 409-style conflict answers against the guard just
/// attempted, so a renewal retries with the same guard instead of spending
/// a readback round trip on an ETag the readback would only re-learn. Two
/// same-guard retries, then the readback like a lost race. Fail-before:
/// every conflict paid a full readback out of the remaining authority, and
/// the 6.6 s S3 409 storm fenced the node on its readbacks.
#[test]
fn a_lease_conflict_retries_with_the_same_guard() {
    let mut shell = Shell::new(4, |_| false);
    shell.start();
    shell.hold = |effect| {
        matches!(
            effect,
            Effect::CasNodeLease { .. } | Effect::ReadSelfNodeLease { .. }
        )
    };
    let renew = shell
        .timers
        .iter()
        .rev()
        .find(|timer| matches!(timer, Timer::NodeLeaseRenew { .. }))
        .cloned()
        .expect("the held lease arms its renew timer");
    shell.send(Event::TimerFired {
        timer: renew,
        now_ms: NOW_MS,
        now_mono_ms: MONO_MS,
    });
    let (mut op, guard) = match shell.held.as_slice() {
        [Effect::CasNodeLease { op, guard, .. }] => (*op, guard.clone()),
        held => panic!("the renew timer issues one lease CAS: {held:?}"),
    };
    assert!(
        matches!(guard, CasGuard::Match(_)),
        "a renewal guards on the held ETag"
    );
    for _ in 0..2 {
        shell.send(Event::NodeLeaseCasCompleted {
            op,
            now_mono_ms: MONO_MS,
            result: Ok(LeaseCasOutcome::Conflict),
            stamped_log_state: None,
        });
        let (retry, retry_guard) = shell
            .held
            .iter()
            .rev()
            .find_map(|effect| match effect {
                Effect::CasNodeLease {
                    op: retry, guard, ..
                } => Some((*retry, guard.clone())),
                _ => None,
            })
            .expect("a conflict retries without a readback");
        assert_eq!(retry_guard, guard, "the retry keeps the attempted guard");
        assert!(
            !shell
                .held
                .iter()
                .any(|effect| matches!(effect, Effect::ReadSelfNodeLease { .. })),
            "no readback while retries remain"
        );
        op = retry;
    }
    shell.send(Event::NodeLeaseCasCompleted {
        op,
        now_mono_ms: MONO_MS,
        result: Ok(LeaseCasOutcome::Conflict),
        stamped_log_state: None,
    });
    assert!(
        shell
            .held
            .iter()
            .any(|effect| matches!(effect, Effect::ReadSelfNodeLease { .. })),
        "exhausted retries fall back to the readback"
    );
    shell.state.validate().expect("state invariant");
}

/// Renewals keep flowing while the alarm runs, as in production: without
/// them the test node would lose authority and the timer under test would
/// never fire for unrelated reasons.
fn renew_lease(shell: &mut Shell, now_mono_ms: u64) {
    let renew = shell
        .timers
        .iter()
        .rev()
        .find(|timer| matches!(timer, Timer::NodeLeaseRenew { .. }))
        .cloned()
        .expect("the held lease arms its renew timer");
    shell.send(Event::TimerFired {
        timer: renew,
        now_ms: NOW_MS,
        now_mono_ms,
    });
}

/// Upstream #256: an alarm handler that outlives the operation deadline is
/// still running, not failed, so the first deadline must not re-fire it.
/// The repro armed a 20 s alarm under a 5 s deadline and got copies at 0,
/// 5.5, 11 and 16.5 s. The first expiry now only marks the firing; the
/// running copy settles the alarm when it answers, with no second `FireAlarm`.
/// A second expiry with the op still outstanding treats the op as lost and
/// re-fires, preserving at-least-once. Fail-before: the first expiry retired
/// the op and re-armed, so the held effects held two concurrent `FireAlarm`s.
#[test]
fn an_alarm_deadline_waits_for_the_running_copy() {
    let mut shell = Shell::new(4, |effect| {
        matches!(
            effect,
            Effect::AwaitDurable { .. } | Effect::FireAlarm { .. }
        )
    });
    shell.start();
    shell.serve(1, "a");
    shell.observe_alarm("a", NOW_MS as i64 - 1);
    let alarm = shell
        .timers
        .iter()
        .rev()
        .find(|timer| matches!(timer, Timer::CellAlarm { .. }))
        .cloned()
        .expect("the observed alarm arms its timer");
    let mut seen = shell.send(Event::TimerFired {
        timer: alarm,
        now_ms: NOW_MS,
        now_mono_ms: MONO_MS,
    });
    let (op, cell, epoch) = shell
        .held
        .iter()
        .find_map(|effect| match effect {
            Effect::FireAlarm {
                op, cell, epoch, ..
            } => Some((*op, cell.clone(), *epoch)),
            _ => None,
        })
        .expect("the due alarm fires");
    for at in [
        MONO_MS + 4_000,
        MONO_MS + 7_000,
        MONO_MS + 10_000,
        MONO_MS + 13_000,
    ] {
        renew_lease(&mut shell, at);
    }
    let deadline = shell
        .timers
        .iter()
        .rev()
        .find(|timer| matches!(timer, Timer::OperationDeadline { op: current } if current == &op))
        .cloned()
        .expect("the firing arms its deadline");
    seen.extend(shell.send(Event::TimerFired {
        timer: deadline,
        now_ms: NOW_MS,
        now_mono_ms: MONO_MS + 15_000,
    }));
    // The deadline marked the firing and re-armed its own timer, but fired
    // nothing: still exactly one copy running. Firing the latest cell timer
    // proves it: the old code re-armed a `CellAlarm` here whose tick starts
    // the second copy, while the new code arms only the fallback deadline.
    assert!(
        seen.iter().any(|effect| matches!(
            effect,
            Effect::ScheduleTimer {
                timer: Timer::OperationDeadline { op: current },
                ..
            } if current == &op
        )),
        "the first deadline re-arms its fallback"
    );
    if let Some(tick) = shell
        .timers
        .iter()
        .rev()
        .find(|timer| matches!(timer, Timer::CellAlarm { .. }))
        .cloned()
    {
        shell.send(Event::TimerFired {
            timer: tick,
            now_ms: NOW_MS,
            now_mono_ms: MONO_MS + 16_000,
        });
    }
    assert_eq!(
        shell
            .held
            .iter()
            .filter(|effect| matches!(effect, Effect::FireAlarm { .. }))
            .count(),
        1,
        "the first deadline must not re-fire a running alarm"
    );
    // The running copy answers late and settles the alarm: no refire, no
    // dangling firing state.
    shell.hold = |_| false;
    let settled = shell.send(Event::AlarmFinished {
        op,
        cell,
        epoch,
        now_ms: NOW_MS,
        now_mono_ms: MONO_MS + 20_000,
        result: Ok((AlarmSnapshot::without_wake(None), true, None)),
    });
    assert!(
        !settled
            .iter()
            .any(|effect| matches!(effect, Effect::FireAlarm { .. })),
        "the late answer settles without a second copy"
    );
    shell.state.validate().expect("state invariant");
}

/// The other half of upstream #256: retiring the op on the second expiry
/// re-fired the alarm while the first copy still ran (copies at 0 / 10.5 s
/// under a 5 s deadline), and aborting the copy instead would livelock
/// every handler past two deadlines. An expiry with the op still
/// outstanding now only renews the watch: no second `FireAlarm` however
/// many deadlines pass, and the late answer settles or retries with the
/// usual backoff. Fail-before: already re-fired at the first expiry.
#[test]
fn repeated_alarm_deadline_expiries_never_retire_a_running_copy() {
    let mut shell = Shell::new(4, |effect| {
        matches!(
            effect,
            Effect::AwaitDurable { .. } | Effect::FireAlarm { .. }
        )
    });
    shell.start();
    shell.serve(1, "a");
    shell.observe_alarm("a", NOW_MS as i64 - 1);
    let alarm = shell
        .timers
        .iter()
        .rev()
        .find(|timer| matches!(timer, Timer::CellAlarm { .. }))
        .cloned()
        .expect("the observed alarm arms its timer");
    shell.send(Event::TimerFired {
        timer: alarm,
        now_ms: NOW_MS,
        now_mono_ms: MONO_MS,
    });
    let (op, cell, epoch) = shell
        .held
        .iter()
        .find_map(|effect| match effect {
            Effect::FireAlarm {
                op, cell, epoch, ..
            } => Some((*op, cell.clone(), *epoch)),
            _ => None,
        })
        .expect("the due alarm fires");
    for at in [
        MONO_MS + 4_000,
        MONO_MS + 7_000,
        MONO_MS + 10_000,
        MONO_MS + 13_000,
        MONO_MS + 19_000,
        MONO_MS + 22_000,
        MONO_MS + 25_000,
        MONO_MS + 28_000,
        MONO_MS + 34_000,
        MONO_MS + 37_000,
        MONO_MS + 40_000,
        MONO_MS + 43_000,
    ] {
        renew_lease(&mut shell, at);
    }
    // Three expiries with the copy still outstanding: each only renews the
    // watch, and none retires the firing into a second copy.
    for now_mono_ms in [MONO_MS + 15_000, MONO_MS + 30_000, MONO_MS + 45_000] {
        let deadline = shell
            .timers
            .iter()
            .rev()
            .find(
                |timer| matches!(timer, Timer::OperationDeadline { op: current } if current == &op),
            )
            .cloned()
            .expect("the firing keeps its deadline");
        let seen = shell.send(Event::TimerFired {
            timer: deadline,
            now_ms: NOW_MS,
            now_mono_ms,
        });
        assert!(
            seen.iter().any(|effect| matches!(
                effect,
                Effect::ScheduleTimer {
                    timer: Timer::OperationDeadline { op: current },
                    ..
                } if current == &op
            )),
            "the expiry renews its watch"
        );
        assert_eq!(
            shell
                .held
                .iter()
                .filter(|effect| matches!(effect, Effect::FireAlarm { .. }))
                .count(),
            1,
            "no expiry re-fires the running alarm"
        );
    }
    // The firing is still held, so the stale cell timer is a no-op: exactly
    // one `FireAlarm` is still outstanding.
    if let Some(tick) = shell
        .timers
        .iter()
        .rev()
        .find(|timer| matches!(timer, Timer::CellAlarm { .. }))
        .cloned()
    {
        shell.send(Event::TimerFired {
            timer: tick,
            now_ms: NOW_MS,
            now_mono_ms: MONO_MS + 46_000,
        });
    }
    assert_eq!(
        shell
            .held
            .iter()
            .filter(|effect| matches!(effect, Effect::FireAlarm { .. }))
            .count(),
        1,
        "no expiry fires a second copy while the first is outstanding"
    );
    // The running copy answers late with a failure: the alarm re-arms, and
    // firing its timer starts the retry — the second copy runs only after
    // the first one ended.
    let settled = shell.send(Event::AlarmFinished {
        op,
        cell,
        epoch,
        now_ms: NOW_MS,
        now_mono_ms: MONO_MS + 47_000,
        result: Err(Failure::Ambiguous),
    });
    assert!(
        !settled
            .iter()
            .any(|effect| matches!(effect, Effect::FireAlarm { .. })),
        "the failed answer re-arms rather than re-firing at once"
    );
    let realarm = shell
        .timers
        .iter()
        .rev()
        .find(|timer| matches!(timer, Timer::CellAlarm { .. }))
        .cloned()
        .expect("the failed answer re-arms the alarm");
    shell.send(Event::TimerFired {
        timer: realarm,
        now_ms: NOW_MS,
        now_mono_ms: MONO_MS + 48_000,
    });
    assert!(
        shell.held.iter().any(|effect| matches!(
            effect,
            Effect::FireAlarm { op: current, .. } if current != &op
        )),
        "a failed alarm copy still retries, after the first one ended"
    );
    let deadlines = shell
        .state
        .probes()
        .find(|(probe, _)| *probe == Probe::AlarmDeadline)
        .map(|(_, count)| count);
    assert_eq!(deadlines, Some(3), "every expiry is counted");
    shell.state.validate().expect("state invariant");
}

/// A node at its resident ceiling, holding only a cell whose alarm is due
/// within `alarm_resident_ms`, gets a request for another cell. Holding a
/// cell to save a wake is meant only for a node with room to spare, but the
/// refusal applied to demand shedding too: the waiter stayed parked until
/// its deadline, on every node whose residents all held near alarms.
#[test]
fn a_full_node_sheds_a_cell_whose_alarm_is_near() {
    let mut shell = Shell::new(1, |_| false);
    shell.start();
    shell.serve(1, "a");
    shell.observe_alarm("a", NOW_MS as i64 + 600_000);
    shell.serve(2, "b");
    shell.state.validate().expect("state invariant");
}

/// A drain holds a full batch of releases when a policy eviction arrives
/// for a resident the pump has not reached. The eviction used to take a
/// new handoff past `max_releases`: `validate` failed, and shutdown
/// flooded the store. During a drain any non-quiescing eviction now
/// finds no room and is refused.
#[test]
fn a_drain_refuses_a_policy_eviction_past_its_release_ceiling() {
    let mut shell = Shell::new(3, |effect| matches!(effect, Effect::ReleaseOwner { .. }));
    shell.start();
    shell.serve(1, "a");
    shell.serve(2, "b");
    shell.serve(3, "c");
    shell.send(Event::ReleaseAll);
    assert_eq!(shell.held.len(), 2, "the drain holds a full batch");
    assert_eq!(shell.state.handoffs_in_flight(), 2);

    // One of the three is still resident; the other two refuse as
    // transitioning. Only the resident can overrun the ceiling.
    for cell in ["a", "b", "c"] {
        let effects = shell.send(Event::Evict { cell: cell.into() });
        assert!(
            !effects.iter().any(|effect| matches!(
                effect,
                Effect::EnsureDurable { cell: c, .. } | Effect::StopRuntime { cell: c, .. }
                if c == cell
            )),
            "policy eviction of {cell} starts no handoff past the ceiling: {effects:?}"
        );
    }
    assert_eq!(shell.state.handoffs_in_flight(), 2);
    shell.state.validate().expect("state invariant");
}

/// What was already under way when a drain begins can be more than a drain may
/// start. It is let through, and the drain starts nothing until it is less.
#[test]
fn a_drain_lets_more_evictions_finish_than_it_may_start() {
    let config = Config {
        max_releases: 1,
        ..config(3)
    };
    let mut shell = Shell::with_config(
        |effect| {
            matches!(
                effect,
                Effect::EnsureDurable { .. } | Effect::AdoptReleased { .. }
            )
        },
        config,
    );
    shell.start();
    for (request, cell) in [(1, "a"), (2, "b"), (3, "c")] {
        shell.serve(request, cell);
    }
    for cell in ["a", "b"] {
        shell.send(Event::Evict { cell: cell.into() });
    }
    shell.send(Event::ReleaseAll);
    assert_eq!(shell.state.handoffs_in_flight(), 2);
    // Each one that ends makes room for the next only below the limit.
    let mut most = 2;
    while !shell.held.is_empty() {
        let event = match shell.held.remove(0) {
            Effect::EnsureDurable { op, .. } => Event::DurabilityChecked { op, result: Ok(()) },
            Effect::AdoptReleased { op, .. } => Event::SuccessorAdopted {
                op,
                result: Err(Failure::Definite),
            },
            effect => unreachable!("{effect:?}"),
        };
        shell.send(event);
        let now = shell.state.handoffs_in_flight();
        assert!(now <= most.max(1), "{now} after {most}");
        most = now;
    }
    assert_eq!(most, 0);
    assert!(shell.state.residents().is_empty());
}

/// Shed a cell, then let a peer claim its record before the release
/// lands: the release is rejected and the cell parks `Dormant` with no
/// release in flight, ready for a balancing move.
fn park_dormant(shell: &mut Shell) {
    shell.serve(1, "a");
    shell.serve(2, "b");
    assert_eq!(shell.held.len(), 1, "admitting b sheds a");
    let epoch = shell.owners["a"].epoch;
    shell.owners.insert(
        "a".into(),
        OwnerRecord {
            node: Some("n1".into()),
            epoch,
            etag: "peer".into(),
        },
    );
    let held = std::mem::take(&mut shell.held);
    for effect in held {
        if let Some(reply) = shell.answer(&effect) {
            shell.send(reply);
        }
    }
}

/// A wake hint arrives for a dormant cell while a balancing move is
/// releasing it. The hint used to reactivate the cell mid-move, leaving
/// the handoff mark set outside the pipeline: `validate` failed. Hints
/// now wait for the release, as requests already do.
#[test]
fn a_wake_hint_waits_for_a_balancing_move() {
    let mut shell = Shell::new(1, |effect| matches!(effect, Effect::ReleaseOwner { .. }));
    shell.start();
    park_dormant(&mut shell);
    let effects = shell.send(Event::Rebalance { cells: 1 });
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::ReleaseOwner { cell, .. } if cell == "a")),
        "the balancing move releases a: {effects:?}"
    );

    let effects = shell.send(Event::WakeHint {
        cell: "a".into(),
        entry_ms: NOW_MS as i64,
        scope: WakeHintScope::Owned,
    });
    assert!(
        effects.is_empty(),
        "the hint waits for the move: {effects:?}"
    );
    shell.state.validate().expect("state invariant");
}

/// An alarm timer reaches a dormant cell while a balancing move is releasing
/// its record. In meln1k/cellDST the timer reactivated the cell mid-move, and
/// the late release reply then started an owner read over the newer lifecycle
/// (aa27bc5, seeds 477773 and 4839226). Cello already defers the timer on the
/// cell's `handoff` mark, so nothing here may wake the cell before the move
/// ends, and the deferred timer must still fire it afterwards.
#[test]
fn an_alarm_wake_waits_for_a_balancing_handoff() {
    // No alarm is worth keeping resident here, or neither the eviction nor
    // the balancing move would pick the cell; the due time stays inside the
    // node lease's lifetime.
    let mut shell = Shell::with_config(
        |effect| matches!(effect, Effect::ReleaseOwner { .. }),
        Config {
            alarm_resident_ms: 0,
            ..config(2)
        },
    );
    shell.start();
    shell.serve(1, "a");
    let due_ms = NOW_MS + 1_000;
    shell.observe_alarm("a", due_ms as i64);
    shell.send(Event::Evict { cell: "a".into() });
    assert_eq!(
        shell.state.phase("a"),
        Some(&cello_logic::Phase::Dormant { epoch: 1 })
    );

    let effects = shell.send(Event::Rebalance { cells: 1 });
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::ReleaseOwner { cell, .. } if cell == "a")),
        "the balancing move releases a: {effects:?}"
    );

    let alarm = shell
        .timers
        .iter()
        .rev()
        .find(|timer| matches!(timer, Timer::CellAlarm { cell, .. } if cell == "a"))
        .cloned()
        .expect("the armed alarm still has its timer");
    let effects = shell.send(Event::TimerFired {
        timer: alarm,
        now_ms: due_ms,
        now_mono_ms: MONO_MS + (due_ms - NOW_MS),
    });
    assert!(
        !effects.iter().any(|effect| matches!(
            effect,
            Effect::ReadOwner { cell, .. } | Effect::Restore { cell, .. }
                | Effect::StartRuntime { cell, .. }
                if cell == "a"
        )),
        "the alarm wake waits for the move: {effects:?}"
    );
    let deferred = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::ScheduleTimer {
                timer: Timer::CellAlarm { cell, generation },
                at_mono_ms,
            } if cell == "a" => Some((
                Timer::CellAlarm {
                    cell: cell.clone(),
                    generation: *generation,
                },
                *at_mono_ms,
            )),
            _ => None,
        })
        .unwrap_or_else(|| panic!("the deferred timer is kept: {effects:?}"));
    let deferred_wakes = shell
        .state
        .probes()
        .find(|(probe, _)| *probe == Probe::AlarmTimerDeferredForDrain)
        .map(|(_, count)| count);
    assert_eq!(
        deferred_wakes,
        Some(1),
        "the handoff defers the timer rather than dropping it"
    );

    // The release fails, so the move ends without an adoption.
    let Some(Effect::ReleaseOwner { op, cell, .. }) = shell.held.pop() else {
        panic!("expected a held release: {:?}", shell.held);
    };
    assert_eq!(cell, "a");
    shell.send(Event::OwnerReleased {
        op,
        result: Err(Failure::Definite),
    });
    // The deferred timer fires the alarm the move held back: a wake the
    // handoff only delayed is not a wake it lost.
    let effects = shell.send(Event::TimerFired {
        timer: deferred.0,
        now_ms: due_ms,
        now_mono_ms: deferred.1,
    });
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::ReadOwner { cell, .. } | Effect::Restore { cell, .. }
                | Effect::StartRuntime { cell, .. }
                if cell == "a"
        )),
        "the ended move wakes the alarm it deferred: {effects:?}"
    );
    shell.state.validate().expect("state invariant");
}

/// The node lease fences while a balancing move holds a dormant cell.
/// The fence used to leave the handoff mark set on the fenced cell:
/// `validate` failed. A fenced node moves nothing, so the fence now
/// clears the mark.
#[test]
fn a_fence_clears_a_balancing_handoff() {
    let mut shell = Shell::new(1, |effect| matches!(effect, Effect::ReleaseOwner { .. }));
    shell.start();
    park_dormant(&mut shell);
    shell.send(Event::Rebalance { cells: 1 });

    let fence = shell
        .timers
        .iter()
        .find(|timer| matches!(timer, Timer::NodeLeaseFence { .. }))
        .cloned()
        .expect("the held lease arms its fence");
    let effects = shell.send(Event::TimerFired {
        timer: fence,
        now_ms: NOW_MS + TTL_MS,
        now_mono_ms: MONO_MS + TTL_MS,
    });
    assert!(effects
        .iter()
        .any(|effect| matches!(effect, Effect::Halt { .. })));
    shell.state.validate().expect("state invariant");
}

/// A request's durability proof fails on a cell holding a regular socket.
/// The reset discards the runtime, and it used to drop the sockets only
/// once the stop landed: until then a stopping cell held a live
/// transport and `validate` failed. The sockets now go with the runtime.
#[test]
fn a_reset_drops_a_stopping_cell_s_sockets() {
    let mut shell = Shell::new(4, |effect| matches!(effect, Effect::AwaitDurable { .. }));
    shell.start();
    shell.serve(1, "a");
    shell.send(Event::WebSocketOpened {
        cell: "a".into(),
        websocket: 7,
        kind: WebSocketKind::Regular,
    });
    let effects = shell.send(Event::RequestAt {
        request: 2,
        cell: "a".into(),
        now_mono_ms: MONO_MS,
    });
    assert!(effects
        .iter()
        .any(|effect| matches!(effect, Effect::Complete { request: 2, .. })));
    shell.send(Event::OutputAt {
        request: 2,
        channel: Channel::Response,
        position: Some(1),
        observed: None,
        epoch: None,
        now_mono_ms: MONO_MS,
    });
    let proof = shell
        .held
        .iter()
        .find_map(|effect| match effect {
            Effect::AwaitDurable { op, .. } => Some(*op),
            _ => None,
        })
        .expect("the write waits for its proof");

    shell.hold = |_| false;
    shell.send(Event::DurableReached {
        op: proof,
        result: Err(Failure::Ambiguous),
        source: ProofSource::Bucket,
    });
    shell.state.validate().expect("state invariant");
}

/// A handler accepts a socket and its runtime is stopped at once, for its CPU
/// limit say. The news of the socket arrives after the stop began. The cell used
/// to take it: a stopping cell held a live transport and `validate` failed.
#[test]
fn a_stopping_cell_takes_no_late_socket() {
    for kind in [WebSocketKind::Regular, WebSocketKind::Outbound] {
        let mut shell = Shell::new(4, |effect| {
            matches!(
                effect,
                Effect::StopRuntime { .. } | Effect::CloseWebSocket { .. }
            )
        });
        shell.start();
        shell.serve(1, "a");
        shell.send(Event::RestartRuntime {
            cell: "a".into(),
            now: true,
        });
        let effects = shell.send(Event::WebSocketOpened {
            cell: "a".into(),
            websocket: 7,
            kind,
        });
        assert!(effects.iter().any(|effect| matches!(
            effect,
            Effect::CloseWebSocket {
                websocket: 7,
                leaves: true,
                ..
            }
        )));
        shell.state.validate().expect("state invariant");
    }
}

/// A hibernatable socket's event reaches a quiescing cell. It used to run
/// locally, keeping a swapping cell busy past its single forced cancel
/// until a gate it raised waited for the swap that waited for it: the
/// cell never swapped and stopped serving. The event now waits for the
/// restarted runtime like any request.
#[test]
fn a_hibernatable_socket_event_waits_on_a_quiescing_cell() {
    let mut shell = Shell::new(1, |_| false);
    shell.start();
    shell.serve(1, "a");
    shell.send(Event::WebSocketOpened {
        cell: "a".into(),
        websocket: 7,
        kind: WebSocketKind::Hibernatable,
    });
    // An unfinished request keeps the cell active, so the drain quiesces
    // it without starting its eviction.
    let effects = shell.send(Event::RequestAt {
        request: 2,
        cell: "a".into(),
        now_mono_ms: MONO_MS,
    });
    assert!(effects
        .iter()
        .any(|effect| matches!(effect, Effect::Complete { request: 2, .. })));
    shell.send(Event::ReleaseAll);

    let effects = shell.send(Event::WebSocketRequestAt {
        request: 3,
        cell: "a".into(),
        websocket: 7,
        now_ms: NOW_MS,
        now_mono_ms: MONO_MS,
    });
    assert!(
        !effects.iter().any(|effect| matches!(
            effect,
            Effect::Complete {
                request: 3,
                result: Ok(cello_logic::Route::Local)
            }
        )),
        "the hibernatable event waits for the restarted runtime: {effects:?}"
    );
    shell.state.validate().expect("state invariant");
}

/// A preserve retires a startup confirmation read that is still in
/// flight. It used to retire the owner read but leave the cell in the
/// confirmation set: `validate` failed. The preserve now settles the
/// confirmation too.
#[test]
fn a_preserve_settles_a_confirming_read() {
    let mut shell = Shell::new(4, |effect| matches!(effect, Effect::ReadOwner { .. }));
    shell.local_cells = vec![LocalCell {
        id: "c".into(),
        epoch: 3,
        live: false,
    }];
    shell.start();
    assert_eq!(shell.held.len(), 1, "the confirmation read is in flight");

    shell.send(Event::BeginPreserve);
    assert!(shell.state.ownership_confirmed());
    shell.state.validate().expect("state invariant");
}

/// Two cells' restores fail, so their folds never run and the acknowledged
/// tail stays unfolded on this node alone. The balancer and the drain used
/// to release such dormant records anyway, and the peer that claimed one
/// next restored from the bucket alone: the writes were gone. Both walks
/// now keep a cell whose last restore failed, and count the keep.
#[test]
fn a_drain_and_the_balancer_keep_a_cell_whose_fold_failed() {
    let mut shell = Shell::new(4, |_| false);
    shell.start();
    shell.serve(1, "a");
    shell.hold = |effect| matches!(effect, Effect::Restore { .. } | Effect::ReleaseOwner { .. });
    for (request, cell) in [(2, "b"), (3, "__Queue:q")] {
        shell.send(Event::RequestAt {
            request,
            cell: cell.into(),
            now_mono_ms: MONO_MS,
        });
    }
    for cell in ["b", "__Queue:q"] {
        let op = shell
            .held
            .iter()
            .find_map(|effect| match effect {
                Effect::Restore { op, cell: c, .. } if c == cell => Some(*op),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{cell} waits for its restore"));
        shell.send(Event::RestoreCompleted {
            op,
            result: Err(Failure::Ambiguous),
        });
    }

    let effects = shell.send(Event::Rebalance { cells: 2 });
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::ReleaseOwner { .. })),
        "the balancer keeps cells whose fold failed: {effects:?}"
    );
    let kept = shell
        .state
        .probes()
        .find(|(probe, _)| *probe == Probe::DormantKeptUnfolded)
        .map(|(_, count)| count);
    assert_eq!(kept, Some(1), "the keep is counted");

    let effects = shell.send(Event::ReleaseAll);
    assert!(
        !effects.iter().any(|effect| matches!(
            effect,
            Effect::ReleaseOwner { cell, .. } if cell == "b" || cell == "__Queue:q"
        )),
        "the drain keeps cells whose fold failed: {effects:?}"
    );
    shell.state.validate().expect("state invariant");
}

/// A takeover of a cell whose owner's lease expired without opening a log.
/// That session can still believe it holds the lease, by its own clock or
/// through a renewal that lands late, and open a log through a renewal
/// whose etag still matches; its fleet proofs then acknowledge writes into
/// the superseded epoch. The claim must wait for recovery, which seals the
/// absent log and so moves the etag (seeds 863, 9258, 15037).
#[test]
fn a_takeover_seals_a_lease_that_never_opened_a_log() {
    let mut shell = Shell::new(2, |effect| {
        matches!(
            effect,
            Effect::ReadNodeLease { .. } | Effect::RecoverNodeLog { .. }
        )
    });
    shell.start();
    shell.hears_the_peer_clock_at(PEER_CLOCK.until_ms);
    shell.owners.insert(
        "c".into(),
        OwnerRecord {
            node: Some("n1".into()),
            epoch: 3,
            etag: "owned".into(),
        },
    );
    shell.send(Event::RequestAt {
        request: 1,
        cell: "c".into(),
        now_mono_ms: MONO_MS,
    });
    let Some(Effect::ReadNodeLease { op, .. }) = shell.held.pop() else {
        panic!("expected a lease read: {:?}", shell.held);
    };
    let effects = shell.send(Event::NodeLeaseRead {
        op,
        now_ms: NOW_MS,
        result: Ok(Some(NodeLeaseRecord {
            node: "n1".into(),
            addr: "n1".into(),
            expires_ms: NOW_MS - 1,
            clock: PEER_CLOCK,
            peer_protocol: 1,
            generation: "g1".into(),
            log_state: None,
            etag: "lease-n1".into(),
        })),
    });
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::CasOwner { .. })),
        "claimed before recovery: {effects:?}"
    );
    let Some(Effect::RecoverNodeLog { op, .. }) = shell.held.pop() else {
        panic!("expected node-log recovery: {effects:?}");
    };
    let effects = shell.send(Event::NodeLogRecovered { op, result: Ok(()) });
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::CasOwner {
                epoch: 4,
                takeover: true,
                ..
            }
        )),
        "{effects:?}"
    );
}

/// The lease of "n1" as this node reads it, by its wall clock long over.
fn read_expired_lease(
    shell: &mut Shell,
    clock: LeaseClock,
    log_state: Option<cello_logic::log_tier::LogState>,
) -> Vec<Effect> {
    let Some(Effect::ReadNodeLease { op, .. }) = shell.held.pop() else {
        panic!("expected a lease read: {:?}", shell.held);
    };
    shell.send(Event::NodeLeaseRead {
        op,
        now_ms: NOW_MS,
        result: Ok(Some(NodeLeaseRecord {
            node: "n1".into(),
            addr: "n1".into(),
            expires_ms: NOW_MS - 60_000,
            clock,
            peer_protocol: 1,
            generation: "g1".into(),
            log_state,
            etag: "lease-n1".into(),
        })),
    })
}

fn shell_that_asks_for_a_cell_of_n1() -> Shell {
    let mut shell = Shell::new(2, |effect| {
        matches!(
            effect,
            Effect::ReadNodeLease { .. } | Effect::RecoverNodeLog { .. }
        )
    });
    shell.start();
    shell.owners.insert(
        "c".into(),
        OwnerRecord {
            node: Some("n1".into()),
            epoch: 3,
            etag: "owned".into(),
        },
    );
    shell
}

fn ask(shell: &mut Shell) {
    shell.send(Event::RequestAt {
        request: 1,
        cell: "c".into(),
        now_mono_ms: MONO_MS,
    });
}

/// This node's wall clock jumped ahead, so every lease in the fleet looks
/// over. Fail-before: the claim followed at once, and the owner went on
/// answering reads from a state its successor had already replaced. A sealed
/// log is no excuse: it stops the owner's writes, not its reads.
#[test]
fn a_wall_clock_alone_takes_nothing_over() {
    for log_state in [None, Some(cello_logic::log_tier::LogState::Sealed)] {
        let mut shell = shell_that_asks_for_a_cell_of_n1();
        ask(&mut shell);
        let effects = read_expired_lease(&mut shell, PEER_CLOCK, log_state);
        let due = effects
            .iter()
            .find_map(|effect| match effect {
                Effect::ScheduleTimer {
                    timer: Timer::OwnerLogRecoveryRetry { .. },
                    at_mono_ms,
                } => Some(*at_mono_ms),
                _ => None,
            })
            .expect("waits for the proof");
        assert!((MONO_MS + TTL_MS..MONO_MS + TTL_MS + 100).contains(&due));
        assert!(
            !effects.iter().any(|effect| matches!(
                effect,
                Effect::RecoverNodeLog { .. } | Effect::CasOwner { .. }
            )),
            "nothing proves the owner stopped: {effects:?}"
        );
        // Untouched for a whole lease: now it is over.
        let timer = shell.timers.pop().expect("the wait is armed");
        assert!(matches!(timer, Timer::OwnerLogRecoveryRetry { .. }));
        shell.send(Event::TimerFired {
            timer,
            now_ms: NOW_MS,
            now_mono_ms: due,
        });
        let effects = read_expired_lease(&mut shell, PEER_CLOCK, log_state);
        assert!(
            effects.iter().any(|effect| matches!(
                effect,
                Effect::RecoverNodeLog { .. } | Effect::CasOwner { .. }
            )),
            "the owner is gone: {effects:?}"
        );
    }
}

/// The same jump, and the owner has said what its own clock reads: it is alive
/// with most of its lease left, so the request goes there without a wait.
#[test]
fn a_peer_known_to_be_alive_is_routed_to_whatever_the_wall_clock_says() {
    let mut shell = shell_that_asks_for_a_cell_of_n1();
    shell.hears_the_peer_clock_at(PEER_CLOCK.until_ms - TTL_MS + 1_000);
    ask(&mut shell);
    let effects = read_expired_lease(&mut shell, PEER_CLOCK, None);
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::Complete {
                request: 1,
                result: Ok(cello_logic::Route::Remote { .. }),
            }
        )),
        "{effects:?}"
    );
}

/// A wake-maintenance coverage confirmation lands while a policy
/// eviction is proving durability. The alarm matches the one the core
/// already holds, so the report is maintenance finishing, not new
/// demand: it used to cancel the eviction, which the policy then
/// re-emitted while the cell had no pin. The eviction now runs on.
#[test]
fn a_coverage_confirmation_does_not_cancel_an_eviction() {
    let mut shell = Shell::new(2, |effect| matches!(effect, Effect::EnsureDurable { .. }));
    shell.start();
    shell.serve(1, "a");
    // Past the imminence window, or the policy eviction is refused.
    let at_ms = NOW_MS as i64 + 7_200_000;
    shell.observe_alarm("a", at_ms);
    let effects = shell.send(Event::Evict { cell: "a".into() });
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::EnsureDurable { cell, .. } if cell == "a")),
        "the policy eviction proves durability: {effects:?}"
    );

    // Maintenance confirms the installation the core already holds.
    shell.observe_alarm("a", at_ms);
    let cancelled = shell
        .state
        .probes()
        .find(|(probe, _)| *probe == Probe::AlarmCancelledEviction)
        .map(|(_, count)| count);
    assert_eq!(cancelled, Some(0), "coverage alone cancels no eviction");

    // The eviction is still proving: answering its held proof stops
    // the runtime instead of reaching a retired operation.
    let held = std::mem::take(&mut shell.held);
    shell.hold = |_| false;
    let mut stopped = false;
    for effect in held {
        if let Some(reply) = shell.answer(&effect) {
            stopped |= shell
                .send(reply)
                .iter()
                .any(|effect| matches!(effect, Effect::StopRuntime { cell, .. } if cell == "a"));
        }
    }
    assert!(stopped, "the eviction runs on after the confirmation");
    shell.state.validate().expect("state invariant");
}

/// A covered observation that moves the alarm still rescues the cell:
/// only coverage-only confirmations skip the eviction cancel.
#[test]
fn a_covered_alarm_change_still_cancels_an_eviction() {
    let mut shell = Shell::new(2, |effect| matches!(effect, Effect::EnsureDurable { .. }));
    shell.start();
    shell.serve(1, "a");
    let at_ms = NOW_MS as i64 + 7_200_000;
    shell.observe_alarm("a", at_ms);
    let effects = shell.send(Event::Evict { cell: "a".into() });
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::EnsureDurable { cell, .. } if cell == "a")),
        "the policy eviction proves durability: {effects:?}"
    );

    shell.observe_alarm("a", at_ms + 60_000);
    let cancelled = shell
        .state
        .probes()
        .find(|(probe, _)| *probe == Probe::AlarmCancelledEviction)
        .map(|(_, count)| count);
    assert_eq!(cancelled, Some(1), "a moved alarm still cancels");

    // The proof now reaches a retired operation: no stop follows.
    let held = std::mem::take(&mut shell.held);
    shell.hold = |_| false;
    let mut stopped = false;
    for effect in held {
        if let Some(reply) = shell.answer(&effect) {
            stopped |= shell
                .send(reply)
                .iter()
                .any(|effect| matches!(effect, Effect::StopRuntime { cell, .. } if cell == "a"));
        }
    }
    assert!(!stopped, "the cancelled eviction stops nothing");
    shell.state.validate().expect("state invariant");
}

/// Route one request per position on cell "a" and hold each response at the
/// output gate, so every request owns an open barrier waiting on its proof.
fn open_gated_writes(shell: &mut Shell, positions: &[u64]) {
    for (index, position) in positions.iter().enumerate() {
        let request = index as u64 + 1;
        shell.send(Event::RequestAt {
            request,
            cell: "a".into(),
            now_mono_ms: MONO_MS,
        });
        shell.send(Event::OutputAt {
            request,
            channel: Channel::Response,
            position: Some(*position),
            observed: None,
            epoch: None,
            now_mono_ms: MONO_MS,
        });
    }
}

/// Find the held durability gate proving `position`.
fn held_gate_op_for_position(held: &[Effect], position: u64) -> u64 {
    held.iter()
        .find_map(|effect| match effect {
            Effect::AwaitDurable {
                op, position: p, ..
            } if *p == position => Some(*op),
            _ => None,
        })
        .expect("the write waits for its proof")
}

/// Hold every durability proof and ownership read, so the test drives the
/// bucket-posture acknowledgement interleaving by hand.
fn bucket_gate_shell() -> Shell {
    Shell::new(4, |effect| {
        matches!(
            effect,
            Effect::AwaitDurable { .. } | Effect::VerifyOwnership { .. }
        )
    })
}

/// Prove one gate and append the effects the proof produced.
fn prove_gate(shell: &mut Shell, seen: &mut Vec<Effect>, position: u64) {
    let op = held_gate_op_for_position(&shell.held, position);
    seen.extend(shell.send(Event::DurableReached {
        op,
        result: Ok(position),
        source: ProofSource::Bucket,
    }));
}

fn verify_reads(seen: &[Effect]) -> Vec<u64> {
    seen.iter()
        .filter_map(|effect| match effect {
            Effect::VerifyOwnership { op, .. } => Some(*op),
            _ => None,
        })
        .collect()
}

/// Concurrent bucket-proof gates on one cell share a single ownership read:
/// the first proof to land opens the round, and every gate at or below its
/// cover joins it instead of issuing a read of its own.
#[test]
fn bucket_proof_gates_share_one_ownership_read() {
    const N: u64 = 8;
    let mut shell = bucket_gate_shell();
    shell.start();
    open_gated_writes(&mut shell, &(1..=N).collect::<Vec<_>>());
    // Proofs land largest-first, so the first one covers every gate and the
    // round never grows a queue.
    let mut seen = Vec::new();
    for position in (1..=N).rev() {
        prove_gate(&mut shell, &mut seen, position);
    }
    let reads = verify_reads(&seen);
    assert_eq!(
        reads.len(),
        1,
        "eight proven gates share one read: {seen:?}"
    );
    let released = shell.send(Event::OwnershipVerified {
        op: reads[0],
        result: Ok(()),
    });
    for request in 1..=N {
        assert!(
            released.iter().any(|effect| matches!(
                effect,
                Effect::Release {
                    request: r,
                    result: Ok(()),
                    ..
                } if *r == request
            )),
            "write {request} is acknowledged after the shared read: {released:?}"
        );
    }
    let joined = shell
        .state
        .probes()
        .find(|(probe, _)| *probe == Probe::GateJoinedVerifyRound)
        .map(|(_, count)| count);
    assert_eq!(joined, Some(N - 1), "every later gate joined the round");
    let proven = shell
        .state
        .probes()
        .find(|(probe, _)| *probe == Probe::GateProvenByBucket)
        .map(|(_, count)| count);
    assert_eq!(proven, Some(1), "one read proves every gate");
    shell.state.validate().expect("state invariant");
}

/// A gate past the in-flight read's cover does not join it: it issues its own
/// read at once instead of waiting for the first to finish, so sharing adds
/// no latency. Each read releases only the gates it answers, in either
/// completion order.
#[test]
fn a_gate_past_the_in_flight_read_gets_its_own_round() {
    let mut shell = bucket_gate_shell();
    shell.start();
    open_gated_writes(&mut shell, &[1, 2]);
    let mut seen = Vec::new();
    prove_gate(&mut shell, &mut seen, 1);
    let first = verify_reads(&seen);
    assert_eq!(first.len(), 1, "the first proof opens a round: {seen:?}");
    prove_gate(&mut shell, &mut seen, 2);
    let reads = verify_reads(&seen);
    assert_eq!(
        reads.len(),
        2,
        "the past-cover gate reads at once instead of queueing: {seen:?}"
    );
    let second = held_gate_op_for_position(&shell.held, 2);
    assert_eq!(
        reads[1], second,
        "the second read answers the past-cover gate"
    );
    shell.state.validate().expect("state invariant");
    let seen = shell.send(Event::OwnershipVerified {
        op: reads[1],
        result: Ok(()),
    });
    assert!(
        seen.iter().any(|effect| matches!(
            effect,
            Effect::Release {
                request: 2,
                result: Ok(()),
                ..
            }
        )),
        "the second read releases its gate: {seen:?}"
    );
    assert!(
        !seen
            .iter()
            .any(|effect| matches!(effect, Effect::Release { request: 1, .. })),
        "the first gate still waits for the read issued after its proof: {seen:?}"
    );
    let seen = shell.send(Event::OwnershipVerified {
        op: reads[0],
        result: Ok(()),
    });
    assert!(
        seen.iter().any(|effect| matches!(
            effect,
            Effect::Release {
                request: 1,
                result: Ok(()),
                ..
            }
        )),
        "the first read releases its gate: {seen:?}"
    );
    shell.state.validate().expect("state invariant");
}

/// A read's cover is its issuing gate's own position, not the `durable` the
/// proof reported. A proof reporting more than its gate's position names no
/// capture of later commits, so a later gate must not join the read it
/// triggered.
#[test]
fn a_reported_watermark_does_not_widen_a_read_cover() {
    let mut shell = bucket_gate_shell();
    shell.start();
    open_gated_writes(&mut shell, &[1, 2]);
    let op = held_gate_op_for_position(&shell.held, 1);
    let mut seen = shell.send(Event::DurableReached {
        op,
        result: Ok(5),
        source: ProofSource::Bucket,
    });
    prove_gate(&mut shell, &mut seen, 2);
    assert_eq!(
        verify_reads(&seen).len(),
        2,
        "the later gate reads for itself: {seen:?}"
    );
    shell.state.validate().expect("state invariant");
}

/// A refused ownership read fails every gate it answered and resets the
/// cell; a stale result after the reset releases nothing.
#[test]
fn a_refused_read_fails_every_joined_gate_and_resets() {
    let mut shell = bucket_gate_shell();
    shell.start();
    open_gated_writes(&mut shell, &[1, 2, 3]);
    let mut seen = Vec::new();
    for position in [3, 2, 1] {
        prove_gate(&mut shell, &mut seen, position);
    }
    let reads = verify_reads(&seen);
    assert_eq!(reads.len(), 1, "the joined gates share one read: {seen:?}");
    let seen = shell.send(Event::OwnershipVerified {
        op: reads[0],
        result: Err(Failure::Definite),
    });
    for request in 1..=3 {
        assert!(
            seen.iter().any(|effect| matches!(
                effect,
                Effect::Release {
                    request: r,
                    result: Err(RequestError::DurabilityUnproven),
                    ..
                } if *r == request
            )),
            "write {request} fails after the refused read: {seen:?}"
        );
    }
    assert!(
        seen.iter()
            .any(|effect| matches!(effect, Effect::StopRuntime { cell, .. } if cell == "a")),
        "the refused read resets the cell: {seen:?}"
    );
    let refused = shell
        .state
        .probes()
        .find(|(probe, _)| *probe == Probe::GateOwnershipRefused)
        .map(|(_, count)| count);
    assert_eq!(refused, Some(1), "the refused round is counted once");
    // A stale result after the reset releases nothing.
    let seen = shell.send(Event::OwnershipVerified {
        op: reads[0],
        result: Err(Failure::Definite),
    });
    assert!(
        !seen
            .iter()
            .any(|effect| matches!(effect, Effect::Release { .. })),
        "the stale read result releases nothing: {seen:?}"
    );
    let swept = held_gate_op_for_position(&shell.held, 1);
    let seen = shell.send(Event::DurableReached {
        op: swept,
        result: Ok(1),
        source: ProofSource::Bucket,
    });
    assert!(
        !seen
            .iter()
            .any(|effect| matches!(effect, Effect::Release { .. })),
        "a proof for a swept gate releases nothing: {seen:?}"
    );
    shell.state.validate().expect("state invariant");
}

/// A write at a position a verified proof already covers releases with no
/// new proof and no read; a write at a newer position still waits for its
/// own.
#[test]
fn a_write_at_a_verified_position_releases_without_a_new_read() {
    let mut shell = bucket_gate_shell();
    shell.start();
    open_gated_writes(&mut shell, &[5]);
    let mut seen = Vec::new();
    prove_gate(&mut shell, &mut seen, 5);
    let reads = verify_reads(&seen);
    assert_eq!(reads.len(), 1, "the proof opens a round: {seen:?}");
    shell.send(Event::OwnershipVerified {
        op: reads[0],
        result: Ok(()),
    });
    // A write the verified proof already covered releases at once.
    shell.send(Event::RequestAt {
        request: 2,
        cell: "a".into(),
        now_mono_ms: MONO_MS,
    });
    let seen = shell.send(Event::OutputAt {
        request: 2,
        channel: Channel::Response,
        position: Some(3),
        observed: None,
        epoch: None,
        now_mono_ms: MONO_MS,
    });
    assert!(
        seen.iter().any(|effect| matches!(
            effect,
            Effect::Release {
                request: 2,
                result: Ok(()),
                ..
            }
        )),
        "the covered write releases at once: {seen:?}"
    );
    assert!(
        !seen
            .iter()
            .any(|effect| matches!(effect, Effect::AwaitDurable { .. })),
        "the covered write proves nothing anew: {seen:?}"
    );
    let fast = shell
        .state
        .probes()
        .find(|(probe, _)| *probe == Probe::GateReleasedProven)
        .map(|(_, count)| count);
    assert_eq!(fast, Some(1), "the fast path is counted");
    // A write past the verified position still waits for its own proof.
    shell.send(Event::RequestAt {
        request: 3,
        cell: "a".into(),
        now_mono_ms: MONO_MS,
    });
    let seen = shell.send(Event::OutputAt {
        request: 3,
        channel: Channel::Response,
        position: Some(6),
        observed: None,
        epoch: None,
        now_mono_ms: MONO_MS,
    });
    assert!(
        seen.iter()
            .any(|effect| matches!(effect, Effect::AwaitDurable { position: 6, .. })),
        "the newer write waits for its proof: {seen:?}"
    );
    assert!(
        !seen
            .iter()
            .any(|effect| matches!(effect, Effect::Release { request: 3, .. })),
        "the newer write is not released: {seen:?}"
    );
    shell.state.validate().expect("state invariant");
}

/// A live owner lease that still names the cell's owner routes remotely: the
/// core never claims a cell — and never runs the takeover interlock — while
/// the owner is alive. A single-cell takeover from a live donor is refused
/// here, not folded: the fold only runs after whole-session recovery fences
/// the donor (see `NodeLogManager::recover_serial`). Fail-before:
/// claiming on a live lease routes `Local` (or emits `RecoverNodeLog`) here.
#[test]
fn a_live_matching_owner_lease_routes_remote_without_a_claim() {
    let mut shell = Shell::new(2, |effect| matches!(effect, Effect::ReadNodeLease { .. }));
    shell.start();
    shell.owners.insert(
        "c".into(),
        OwnerRecord {
            node: Some("n1".into()),
            epoch: 3,
            etag: "owned".into(),
        },
    );
    shell.send(Event::RequestAt {
        request: 1,
        cell: "c".into(),
        now_mono_ms: MONO_MS,
    });
    let Some(Effect::ReadNodeLease { op, .. }) = shell.held.pop() else {
        panic!("expected a lease read: {:?}", shell.held);
    };
    let effects = shell.send(Event::NodeLeaseRead {
        op,
        now_ms: NOW_MS,
        result: Ok(Some(NodeLeaseRecord {
            node: "n1".into(),
            addr: "n1".into(),
            expires_ms: NOW_MS + TTL_MS,
            clock: Default::default(),
            peer_protocol: 1,
            generation: "g1".into(),
            log_state: None,
            etag: "lease-n1".into(),
        })),
    });
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::Complete {
                request: 1,
                result: Ok(cello_logic::Route::Remote { .. }),
            }
        )),
        "a live matching owner routes remote: {effects:?}"
    );
    assert!(
        !effects.iter().any(|effect| matches!(
            effect,
            Effect::RecoverNodeLog { .. } | Effect::CasOwner { .. }
        )),
        "no claim and no takeover interlock while the owner is live: {effects:?}"
    );
    shell.state.validate().expect("state invariant");
}

/// Upstream #264: every contested renewal funnels through a readback, and a
/// readback that hangs on a stalled store used to wedge every renewal until
/// the fence timer — even with proven headroom left — because the read
/// carried no bound for the shell to enforce. The renewal readback now
/// carries the prior record's peer-visible expiry; the initial acquisition
/// (no prior authority) stays unbounded. Fail-before: the readback carried
/// no expiry, so the shell could not bound it.
#[test]
fn a_renewal_readback_carries_the_authority_bound() {
    let mut shell = Shell::new(4, |_| false);
    shell.start();
    shell.hold = |effect| {
        matches!(
            effect,
            Effect::CasNodeLease { .. } | Effect::ReadSelfNodeLease { .. }
        )
    };
    let renew = shell
        .timers
        .iter()
        .find(|timer| matches!(timer, Timer::NodeLeaseRenew { .. }))
        .cloned()
        .expect("the held lease arms its renew timer");
    shell.send(Event::TimerFired {
        timer: renew,
        now_ms: NOW_MS,
        now_mono_ms: MONO_MS,
    });
    let (cas_op, prior_expires) = match shell.held.as_slice() {
        [Effect::CasNodeLease { op, record, .. }] => (*op, record.expires_ms),
        held => panic!("the renew timer issues one lease CAS: {held:?}"),
    };
    shell.send(Event::NodeLeaseCasCompleted {
        op: cas_op,
        now_mono_ms: MONO_MS,
        result: Err(Failure::Ambiguous),
        stamped_log_state: None,
    });
    let bound = shell
        .held
        .iter()
        .find_map(|effect| match effect {
            Effect::ReadSelfNodeLease {
                authority_expires_ms,
                ..
            } => Some(*authority_expires_ms),
            _ => None,
        })
        .expect("an ambiguous renewal reads back");
    assert_eq!(
        bound,
        Some(prior_expires),
        "the readback carries the prior expiry so the shell can bound it"
    );
    shell.state.validate().expect("state invariant");
}

/// An ingress-only node (`max_resident = 0`) that receives demand for a
/// cell whose owner died must look for fleet capacity instead of taking the
/// cell over itself. It used to park the request behind a residency slot it
/// could never free and fail `CapacityExhausted` at the deadline, even with
/// a healthy peer idle (denoland/celld#263).
#[test]
fn a_zero_capacity_node_hands_a_dead_owners_cell_to_a_peer() {
    let mut shell = Shell::new(0, |effect| {
        matches!(
            effect,
            Effect::ReadNodeLease { .. } | Effect::ReadCapacityPeers { .. }
        )
    });
    shell.start();
    shell.hears_the_peer_clock_at(PEER_CLOCK.until_ms);
    shell.owners.insert(
        "c".into(),
        OwnerRecord {
            node: Some("n1".into()),
            epoch: 3,
            etag: "owned".into(),
        },
    );
    shell.send(Event::RequestAt {
        request: 1,
        cell: "c".into(),
        now_mono_ms: MONO_MS,
    });
    // The owner is dead and its log is already sealed, so there is no
    // recovery detour: the core must ask the fleet for room.
    let Some(Effect::ReadNodeLease { op, .. }) = shell.held.pop() else {
        panic!("expected a lease read: {:?}", shell.held);
    };
    let effects = shell.send(Event::NodeLeaseRead {
        op,
        now_ms: NOW_MS,
        result: Ok(Some(NodeLeaseRecord {
            node: "n1".into(),
            addr: "n1".into(),
            expires_ms: NOW_MS - 1,
            clock: PEER_CLOCK,
            peer_protocol: 1,
            generation: "g1".into(),
            log_state: Some(cello_logic::log_tier::LogState::Sealed),
            etag: "lease-n1".into(),
        })),
    });
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::ReadCapacityPeers { .. })),
        "no capacity lookup for a takeover with no local room: {effects:?}"
    );
    assert!(
        !effects.iter().any(|effect| matches!(
            effect,
            Effect::ScheduleTimer {
                timer: Timer::QueuedActivation { .. },
                ..
            }
        )),
        "the request must not park behind a slot that never frees: {effects:?}"
    );
    let Some(Effect::ReadCapacityPeers { op, .. }) = shell.held.pop() else {
        panic!("expected a capacity lookup: {:?}", shell.held);
    };
    let effects = shell.send(Event::CapacityPeersRead {
        op,
        now_ms: NOW_MS,
        result: Ok(vec![cello_logic::CapacityPeer {
            node: "n2".into(),
            addr: "n2".into(),
            probe_public_key: String::new(),
            expires_ms: NOW_MS + TTL_MS,
            peer_protocol: 1,
            sampled_ms: NOW_MS,
            owned_cells: Some(0),
            placement_weight: None,
            bucket_format: None,
            resident_cells: 0,
            host_websockets: 0,
            rss_bytes: 0,
            in_use_bytes: None,
            pressured: false,
            memory_headroom: Some(true),
            restoring: 0,
            paced_handoff: false,
            rebalance_paused: false,
            draining: false,
        }]),
    });
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::Complete {
                request: 1,
                result: Ok(cello_logic::Route::Remote { node, .. }),
            } if node == "n2"
        )),
        "the request must route to the peer with room: {effects:?}"
    );
}

/// A restored overdue alarm must not hot-loop a cell whose runtime will not
/// start. The failed start drops the in-process arming the restore seeded,
/// so the timer's fire finds no alarm instead of reactivating the cell for
/// another restore-then-fail cycle without application traffic
/// (denoland/celld#276).
#[test]
fn a_failed_start_disarms_the_restored_alarm() {
    let mut shell = Shell::new(2, |effect| {
        matches!(effect, Effect::Restore { .. } | Effect::StartRuntime { .. })
    });
    shell.start();
    shell.owners.insert(
        "c".into(),
        OwnerRecord {
            node: Some("n0".into()),
            epoch: 1,
            etag: "owned".into(),
        },
    );
    shell.send(Event::RequestAt {
        request: 1,
        cell: "c".into(),
        now_mono_ms: MONO_MS,
    });
    let Some(Effect::Restore { op, .. }) = shell.held.pop() else {
        panic!("expected a restore: {:?}", shell.held);
    };
    let effects = shell.send(Event::RestoreCompleted {
        op,
        result: Ok(cello_logic::RestoreOutcome {
            restored: true,
            alarm: Some(cello_logic::RestoredAlarm {
                at_ms: NOW_MS as i64 - 1_000,
                covered: true,
            }),
        }),
    });
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::StartRuntime { .. })),
        "a restored cell must start: {effects:?}"
    );
    let Some(Effect::StartRuntime { op, .. }) = shell.held.pop() else {
        panic!("expected a runtime start: {:?}", shell.held);
    };
    let effects = shell.send(Event::RuntimeStarted {
        op,
        isolate: None,
        generation: 0,
        result: Err(cello_logic::Failure::Definite),
    });
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::Complete {
                request: 1,
                result: Err(RequestError::RuntimeFailed),
            }
        )),
        "the request must fail with the start: {effects:?}"
    );
    let Some(timer) = shell.timers.iter().find_map(|timer| match timer {
        Timer::CellAlarm { cell, generation } if cell == "c" => Some(Timer::CellAlarm {
            cell: cell.clone(),
            generation: *generation,
        }),
        _ => None,
    }) else {
        panic!("the restored alarm must have scheduled a timer");
    };
    let effects = shell.send(Event::TimerFired {
        timer,
        now_ms: NOW_MS,
        now_mono_ms: MONO_MS,
    });
    assert!(
        !effects.iter().any(|effect| matches!(
            effect,
            Effect::ReadOwner { .. } | Effect::Restore { .. } | Effect::StartRuntime { .. }
        )),
        "a failed start must not reactivate on its restored alarm: {effects:?}"
    );
}

/// A failed start must not lose an uncovered restored alarm. No wake entry
/// exists for the scan to find, so the core re-arms the timer at scan pace:
/// the bumped generation retires the restore's immediate timer, and the new
/// timer reactivates the cell once per backoff. A second failure reschedules
/// again instead of storming.
#[test]
fn a_failed_start_rearms_the_uncovered_restored_alarm_at_scan_pace() {
    let mut shell = Shell::new(2, |effect| {
        matches!(effect, Effect::Restore { .. } | Effect::StartRuntime { .. })
    });
    shell.start();
    shell.owners.insert(
        "c".into(),
        OwnerRecord {
            node: Some("n0".into()),
            epoch: 1,
            etag: "owned".into(),
        },
    );
    shell.send(Event::RequestAt {
        request: 1,
        cell: "c".into(),
        now_mono_ms: MONO_MS,
    });
    let Some(Effect::Restore { op, .. }) = shell.held.pop() else {
        panic!("expected a restore: {:?}", shell.held);
    };
    let effects = shell.send(Event::RestoreCompleted {
        op,
        result: Ok(cello_logic::RestoreOutcome {
            restored: true,
            alarm: Some(cello_logic::RestoredAlarm {
                at_ms: NOW_MS as i64 - 1_000,
                covered: false,
            }),
        }),
    });
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::StartRuntime { .. })),
        "a restored cell must start: {effects:?}"
    );
    let Some(Effect::StartRuntime { op, .. }) = shell.held.pop() else {
        panic!("expected a runtime start: {:?}", shell.held);
    };
    let effects = shell.send(Event::RuntimeStarted {
        op,
        isolate: None,
        generation: 0,
        result: Err(cello_logic::Failure::Definite),
    });
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::Complete {
                request: 1,
                result: Err(RequestError::RuntimeFailed),
            }
        )),
        "the request must fail with the start: {effects:?}"
    );
    // The restore's immediate timer plus the rearmed backoff one, waiting
    // out the scan-pace backoff instead of firing at once.
    let cell_timers: Vec<Timer> = shell
        .timers
        .iter()
        .filter(|timer| matches!(timer, Timer::CellAlarm { cell, .. } if cell == "c"))
        .cloned()
        .collect();
    assert_eq!(
        cell_timers.len(),
        2,
        "a failed start re-arms the uncovered alarm: {:?}",
        shell.timers
    );
    assert_eq!(
        shell.timer_at_mono[shell.timers.len() - 1],
        MONO_MS + 60_000,
        "the re-armed timer waits out the scan-pace backoff"
    );
    // The restore's immediate timer is retired: firing it reactivates
    // nothing.
    let effects = shell.send(Event::TimerFired {
        timer: cell_timers[0].clone(),
        now_ms: NOW_MS,
        now_mono_ms: MONO_MS,
    });
    assert!(
        !effects.iter().any(|effect| matches!(
            effect,
            Effect::ReadOwner { .. } | Effect::Restore { .. } | Effect::StartRuntime { .. }
        )),
        "the retired immediate timer must not reactivate: {effects:?}"
    );
    // The rearmed timer reactivates the cell without new traffic.
    let effects = shell.send(Event::TimerFired {
        timer: cell_timers[1].clone(),
        now_ms: NOW_MS,
        now_mono_ms: MONO_MS,
    });
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::ReadOwner { .. } | Effect::Restore { .. } | Effect::StartRuntime { .. }
        )),
        "the rearmed timer must reactivate the cell: {effects:?}"
    );
    // Complete the retry's restore and fail its start the same way: a second
    // failure reschedules at the same pace instead of storming.
    let Some(Effect::Restore { op, .. }) = shell.held.pop() else {
        panic!("expected a restore on the retry: {:?}", shell.held);
    };
    let effects = shell.send(Event::RestoreCompleted {
        op,
        result: Ok(cello_logic::RestoreOutcome {
            restored: true,
            alarm: Some(cello_logic::RestoredAlarm {
                at_ms: NOW_MS as i64 - 1_000,
                covered: false,
            }),
        }),
    });
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::StartRuntime { .. })),
        "a restored cell must start: {effects:?}"
    );
    let Some(Effect::StartRuntime { op, .. }) = shell.held.pop() else {
        panic!("expected a runtime restart: {:?}", shell.held);
    };
    shell.send(Event::RuntimeStarted {
        op,
        isolate: None,
        generation: 0,
        result: Err(cello_logic::Failure::Definite),
    });
    // The restore's immediate timer, the first re-arm, its scan-pace retry,
    // the retry's own restore timer, and the second re-arm: every older
    // timer stays retired and exactly one new generation waits.
    let cell_timers: Vec<Timer> = shell
        .timers
        .iter()
        .filter(|timer| matches!(timer, Timer::CellAlarm { cell, .. } if cell == "c"))
        .cloned()
        .collect();
    assert_eq!(
        cell_timers.len(),
        5,
        "each failure retires its timer and waits once: {:?}",
        shell.timers
    );
    assert_eq!(
        shell.timer_at_mono[shell.timers.len() - 1],
        MONO_MS + 60_000,
        "the second re-arm waits out the same backoff"
    );
    for stale in &cell_timers[..4] {
        let effects = shell.send(Event::TimerFired {
            timer: stale.clone(),
            now_ms: NOW_MS,
            now_mono_ms: MONO_MS,
        });
        assert!(
            !effects.iter().any(|effect| matches!(
                effect,
                Effect::ReadOwner { .. } | Effect::Restore { .. } | Effect::StartRuntime { .. }
            )),
            "a retired timer must never reactivate: {effects:?}"
        );
    }
    let effects = shell.send(Event::TimerFired {
        timer: cell_timers[4].clone(),
        now_ms: NOW_MS,
        now_mono_ms: MONO_MS,
    });
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::ReadOwner { .. } | Effect::Restore { .. } | Effect::StartRuntime { .. }
        )),
        "the latest re-armed timer must reactivate the cell: {effects:?}"
    );
}

/// Once retirement confirms a `.cron` class is gone, the core drops the
/// cell's in-process alarm. An uncovered alarm on an unstartable class would
/// otherwise re-arm at the failed-start backoff on every retry, forever
/// (denoland/celld#381).
#[test]
fn retiring_a_removed_cron_class_drops_the_uncovered_alarm() {
    let cell = ".cron:app";
    let mut shell = Shell::new(2, |effect| {
        matches!(effect, Effect::Restore { .. } | Effect::StartRuntime { .. })
    });
    shell.start();
    shell.owners.insert(
        cell.into(),
        OwnerRecord {
            node: Some("n0".into()),
            epoch: 1,
            etag: "owned".into(),
        },
    );
    shell.send(Event::RequestAt {
        request: 1,
        cell: cell.into(),
        now_mono_ms: MONO_MS,
    });
    let Some(Effect::Restore { op, .. }) = shell.held.pop() else {
        panic!("expected a restore: {:?}", shell.held);
    };
    let effects = shell.send(Event::RestoreCompleted {
        op,
        result: Ok(cello_logic::RestoreOutcome {
            restored: true,
            alarm: Some(cello_logic::RestoredAlarm {
                at_ms: NOW_MS as i64 - 1_000,
                covered: false,
            }),
        }),
    });
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::StartRuntime { .. })),
        "a restored cell must start: {effects:?}"
    );
    let Some(Effect::StartRuntime { op, .. }) = shell.held.pop() else {
        panic!("expected a runtime start: {:?}", shell.held);
    };
    shell.send(Event::RuntimeStarted {
        op,
        isolate: None,
        generation: 0,
        result: Err(cello_logic::Failure::Definite),
    });
    assert_eq!(
        shell.state.alarm_deadline_for_test(cell),
        Some(NOW_MS as i64 - 1_000),
        "the failed start re-arms the uncovered alarm before retirement"
    );
    let effects = shell.send(Event::RetireRemovedCron { cell: cell.into() });
    assert!(
        !effects.iter().any(|effect| matches!(
            effect,
            Effect::ScheduleTimer {
                timer: Timer::CellAlarm { .. },
                ..
            }
        )),
        "retirement must not arm another timer: {effects:?}"
    );
    assert_eq!(
        shell.state.alarm_deadline_for_test(cell),
        None,
        "retirement drops the removed class's alarm"
    );
    let cell_timers: Vec<Timer> = shell
        .timers
        .iter()
        .filter(|timer| matches!(timer, Timer::CellAlarm { cell: armed, .. } if armed == cell))
        .cloned()
        .collect();
    for timer in cell_timers {
        let effects = shell.send(Event::TimerFired {
            timer,
            now_ms: NOW_MS,
            now_mono_ms: MONO_MS,
        });
        assert!(
            !effects.iter().any(|effect| matches!(
                effect,
                Effect::ReadOwner { .. } | Effect::Restore { .. } | Effect::StartRuntime { .. }
            )),
            "a dropped alarm must never reactivate the cell: {effects:?}"
        );
    }
    assert_eq!(shell.state.alarm_deadline_for_test(cell), None);
    shell.state.validate().expect("state invariant");
}

/// Whether `effects` stop `cell`'s runtime at `epoch` with a cleanup stop,
/// which proves its database durable and closes it.
fn cleanup_stop(effects: &[Effect], cell: &str, epoch: u64) -> bool {
    effects.iter().any(|effect| {
        matches!(
            effect,
            Effect::StopRuntime {
                cell: stopped,
                epoch: stopped_epoch,
                cause: cello_logic::StopCause::Cleanup,
                ..
            } if stopped == cell && *stopped_epoch == epoch
        )
    })
}

/// A runtime start that fails after its restore leaves the database the
/// restore opened still open: the shell's `start_cell` returns without
/// closing it. Parked dormant straight away, nothing ever closed it, and the
/// next activation here opened the next epoch beside it, leaking the
/// replica's memory for good (meln1k/cellDST d9ee4bf). The failed start now
/// takes a cleanup stop, and the cell parks dormant only once it lands.
#[test]
fn a_failed_start_closes_the_database_its_restore_opened() {
    let mut shell = Shell::new(2, |effect| {
        matches!(
            effect,
            Effect::Restore { .. } | Effect::StartRuntime { .. } | Effect::StopRuntime { .. }
        )
    });
    shell.start();
    shell.send(Event::RequestAt {
        request: 1,
        cell: "c".into(),
        now_mono_ms: MONO_MS,
    });
    let Some(Effect::Restore { op, spec, .. }) = shell.held.pop() else {
        panic!("expected a restore: {:?}", shell.held);
    };
    let epoch = spec.epoch;
    shell.send(Event::RestoreCompleted {
        op,
        result: Ok(RestoreOutcome {
            restored: true,
            alarm: None,
        }),
    });
    let Some(Effect::StartRuntime { op, .. }) = shell.held.pop() else {
        panic!("expected a runtime start: {:?}", shell.held);
    };
    let effects = shell.send(Event::RuntimeStarted {
        op,
        isolate: None,
        generation: 0,
        result: Err(Failure::Definite),
    });
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::Complete {
                request: 1,
                result: Err(RequestError::RuntimeFailed),
            }
        )),
        "the request must fail with the start: {effects:?}"
    );
    assert!(
        cleanup_stop(&effects, "c", epoch),
        "a failed start must close the database its restore opened: {effects:?}"
    );
    // Until that stop lands, a new request must not open another epoch
    // beside the one still open.
    shell.send(Event::RequestAt {
        request: 2,
        cell: "c".into(),
        now_mono_ms: MONO_MS,
    });
    assert!(
        !shell
            .held
            .iter()
            .any(|effect| matches!(effect, Effect::Restore { .. })),
        "no new epoch may restore beside the open one: {:?}",
        shell.held
    );
    let Some(Effect::StopRuntime { op, .. }) = shell.held.pop() else {
        panic!("expected the cleanup stop: {:?}", shell.held);
    };
    shell.send(Event::RuntimeStopped {
        op,
        written: Written::Nothing,
    });
    assert!(
        !matches!(
            shell.state.phase("c"),
            Some(cello_logic::Phase::Starting { .. } | cello_logic::Phase::Cleaning { .. })
        ),
        "the stop settles the failed start: {:?}",
        shell.state.phase("c")
    );
}

/// The second half of a generation swap fails to start. The swap stop proved
/// nothing and left the database open for the restart, so parking dormant
/// leaked the replica and left the epoch's last writes unproven. A cleanup
/// stop proves and closes it first (meln1k/cellDST 544fe1a, d9ee4bf).
#[test]
fn a_failed_swap_restart_closes_the_database_the_swap_left_open() {
    let mut shell = Shell::new(2, |effect| matches!(effect, Effect::StartRuntime { .. }));
    shell.start();
    shell.send(Event::RequestAt {
        request: 1,
        cell: "c".into(),
        now_mono_ms: MONO_MS,
    });
    let Some(Effect::StartRuntime { op, epoch, .. }) = shell.held.pop() else {
        panic!("expected a runtime start: {:?}", shell.held);
    };
    let generation = shell.state.current_generation();
    shell.send(Event::RuntimeStarted {
        op,
        isolate: None,
        generation,
        result: Ok(()),
    });
    shell.send(Event::ActivityFinished { request: 1 });
    let effects = shell.send(Event::RestartRuntime {
        cell: "c".into(),
        now: false,
    });
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::StopRuntime {
                cause: cello_logic::StopCause::Swap,
                ..
            }
        )),
        "the restart swaps the runtime out first: {effects:?}"
    );
    let Some(Effect::StartRuntime { op, .. }) = shell.held.pop() else {
        panic!("expected the swap's restart: {:?}", shell.held);
    };
    let effects = shell.send(Event::RuntimeStarted {
        op,
        isolate: None,
        generation,
        result: Err(Failure::Definite),
    });
    assert!(
        cleanup_stop(&effects, "c", epoch),
        "a failed swap restart must prove and close the database: {effects:?}"
    );
    assert_eq!(
        shell.state.phase("c"),
        Some(&cello_logic::Phase::Dormant { epoch })
    );
}

/// `ctx.abort()` resets the object at once. A restart waits for the running
/// request, which may never end, and one the application asked for cuts it.
#[test]
fn a_reset_does_not_wait_for_a_running_request() {
    let mut shell = Shell::new(2, |_| false);
    shell.start();
    shell.send(Event::GenerationChanged {
        generation: 1,
        now_mono_ms: MONO_MS,
        max_age_ms: 60_000,
        eager_classes: Vec::new(),
        unchanged: Default::default(),
    });
    shell.send(Event::RequestAt {
        request: 1,
        cell: "c".into(),
        now_mono_ms: MONO_MS,
    });
    let cut = |effects: &[Effect]| {
        effects.iter().any(|effect| {
            matches!(effect, Effect::CancelCellActivity { requests, .. } if requests == &[1])
        })
    };
    let effects = shell.send(Event::RestartRuntime {
        cell: "c".into(),
        now: false,
    });
    assert!(!cut(&effects), "{effects:?}");
    let effects = shell.send(Event::RestartRuntime {
        cell: "c".into(),
        now: true,
    });
    assert!(cut(&effects), "{effects:?}");
    let effects = shell.send(Event::ActivityFinished { request: 1 });
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::StartRuntime { cell, .. } if cell == "c")),
        "{effects:?}"
    );
}

/// One read of "c". True if it is answered without a proof, and a proof always
/// answers it.
fn read_needs_no_proof(shell: &mut Shell, request: u64) -> bool {
    let now_mono_ms = MONO_MS + 2_000;
    shell.send(Event::RequestAt {
        request,
        cell: "c".into(),
        now_mono_ms,
    });
    let released = |effects: &[Effect]| {
        effects.iter().any(|effect| {
            matches!(effect, Effect::Release { request: r, result: Ok(()), .. } if *r == request)
        })
    };
    let effects = shell.send(Event::OutputAt {
        request,
        channel: Channel::Response,
        position: None,
        observed: None,
        epoch: None,
        now_mono_ms,
    });
    let at_once = released(&effects);
    if let Some(Effect::AwaitDurable { op, position, .. }) = shell.held.pop() {
        let effects = shell.send(Event::DurableReached {
            op,
            result: Ok(position),
            source: cello_logic::ProofSource::Fleet,
        });
        assert!(released(&effects), "{effects:?}");
    }
    shell.send(Event::ActivityFinished { request });
    at_once
}

/// A node with "c" resident, whose stops and proofs wait for the test.
fn shell_that_stops_by_hand() -> Shell {
    let mut config = config(2);
    config.ownership_on_evict = OwnershipOnEvict::Sticky;
    config.idle_isolate_ms = Some(1_000);
    let mut shell = Shell::with_config(
        |effect| {
            matches!(
                effect,
                Effect::AwaitDurable { .. } | Effect::StopRuntime { .. }
            )
        },
        config,
    );
    shell.start();
    shell.serve(1, "c");
    shell
}

/// The stop that `event` asks for.
fn stop_of(shell: &mut Shell, event: Event) -> u64 {
    shell.send(event);
    let Some(Effect::StopRuntime { op, .. }) = shell.held.pop() else {
        panic!("expected the stop: {:?}", shell.held);
    };
    op
}

/// A runtime can leave writes that no output names, for example those a handler
/// made after its answer. The next runtime reads them, so what it answers waits
/// for a proof, although it wrote nothing. An eviction that failed or was called
/// off leaves the database open just as a restart does, and so does a cell that
/// only lost its idle isolate. After a runtime that wrote nothing, nobody waits.
#[test]
fn a_reader_after_a_restart_waits_for_what_the_last_runtime_left_unproven() {
    let all = [Written::Nothing, Written::UpTo(7), Written::Unknown];
    for (why, written) in (0..5).flat_map(|why| all.map(|written| (why, written))) {
        let mut shell = shell_that_stops_by_hand();
        let cell = "c".into();
        let stop = match why {
            0 | 1 => Event::RestartRuntime {
                cell,
                now: why == 0,
            },
            2 | 3 => Event::Evict { cell },
            _ => Event::LoadSampled {
                load: zero_load(1),
                now_mono_ms: MONO_MS + 1_500,
            },
        };
        let op = stop_of(&mut shell, stop);
        shell.send(match why {
            2 => Event::RuntimeStopFailed { op, written },
            3 => Event::RuntimeStopCancelled { op, written },
            _ => Event::RuntimeStopped { op, written },
        });
        let nothing = written == Written::Nothing;
        let at_once = read_needs_no_proof(&mut shell, 2);
        assert_eq!(at_once, nothing, "the first one, {why}, {written:?}");
        assert!(
            read_needs_no_proof(&mut shell, 3),
            "one proof is enough, {why}, {written:?}"
        );
        shell.state.validate().expect("state invariant");
    }
}

/// Two deploys with no reader between them: the second runtime wrote nothing,
/// and what the first left is still unproven.
#[test]
fn a_runtime_that_wrote_nothing_does_not_settle_what_the_one_before_it_left() {
    for written in [Written::UpTo(7), Written::Unknown] {
        let mut shell = shell_that_stops_by_hand();
        for written in [written, Written::Nothing] {
            let cell = "c".into();
            let op = stop_of(&mut shell, Event::RestartRuntime { cell, now: false });
            shell.send(Event::RuntimeStopped { op, written });
        }
        assert!(!read_needs_no_proof(&mut shell, 2), "{written:?}");
        assert!(read_needs_no_proof(&mut shell, 3), "one proof is enough");
    }
}

/// A latched node's cut landed while a cell was still on its way in, and
/// that cell then landed: one cell left, one arrived, and the sample reads
/// flat. Judged on that, the walk down held the latch with no cut left to
/// measure and stopped shedding for good (meln1k/cellDST 400baf0, swarm 19).
/// A stop whose cut has seen a cell land since takes a fresh cut instead, so
/// the walk down keeps measuring and comes down to its floor.
#[test]
fn a_walk_down_recuts_after_a_cell_its_cut_was_taken_under_lands() {
    let mut shell = Shell::with_config(
        |effect| matches!(effect, Effect::Restore { cell, .. } if cell == "c"),
        Config {
            max_evictions: 1,
            ownership_on_evict: OwnershipOnEvict::Sticky,
            pressure: pressure::PressureConfig::from_limits(None, Some(1)),
            ..config(5)
        },
    );
    shell.start();
    // Two residents and a restore still on its way in: three occupied, one of
    // them without memory of its own yet.
    shell.serve(1, "d");
    shell.serve(2, "e");
    shell.send(Event::RequestAt {
        request: 3,
        cell: "c".into(),
        now_mono_ms: MONO_MS,
    });
    assert!(
        matches!(
            shell.state.phase("c"),
            Some(cello_logic::Phase::Restoring { .. })
        ),
        "the restore is in flight"
    );
    let high = pressure::Load {
        resident_cells: 3,
        rss_bytes: 1_100_000,
        in_use_bytes: 1_100_000,
        cgroup_working_set_bytes: None,
        cgroup_current_bytes: None,
        container_reserved_bytes: 0,
    };
    // The cut's own eviction stays unproven, so the walk down has not measured
    // it yet.
    shell.hold = |effect| matches!(effect, Effect::EnsureDurable { .. });
    let effects = shell.send(Event::LoadSampled {
        load: high,
        now_mono_ms: MONO_MS + 100,
    });
    let evicted = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::EnsureDurable { cell, .. } => Some(cell.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("the cut evicts one resident: {effects:?}"));
    shell.hold = |_| false;
    let mut held_restore = None;
    for effect in std::mem::take(&mut shell.held) {
        if matches!(effect, Effect::Restore { .. }) {
            held_restore = Some(effect);
            continue;
        }
        if let Some(reply) = shell.answer(&effect) {
            shell.send(reply);
        }
    }
    assert_eq!(
        shell.state.phase(&evicted),
        Some(&cello_logic::Phase::Dormant { epoch: 1 })
    );
    // A flat sample says the cut gave nothing back — and takes no second cut
    // while the cell it was taken under is still on its way in.
    let effects = shell.send(Event::LoadSampled {
        load: high,
        now_mono_ms: MONO_MS + 200,
    });
    assert!(
        effects.is_empty(),
        "no cut is taken while the cell is still on its way in: {effects:?}"
    );
    // The cell lands. Its memory hides what the cut gave back, so the sample
    // stays flat, but the walk down has a fresh cut to take and the floor to
    // reach for it.
    let Some(Effect::Restore { op, .. }) = held_restore else {
        panic!("expected the held restore");
    };
    shell.send(Event::RestoreCompleted {
        op,
        result: Ok(RestoreOutcome {
            restored: false,
            alarm: None,
        }),
    });
    assert_eq!(
        shell.state.phase("c"),
        Some(&cello_logic::Phase::Resident { epoch: 1 }),
        "the cell landed"
    );
    let effects = shell.send(Event::LoadSampled {
        load: pressure::Load {
            resident_cells: 2,
            ..high
        },
        now_mono_ms: MONO_MS + 300,
    });
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::EnsureDurable { cell, .. } if cell != &evicted
        )),
        "the walk down re-cuts and evicts down to its floor: {effects:?}"
    );
    shell.state.validate().expect("state invariant");
}

fn zero_load(resident_cells: usize) -> pressure::Load {
    pressure::Load {
        resident_cells,
        rss_bytes: 0,
        in_use_bytes: 0,
        cgroup_working_set_bytes: None,
        cgroup_current_bytes: None,
        container_reserved_bytes: 0,
    }
}

#[test]
fn idle_evict_resumes_same_epoch_without_owner_read_or_claim() {
    let mut cfg = config(2);
    cfg.ownership_on_evict = OwnershipOnEvict::Sticky;
    cfg.idle_evict_ms = Some(2_000);
    cfg.resume_dormant_local = true;
    let mut shell = Shell {
        state: State::new("n0", cfg),
        owners: BTreeMap::new(),
        next_etag: 1,
        local_cells: Vec::new(),
        hold: |_| false,
        held: Vec::new(),
        timers: Vec::new(),
        timer_at_mono: Vec::new(),
    };
    shell.start();

    // Cold-create cell c at epoch 1.
    shell.serve(1, "c");
    assert_eq!(
        shell.state.phase("c"),
        Some(&cello_logic::Phase::Resident { epoch: 1 })
    );

    // Idle evict cell c -> Dormant { epoch: 1 }.
    shell.send(Event::LoadSampled {
        load: zero_load(1),
        now_mono_ms: MONO_MS + 3_000,
    });
    assert_eq!(
        shell.state.phase("c"),
        Some(&cello_logic::Phase::Dormant { epoch: 1 })
    );

    // Wake must reopen epoch 1 locally with zero ReadOwner / CasOwner.
    let effects = shell.send(Event::RequestAt {
        request: 2,
        cell: "c".into(),
        now_mono_ms: MONO_MS + 4_000,
    });
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::ReadOwner { .. } | Effect::CasOwner { .. })),
        "same-epoch dormant resume must skip ReadOwner and CasOwner: {effects:?}"
    );
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::Restore {
                cell,
                spec: cello_logic::RestoreSpec {
                    epoch: 1,
                    resume_local: true,
                    fresh: false,
                    took_over: false,
                    ..
                },
                ..
            } if cell == "c"
        )),
        "expected same-epoch resume_local restore: {effects:?}"
    );
    assert_eq!(
        shell.state.phase("c"),
        Some(&cello_logic::Phase::Resident { epoch: 1 })
    );
    assert_eq!(shell.owners["c"].epoch, 1);
}

#[test]
fn dormant_resume_miss_falls_back_to_read_owner_and_next_epoch() {
    let mut cfg = config(2);
    cfg.ownership_on_evict = OwnershipOnEvict::Sticky;
    cfg.idle_evict_ms = Some(2_000);
    cfg.resume_dormant_local = true;
    let mut shell = Shell {
        state: State::new("n0", cfg),
        owners: BTreeMap::new(),
        next_etag: 1,
        local_cells: Vec::new(),
        hold: |effect| {
            matches!(
                effect,
                Effect::Restore {
                    spec: cello_logic::RestoreSpec {
                        resume_local: true,
                        ..
                    },
                    ..
                }
            )
        },
        held: Vec::new(),
        timers: Vec::new(),
        timer_at_mono: Vec::new(),
    };
    shell.start();

    shell.serve(1, "c");
    shell.send(Event::LoadSampled {
        load: zero_load(1),
        now_mono_ms: MONO_MS + 3_000,
    });
    assert_eq!(
        shell.state.phase("c"),
        Some(&cello_logic::Phase::Dormant { epoch: 1 })
    );

    // Request triggers same-epoch resume, which we hold and fail (cache miss).
    shell.send(Event::RequestAt {
        request: 2,
        cell: "c".into(),
        now_mono_ms: MONO_MS + 4_000,
    });
    let Some(Effect::Restore { op, .. }) = shell.held.pop() else {
        panic!("expected held resume_local Restore: {:?}", shell.held);
    };
    let effects = shell.send(Event::RestoreCompleted {
        op,
        result: Err(cello_logic::Failure::Definite),
    });
    assert!(
        !effects.iter().any(|effect| matches!(
            effect,
            Effect::Complete {
                request: 2,
                result: Err(_),
            }
        )),
        "a dormant resume miss must fall back rather than fail the request: {effects:?}"
    );
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::Complete {
                request: 2,
                result: Ok(cello_logic::Route::Local),
            }
        )),
        "fallback must finish the request locally: {effects:?}"
    );
    assert_eq!(
        shell.state.phase("c"),
        Some(&cello_logic::Phase::Resident { epoch: 2 })
    );
    assert_eq!(shell.owners["c"].epoch, 2);
}

#[test]
fn released_dormant_cell_never_resumes_same_epoch() {
    let mut cfg = config(2);
    cfg.ownership_on_evict = OwnershipOnEvict::Sticky;
    cfg.idle_evict_ms = Some(2_000);
    cfg.resume_dormant_local = true;
    let mut shell = Shell {
        state: State::new("n0", cfg),
        owners: BTreeMap::new(),
        next_etag: 1,
        local_cells: Vec::new(),
        hold: |effect| matches!(effect, Effect::AdoptReleased { .. }),
        held: Vec::new(),
        timers: Vec::new(),
        timer_at_mono: Vec::new(),
    };
    shell.start();

    shell.serve(1, "c");
    shell.send(Event::LoadSampled {
        load: zero_load(1),
        now_mono_ms: MONO_MS + 3_000,
    });
    assert_eq!(
        shell.state.phase("c"),
        Some(&cello_logic::Phase::Dormant { epoch: 1 })
    );

    // Rebalance releases the dormant cell's ownership record; no peer adopts.
    shell.send(Event::Rebalance { cells: 1 });
    let Some(Effect::AdoptReleased { op, .. }) = shell.held.pop() else {
        panic!("expected AdoptReleased: {:?}", shell.held);
    };
    shell.send(Event::SuccessorAdopted {
        op,
        result: Err(cello_logic::Failure::Definite),
    });
    assert_eq!(shell.owners["c"].node, None);

    // Next request MUST ReadOwner and claim epoch 2, never resume_local epoch 1.
    let effects = shell.send(Event::RequestAt {
        request: 2,
        cell: "c".into(),
        now_mono_ms: MONO_MS + 4_000,
    });
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::ReadOwner { .. })),
        "a released cell must re-read ownership: {effects:?}"
    );
    assert!(
        !effects.iter().any(|effect| matches!(
            effect,
            Effect::Restore {
                spec: cello_logic::RestoreSpec {
                    resume_local: true,
                    ..
                },
                ..
            }
        )),
        "a released cell must never resume_local: {effects:?}"
    );
    assert_eq!(
        shell.state.phase("c"),
        Some(&cello_logic::Phase::Resident { epoch: 2 })
    );
    assert_eq!(shell.owners["c"].epoch, 2);
}

/// Timers, `waitUntil` and held RPC targets are no request, so the core cannot
/// see them. Without the report an object lost them after its idle time.
#[test]
fn a_busy_object_does_not_fall_asleep() {
    for (idle_isolate_ms, idle_evict_ms) in [(Some(1_000), None), (None, Some(1_000))] {
        let mut cfg = config(2);
        cfg.ownership_on_evict = OwnershipOnEvict::Sticky;
        cfg.idle_isolate_ms = idle_isolate_ms;
        cfg.idle_evict_ms = idle_evict_ms;
        let mut shell = Shell {
            state: State::new("n0", cfg),
            owners: BTreeMap::new(),
            next_etag: 1,
            local_cells: Vec::new(),
            hold: |_| false,
            held: Vec::new(),
            timers: Vec::new(),
            timer_at_mono: Vec::new(),
        };
        shell.start();
        shell.serve(1, "works");
        shell.serve(2, "idle");
        for later in [1_500, 3_000, 4_500] {
            shell.send(Event::CellsBusy {
                cells: vec!["works".into(), "gone".into()],
                now_mono_ms: MONO_MS + later,
            });
            shell.send(Event::LoadSampled {
                load: zero_load(1),
                now_mono_ms: MONO_MS + later,
            });
            let resident = |cell| {
                matches!(
                    shell.state.phase(cell),
                    Some(cello_logic::Phase::Resident { .. })
                )
            };
            assert!(resident("works") && !resident("idle"), "after {later} ms");
        }
        shell.send(Event::LoadSampled {
            load: zero_load(1),
            now_mono_ms: MONO_MS + 5_400,
        });
        assert!(
            matches!(
                shell.state.phase("works"),
                Some(cello_logic::Phase::Resident { .. })
            ),
            "the idle time starts when the work ends"
        );
        shell.send(Event::LoadSampled {
            load: zero_load(1),
            now_mono_ms: MONO_MS + 5_600,
        });
        assert!(!matches!(
            shell.state.phase("works"),
            Some(cello_logic::Phase::Resident { .. })
        ));
    }
}

#[test]
fn idle_isolate_parks_without_durability_and_wakes_directly_into_start() {
    let mut cfg = config(2);
    cfg.ownership_on_evict = OwnershipOnEvict::Sticky;
    cfg.idle_isolate_ms = Some(1_000);
    cfg.idle_evict_ms = Some(5_000);
    let mut shell = Shell {
        state: State::new("n0", cfg),
        owners: BTreeMap::new(),
        next_etag: 1,
        local_cells: Vec::new(),
        hold: |_| false,
        held: Vec::new(),
        timers: Vec::new(),
        timer_at_mono: Vec::new(),
    };
    shell.start();

    shell.serve(1, "c");
    assert_eq!(shell.state.occupied(), 1);

    // Tier 1: isolate drop frees capacity with zero bucket I/O.
    let effects = shell.send(Event::LoadSampled {
        load: zero_load(1),
        now_mono_ms: MONO_MS + 1_500,
    });
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::EnsureDurable { .. })),
        "Tier-1 park must not issue EnsureDurable: {effects:?}"
    );
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::StopRuntime {
                cell,
                epoch: 1,
                cause: cello_logic::StopCause::Park,
                ..
            } if cell == "c"
        )),
        "Tier-1 idle must emit StopCause::Park: {effects:?}"
    );
    assert_eq!(
        shell.state.phase("c"),
        Some(&cello_logic::Phase::Parked { epoch: 1 })
    );
    assert_eq!(shell.state.occupied(), 0);
    assert_eq!(shell.state.parked(), 1);
    assert!(
        shell
            .state
            .presence_snapshot()
            .cells
            .iter()
            .any(|c| c.id == "c" && c.epoch == 1),
        "parked cell keeps live DB and must stay in presence_snapshot"
    );

    // Wake from Parked starts the runtime directly with zero ReadOwner/Restore.
    let effects = shell.send(Event::RequestAt {
        request: 2,
        cell: "c".into(),
        now_mono_ms: MONO_MS + 2_000,
    });
    assert!(
        !effects.iter().any(|effect| matches!(
            effect,
            Effect::ReadOwner { .. } | Effect::CasOwner { .. } | Effect::Restore { .. }
        )),
        "Parked wake must skip ReadOwner, CasOwner, and Restore: {effects:?}"
    );
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::StartRuntime { cell, epoch: 1, .. } if cell == "c"
        )),
        "Parked wake must emit StartRuntime directly: {effects:?}"
    );
    assert_eq!(
        shell.state.phase("c"),
        Some(&cello_logic::Phase::Resident { epoch: 1 })
    );
    assert_eq!(shell.state.occupied(), 1);
    assert_eq!(shell.state.parked(), 0);
}

#[test]
fn parked_cell_retires_at_idle_evict_ms_into_dormant() {
    let mut cfg = config(1);
    cfg.ownership_on_evict = OwnershipOnEvict::Sticky;
    cfg.idle_isolate_ms = Some(1_000);
    cfg.idle_evict_ms = Some(4_000);
    let mut shell = Shell {
        state: State::new("n0", cfg),
        owners: BTreeMap::new(),
        next_etag: 1,
        local_cells: Vec::new(),
        hold: |_| false,
        held: Vec::new(),
        timers: Vec::new(),
        timer_at_mono: Vec::new(),
    };
    shell.start();

    shell.serve(1, "c");
    shell.send(Event::LoadSampled {
        load: zero_load(1),
        now_mono_ms: MONO_MS + 1_500,
    });
    assert_eq!(
        shell.state.phase("c"),
        Some(&cello_logic::Phase::Parked { epoch: 1 })
    );

    // Even when another active cell fills max_resident = 1, retiring a Parked
    // cell does not violate capacity invariants.
    shell.send(Event::RequestAt {
        request: 2,
        cell: "other".into(),
        now_mono_ms: MONO_MS + 4_000,
    });
    shell.send(Event::ActivityFinished { request: 2 });
    assert_eq!(shell.state.occupied(), 1);

    let effects = shell.send(Event::LoadSampled {
        load: zero_load(1),
        now_mono_ms: MONO_MS + 4_500,
    });
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::EnsureDurable { cell, epoch: 1, .. } if cell == "c"
        )),
        "Tier-2 retirement of Parked cell must run EnsureDurable: {effects:?}"
    );
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::StopRuntime {
                cell,
                epoch: 1,
                cause: cello_logic::StopCause::Evict { rebalance: false },
                ..
            } if cell == "c"
        )),
        "Tier-2 retirement of Parked cell must stop storage: {effects:?}"
    );
    assert_eq!(
        shell.state.phase("c"),
        Some(&cello_logic::Phase::Dormant { epoch: 1 })
    );
    assert_eq!(shell.state.parked(), 0);
}

#[test]
fn parked_cell_cancels_tier2_eviction_and_starts_runtime_before_serving() {
    let mut cfg = config(2);
    cfg.ownership_on_evict = OwnershipOnEvict::Sticky;
    cfg.idle_isolate_ms = Some(1_000);
    cfg.idle_evict_ms = Some(4_000);
    let mut shell = Shell {
        state: State::new("n0", cfg),
        owners: BTreeMap::new(),
        next_etag: 1,
        local_cells: Vec::new(),
        hold: |effect| matches!(effect, Effect::EnsureDurable { .. }),
        held: Vec::new(),
        timers: Vec::new(),
        timer_at_mono: Vec::new(),
    };
    shell.start();

    shell.serve(1, "c");
    shell.send(Event::LoadSampled {
        load: zero_load(1),
        now_mono_ms: MONO_MS + 1_500,
    });
    assert_eq!(
        shell.state.phase("c"),
        Some(&cello_logic::Phase::Parked { epoch: 1 })
    );

    // Trigger Tier-2 eviction and hold EnsureDurable.
    shell.send(Event::LoadSampled {
        load: zero_load(0),
        now_mono_ms: MONO_MS + 4_500,
    });
    assert!(matches!(
        shell.state.phase("c"),
        Some(cello_logic::Phase::EnsuringDurability {
            epoch: 1,
            parked: true,
            ..
        })
    ));

    // Arriving request cancels Tier-2 eviction and starts a runtime (never
    // completes directly against a dropped isolate).
    let effects = shell.send(Event::RequestAt {
        request: 2,
        cell: "c".into(),
        now_mono_ms: MONO_MS + 4_600,
    });
    let start_pos = effects
        .iter()
        .position(|e| matches!(e, Effect::StartRuntime { cell, epoch: 1, .. } if cell == "c"))
        .expect("must emit StartRuntime before serving");
    let complete_pos = effects
        .iter()
        .position(|e| {
            matches!(
                e,
                Effect::Complete {
                    request: 2,
                    result: Ok(cello_logic::Route::Local)
                }
            )
        })
        .expect("must complete request after Publish");
    assert!(
        start_pos < complete_pos,
        "StartRuntime must precede Route::Local completion: {effects:?}"
    );
    assert_eq!(
        shell.state.phase("c"),
        Some(&cello_logic::Phase::Resident { epoch: 1 })
    );
}

#[test]
fn drain_flushes_parked_cells_through_full_eviction_and_release() {
    let mut cfg = config(2);
    cfg.ownership_on_evict = OwnershipOnEvict::Sticky;
    cfg.idle_isolate_ms = Some(1_000);
    cfg.idle_evict_ms = Some(60_000);
    let mut shell = Shell {
        state: State::new("n0", cfg),
        owners: BTreeMap::new(),
        next_etag: 1,
        local_cells: Vec::new(),
        hold: |effect| matches!(effect, Effect::AdoptReleased { .. }),
        held: Vec::new(),
        timers: Vec::new(),
        timer_at_mono: Vec::new(),
    };
    shell.start();

    shell.serve(1, "c");
    shell.send(Event::LoadSampled {
        load: zero_load(1),
        now_mono_ms: MONO_MS + 1_500,
    });
    assert_eq!(
        shell.state.phase("c"),
        Some(&cello_logic::Phase::Parked { epoch: 1 })
    );

    let effects = shell.send(Event::ReleaseAll);
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::EnsureDurable { cell, epoch: 1, .. } if cell == "c"
        )),
        "drain must flush Parked cell durability: {effects:?}"
    );
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::StopRuntime {
                cell,
                epoch: 1,
                cause: cello_logic::StopCause::Evict { rebalance: true },
                ..
            } if cell == "c"
        )),
        "drain must retire Parked cell storage: {effects:?}"
    );
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::ReleaseOwner { cell, epoch: 1, .. } if cell == "c"
        )),
        "drain must release Parked cell ownership: {effects:?}"
    );
    assert_eq!(shell.state.parked(), 0);
}

#[test]
fn fence_stops_parked_cell_queued_in_waiting_capacity() {
    let mut cfg = config(1);
    cfg.ownership_on_evict = OwnershipOnEvict::Sticky;
    cfg.idle_isolate_ms = Some(1_000);
    cfg.idle_evict_ms = Some(60_000);
    let mut shell = Shell {
        state: State::new("n0", cfg),
        owners: BTreeMap::new(),
        next_etag: 1,
        local_cells: Vec::new(),
        hold: |effect| matches!(effect, Effect::EnsureDurable { .. }),
        held: Vec::new(),
        timers: Vec::new(),
        timer_at_mono: Vec::new(),
    };
    shell.start();

    // Park cell c (occupied -> 0), then occupy the sole slot with `other`.
    shell.serve(1, "c");
    shell.send(Event::LoadSampled {
        load: zero_load(1),
        now_mono_ms: MONO_MS + 1_500,
    });
    assert_eq!(
        shell.state.phase("c"),
        Some(&cello_logic::Phase::Parked { epoch: 1 })
    );
    shell.send(Event::RequestAt {
        request: 2,
        cell: "other".into(),
        now_mono_ms: MONO_MS + 1_600,
    });
    shell.send(Event::ActivityFinished { request: 2 });

    // Waking c queues it in WaitingCapacity while `other` sheds (EnsureDurable held).
    shell.send(Event::RequestAt {
        request: 3,
        cell: "c".into(),
        now_mono_ms: MONO_MS + 1_700,
    });
    assert_eq!(
        shell.state.phase("c"),
        Some(&cello_logic::Phase::WaitingCapacity)
    );

    // Fencing the node must emit StopRuntime(Fence) for c's open LTX handle.
    let fence_timer = shell
        .timers
        .iter()
        .find(|t| matches!(t, Timer::NodeLeaseFence { .. }))
        .cloned()
        .expect("node lease fence timer");
    let effects = shell.send(Event::TimerFired {
        timer: fence_timer,
        now_ms: NOW_MS + TTL_MS,
        now_mono_ms: MONO_MS + TTL_MS,
    });
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::StopRuntime {
                cell,
                epoch: 1,
                cause: cello_logic::StopCause::Fence,
                ..
            } if cell == "c"
        )),
        "fencing a WaitingCapacity Parked cell must emit StopRuntime(Fence): {effects:?}"
    );
}

#[test]
fn memory_pressure_shedding_retires_parked_cells() {
    let mut cfg = config(4);
    cfg.ownership_on_evict = OwnershipOnEvict::Sticky;
    cfg.idle_isolate_ms = Some(1_000);
    cfg.idle_evict_ms = Some(60_000);
    cfg.pressure = pressure::PressureConfig {
        high_bytes: Some(100),
        rss_hard_bytes: None,
    };
    let mut shell = Shell {
        state: State::new("n0", cfg),
        owners: BTreeMap::new(),
        next_etag: 1,
        local_cells: Vec::new(),
        hold: |_| false,
        held: Vec::new(),
        timers: Vec::new(),
        timer_at_mono: Vec::new(),
    };
    shell.start();

    shell.serve(1, "c");
    shell.send(Event::LoadSampled {
        load: zero_load(1),
        now_mono_ms: MONO_MS + 1_500,
    });
    assert_eq!(
        shell.state.phase("c"),
        Some(&cello_logic::Phase::Parked { epoch: 1 })
    );

    // High memory sample latches shedding with 0 resident cells: Parked cell
    // must still be retired to free SQLite/LTX memory.
    let effects = shell.send(Event::LoadSampled {
        load: pressure::Load {
            resident_cells: 0,
            rss_bytes: 200,
            in_use_bytes: 200,
            cgroup_working_set_bytes: None,
            cgroup_current_bytes: None,
            container_reserved_bytes: 0,
        },
        now_mono_ms: MONO_MS + 2_000,
    });
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::StopRuntime {
                cell,
                epoch: 1,
                cause: cello_logic::StopCause::Evict { .. },
                ..
            } if cell == "c"
        )),
        "memory pressure shedding must retire Parked cells: {effects:?}"
    );
    assert_eq!(
        shell.state.phase("c"),
        Some(&cello_logic::Phase::Dormant { epoch: 1 })
    );
    assert_eq!(shell.state.parked(), 0);
}

/// L-44, second suspicion: an alarm timer that fires after the node lease
/// lapsed must neither fire the alarm nor drop it.
///
/// Authority loss is not a hiccup the process survives: the fence timer
/// halts the node at the same published expiry, and the wake entry is left
/// where it is so the successor discovers the alarm and fires it there
/// (once per fleet -- firing it here would overlap a takeover that is
/// already entitled to proceed). This asserts the drop path rather than
/// fixing it, because the state it leaves is what the successor needs: no
/// `FireAlarm`, no wake-entry change, and a halt behind it.
#[test]
fn an_alarm_due_after_the_lease_lapsed_waits_for_its_successor() {
    let mut shell = Shell::new(4, |_| false);
    shell.start();
    shell.serve(1, "a");
    // An alarm one millisecond in the past: due at the next timer fire.
    shell.observe_alarm("a", NOW_MS as i64 - 1);
    let alarm = shell
        .timers
        .iter()
        .rev()
        .find(|timer| matches!(timer, Timer::CellAlarm { cell, .. } if cell == "a"))
        .cloned()
        .expect("the observed alarm arms its timer");
    // The lease was not renewed; every peer now reads this node's record as
    // dead and may already be seizing its cells.
    let effects = shell.send(Event::TimerFired {
        timer: alarm,
        now_ms: NOW_MS + TTL_MS,
        now_mono_ms: MONO_MS + TTL_MS,
    });
    assert!(
        !shell.state.node_authoritative(),
        "the lease lapsed, so the node holds no authority"
    );
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::FireAlarm { .. })),
        "an alarm must not fire on a node that lost authority: {effects:?}"
    );
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::ReconcileWakeEntry { .. })),
        "the successor's wake entry must be left untouched: {effects:?}"
    );
    // Dropped would mean lost: the alarm row belongs to the cell, and the
    // node that takes it next fires this same deadline.
    assert_eq!(
        shell.state.alarm_deadline_for_test("a"),
        Some(NOW_MS as i64 - 1),
        "the alarm stays armed for its successor"
    );
    let fence = shell
        .timers
        .iter()
        .find(|timer| matches!(timer, Timer::NodeLeaseFence { .. }))
        .cloned()
        .expect("the held lease armed its fence");
    let effects = shell.send(Event::TimerFired {
        timer: fence,
        now_ms: NOW_MS + TTL_MS,
        now_mono_ms: MONO_MS + TTL_MS,
    });
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::Halt { .. })),
        "the lapse ends in a halt, not a node that keeps running without authority: {effects:?}"
    );
    shell.state.validate().expect("state invariant");
}

/// The operation deadline bounds waits on store work, not the CPU-bound
/// isolate start. Under host CPU contention a healthy start can outlive the
/// wall deadline while making progress; expiring it failed cold activation
/// and left cron schedules unarmed. Fail-before: the start's op was given an
/// OperationDeadline timer.
#[test]
fn a_runtime_start_is_not_failed_by_the_operation_deadline() {
    let mut shell = Shell::new(2, |effect| {
        matches!(effect, Effect::Restore { .. } | Effect::StartRuntime { .. })
    });
    shell.start();
    shell.owners.insert(
        "c".into(),
        OwnerRecord {
            node: Some("n0".into()),
            epoch: 1,
            etag: "owned".into(),
        },
    );
    shell.send(Event::RequestAt {
        request: 1,
        cell: "c".into(),
        now_mono_ms: MONO_MS,
    });
    let Some(Effect::Restore { op, .. }) = shell.held.pop() else {
        panic!("expected a restore: {:?}", shell.held);
    };
    shell.send(Event::RestoreCompleted {
        op,
        result: Ok(RestoreOutcome {
            restored: true,
            alarm: None,
        }),
    });
    let Some(Effect::StartRuntime { op, .. }) = shell.held.pop() else {
        panic!("expected a runtime start: {:?}", shell.held);
    };
    let start_deadline = shell
        .timers
        .iter()
        .zip(shell.timer_at_mono.iter())
        .find_map(|(timer, at)| {
            matches!(timer, Timer::OperationDeadline { op: current } if *current == op)
                .then_some(*at)
        })
        .expect("a runtime start keeps a finite liveness deadline");
    assert_eq!(
        start_deadline,
        MONO_MS + RUNTIME_START_DEADLINE_MS,
        "the start liveness deadline is minutes-scale, not the 15 s operation deadline"
    );
    shell.hold = |_| false;
    // A slow but progressing start is allowed to finish well past the old
    // 15 s operation deadline, before the minutes-scale liveness bound.
    let effects = shell.send(Event::RuntimeStarted {
        op,
        isolate: None,
        generation: 0,
        result: Ok(()),
    });
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::Complete {
                request: 1,
                result: Ok(_)
            }
        )),
        "the start publishes and routes the waiting request: {effects:?}"
    );
    shell.state.validate().expect("state invariant");
}

/// A stuck runtime start still has a finite liveness bound: waiters get
/// RuntimeFailed, and later requests fail fast rather than start a duplicate
/// runtime while the first executor task can still complete.
#[test]
fn a_stuck_runtime_start_times_out_without_duplicating() {
    let mut cfg = config(2);
    cfg.require_node_lease = false;
    let mut shell = Shell::with_config(
        |effect| matches!(effect, Effect::Restore { .. } | Effect::StartRuntime { .. }),
        cfg,
    );
    shell.start();
    shell.owners.insert(
        "c".into(),
        OwnerRecord {
            node: Some("n0".into()),
            epoch: 1,
            etag: "owned".into(),
        },
    );
    shell.send(Event::RequestAt {
        request: 1,
        cell: "c".into(),
        now_mono_ms: MONO_MS,
    });
    let Some(Effect::Restore { op, .. }) = shell.held.pop() else {
        panic!("expected a restore: {:?}", shell.held);
    };
    shell.send(Event::RestoreCompleted {
        op,
        result: Ok(RestoreOutcome {
            restored: true,
            alarm: None,
        }),
    });
    let Some(Effect::StartRuntime { op, .. }) = shell.held.pop() else {
        panic!("expected a runtime start: {:?}", shell.held);
    };
    let deadline = shell
        .timers
        .iter()
        .rev()
        .find(|timer| matches!(timer, Timer::OperationDeadline { op: current } if *current == op))
        .cloned()
        .expect("the start arms its liveness deadline");
    shell.hold = |_| false;
    let effects = shell.send(Event::TimerFired {
        timer: deadline,
        now_ms: NOW_MS + RUNTIME_START_DEADLINE_MS,
        now_mono_ms: MONO_MS + RUNTIME_START_DEADLINE_MS,
    });
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::Complete {
                request: 1,
                result: Err(RequestError::RuntimeFailed)
            }
        )),
        "the timed-out start fails its waiter: {effects:?}"
    );
    assert!(
        effects
            .iter()
            .all(|effect| !matches!(effect, Effect::StopRuntime { .. })),
        "the timed-out start is not retired while its executor can still finish: {effects:?}"
    );
    let effects = shell.send(Event::RequestAt {
        request: 2,
        cell: "c".into(),
        now_mono_ms: MONO_MS + RUNTIME_START_DEADLINE_MS + 1,
    });
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::Complete {
                request: 2,
                result: Err(RequestError::RuntimeFailed)
            }
        )),
        "a request behind a stuck start fails fast: {effects:?}"
    );
    assert!(
        effects
            .iter()
            .all(|effect| !matches!(effect, Effect::StartRuntime { .. })),
        "no duplicate runtime starts while the first task is outstanding: {effects:?}"
    );
    shell.state.validate().expect("state invariant");
}

/// Settled `Phase::Inactive` cells that hold no alarm, retry, or pending work
/// are pruned from `State::cells` on `LoadSampled` so long-running nodes that
/// churn millions of ephemeral cells do not accumulate unbounded `Cell` rows.
/// Cells that still carry a scheduled alarm must be preserved.
#[test]
fn load_sampled_prunes_settled_inactive_cells_and_keeps_alarmed_cells() {
    let mut shell = Shell::new(10, |effect| matches!(effect, Effect::AdoptReleased { .. }));
    shell.start();
    shell.serve(1, "ephemeral");
    shell.serve(2, "alarmed");
    // Give "alarmed" a far-future alarm so it remains tracked after release.
    shell.observe_alarm("alarmed", NOW_MS as i64 + 7_200_000);
    // Evict both cells to `Dormant`, then rebalance-release both to `Inactive`.
    shell.send(Event::Evict {
        cell: "ephemeral".into(),
    });
    shell.send(Event::Evict {
        cell: "alarmed".into(),
    });
    shell.send(Event::Rebalance { cells: 2 });
    let held = std::mem::take(&mut shell.held);
    for effect in held {
        if let Effect::AdoptReleased { op, .. } = effect {
            shell.send(Event::SuccessorAdopted {
                op,
                result: Err(Failure::Definite),
            });
        }
    }
    assert_eq!(
        shell.state.phase("ephemeral"),
        Some(&cello_logic::Phase::Inactive)
    );
    assert_eq!(
        shell.state.phase("alarmed"),
        Some(&cello_logic::Phase::Inactive)
    );

    // Periodic load sample triggers pruning of settled inactive cells.
    shell.send(Event::LoadSampled {
        load: pressure::Load {
            resident_cells: 0,
            rss_bytes: 0,
            in_use_bytes: 0,
            cgroup_working_set_bytes: None,
            cgroup_current_bytes: None,
            container_reserved_bytes: 0,
        },
        now_mono_ms: MONO_MS + 10_000,
    });
    assert!(
        !shell.state.has_tracked_cell("ephemeral"),
        "settled inactive cell without alarm or work is pruned"
    );
    assert!(
        shell.state.has_tracked_cell("alarmed"),
        "inactive cell with a scheduled alarm must stay tracked"
    );
    shell.state.validate().expect("state invariant");
}

/// Capacity shedding under `OwnershipOnEvict::Release` sets `evict_rebalance`
/// before proving durability, and a cancelled queued activation leaves
/// `queued_generation` behind if `set_phase` does not clear it. Both settled
/// `Inactive` cells must be pruned on `LoadSampled`.
#[test]
fn load_sampled_prunes_capacity_shed_and_cancelled_queued_cells() {
    // 1. Capacity shedding with OwnershipOnEvict::Release (`evict_rebalance = true`).
    let mut cfg = config(1);
    cfg.max_activations = 1;
    let mut shell =
        Shell::with_config(|effect| matches!(effect, Effect::AdoptReleased { .. }), cfg);
    shell.start();
    shell.serve(1, "victim");
    // A second cell forces capacity shedding of "victim" with `rebalance = true`.
    shell.serve(2, "winner");
    let held = std::mem::take(&mut shell.held);
    for effect in held {
        if let Effect::AdoptReleased { op, .. } = effect {
            shell.send(Event::SuccessorAdopted {
                op,
                result: Err(Failure::Definite),
            });
        }
    }
    assert_eq!(
        shell.state.phase("victim"),
        Some(&cello_logic::Phase::Inactive)
    );
    shell.send(Event::LoadSampled {
        load: pressure::Load {
            resident_cells: 1,
            rss_bytes: 0,
            in_use_bytes: 0,
            cgroup_working_set_bytes: None,
            cgroup_current_bytes: None,
            container_reserved_bytes: 0,
        },
        now_mono_ms: MONO_MS + 10_000,
    });
    assert!(
        !shell.state.has_tracked_cell("victim"),
        "capacity-shed cell must not be retained by stale evict_rebalance"
    );

    // 2. Cancelled queued activation (`queued_generation`).
    let mut cfg = config(2);
    cfg.max_activations = 1;
    let mut shell = Shell::with_config(|effect| matches!(effect, Effect::ReadOwner { .. }), cfg);
    shell.start();
    shell.send(Event::RequestAt {
        request: 10,
        cell: "activating".into(),
        now_mono_ms: MONO_MS,
    });
    shell.send(Event::RequestAt {
        request: 11,
        cell: "queued-then-cancelled".into(),
        now_mono_ms: MONO_MS,
    });
    assert_eq!(
        shell.state.phase("queued-then-cancelled"),
        Some(&cello_logic::Phase::WaitingActivation)
    );
    shell.send(Event::Cancel { request: 11 });
    assert_eq!(
        shell.state.phase("queued-then-cancelled"),
        Some(&cello_logic::Phase::Inactive)
    );
    shell.send(Event::LoadSampled {
        load: pressure::Load {
            resident_cells: 0,
            rss_bytes: 0,
            in_use_bytes: 0,
            cgroup_working_set_bytes: None,
            cgroup_current_bytes: None,
            container_reserved_bytes: 0,
        },
        now_mono_ms: MONO_MS + 10_000,
    });
    assert!(
        !shell.state.has_tracked_cell("queued-then-cancelled"),
        "cancelled queued activation must not be retained by stale queued_generation"
    );
    shell.state.validate().expect("state invariant");
}

/// A write whose proof or ownership answer is acted on `late_ms` after the last
/// renewal, by a process that stood still in between. The clocks come with the
/// event, the answer itself carries no time.
fn release_of_a_write_answered_late(source: ProofSource, wall_late_ms: u64, mono_late_ms: u64) {
    let mut shell = Shell::new(2, |effect| {
        matches!(
            effect,
            Effect::AwaitDurable { .. } | Effect::VerifyOwnership { .. }
        )
    });
    shell.start();
    let routed = shell.send(Event::RequestAt {
        request: 1,
        cell: "a".into(),
        now_mono_ms: MONO_MS,
    });
    assert!(routed
        .iter()
        .any(|effect| matches!(effect, Effect::Complete { result: Ok(_), .. })));
    shell.send(Event::OutputAt {
        request: 1,
        channel: Channel::Response,
        position: Some(1),
        observed: None,
        epoch: None,
        now_mono_ms: MONO_MS,
    });
    let Some(Effect::AwaitDurable { op, .. }) = shell.held.pop() else {
        panic!("the write waits for its proof");
    };
    let proof = Event::DurableReached {
        op,
        result: Ok(1),
        source,
    };
    let answer = match source {
        ProofSource::Fleet => proof,
        ProofSource::Bucket => {
            shell.send(proof);
            let Some(Effect::VerifyOwnership { op, .. }) = shell.held.pop() else {
                panic!("a bucket proof waits for its ownership read");
            };
            Event::OwnershipVerified { op, result: Ok(()) }
        }
    };
    let effects = cello_logic::on_event_at(
        &mut shell.state,
        NOW_MS + wall_late_ms,
        MONO_MS + mono_late_ms,
        answer,
    );
    let released = effects.iter().find_map(|effect| match effect {
        Effect::Release { result, .. } => Some(*result),
        _ => None,
    });
    let lapsed = wall_late_ms.max(mono_late_ms) >= TTL_MS;
    if lapsed {
        assert_eq!(released, Some(Err(RequestError::NodeFenced)));
        assert!(effects
            .iter()
            .any(|effect| matches!(effect, Effect::Halt { .. })));
        assert!(shell.state.is_fenced());
    } else {
        assert_eq!(released, Some(Ok(())));
        assert!(shell.state.node_authoritative());
    }
    let taken = shell
        .state
        .probes()
        .any(|(probe, count)| probe == Probe::GateAnswerAfterLease && count == 1);
    assert_eq!(taken, lapsed);
}

/// The successor may have taken the cell over meanwhile, and with every
/// follower gone it may have declared this very write lost. Found by the model
/// that we check this code with, first described for the ownership answer in
/// meln1k/cellDST ("An ownership answer after a lapsed lease refuses").
#[test]
fn an_answer_acted_on_after_the_lease_ran_out_acknowledges_nothing() {
    for source in [ProofSource::Fleet, ProofSource::Bucket] {
        release_of_a_write_answered_late(source, 0, 0);
        release_of_a_write_answered_late(source, TTL_MS - 1, TTL_MS - 1);
        release_of_a_write_answered_late(source, TTL_MS, TTL_MS);
        release_of_a_write_answered_late(source, 60_000, 60_000);
        // A suspended VM: its monotonic clock stood still, the wall clock says it.
        release_of_a_write_answered_late(source, 60_000, 1);
    }
}

/// A wall clock that jumps ahead and is set right again takes authority away
/// only while it is wrong.
#[test]
fn authority_returns_once_the_wall_clock_is_right_again() {
    let mut shell = Shell::new(2, |_| false);
    shell.start();
    let quiet = || Event::CellsBusy {
        cells: Vec::new(),
        now_mono_ms: MONO_MS,
    };
    cello_logic::on_event_at(&mut shell.state, NOW_MS + 60_000, MONO_MS + 1, quiet());
    assert!(!shell.state.node_authoritative());
    cello_logic::on_event_at(&mut shell.state, NOW_MS + 2, MONO_MS + 2, quiet());
    assert!(shell.state.node_authoritative());
}

/// A request can start under a live lease and reach its output after it ran
/// out. A reader that waits for no proof has nothing else that would stop it:
/// a successor can have written since.
#[test]
fn an_output_reached_after_the_lease_ran_out_is_refused() {
    for (observed, late_ms) in [(None, 0), (None, TTL_MS), (Some(1), TTL_MS)] {
        let mut shell = Shell::new(2, |_| false);
        shell.start();
        shell.send(Event::RequestAt {
            request: 1,
            cell: "a".into(),
            now_mono_ms: MONO_MS,
        });
        let effects = shell.send(Event::OutputAt {
            request: 1,
            channel: Channel::Response,
            position: None,
            observed,
            epoch: None,
            now_mono_ms: MONO_MS + late_ms,
        });
        let results = effects.iter().filter_map(|effect| match effect {
            Effect::Release { result, .. } => Some(*result),
            _ => None,
        });
        let expected = if late_ms < TTL_MS {
            Ok(())
        } else {
            Err(RequestError::NodeFenced)
        };
        assert_eq!(results.collect::<Vec<_>>(), [expected]);
    }
}

/// A reader waits for the proof of the write it saw. When that proof fails,
/// what it saw may be gone, so it gets no answer either.
#[test]
fn a_reader_behind_a_write_shares_its_failed_proof() {
    for source in [ProofSource::Fleet, ProofSource::Bucket] {
        let mut shell = bucket_gate_shell();
        shell.start();
        open_gated_writes(&mut shell, &[1]);
        shell.send(Event::RequestAt {
            request: 2,
            cell: "a".into(),
            now_mono_ms: MONO_MS,
        });
        shell.send(Event::OutputAt {
            request: 2,
            channel: Channel::Response,
            position: None,
            observed: Some(1),
            epoch: None,
            now_mono_ms: MONO_MS,
        });
        let effects = shell.send(Event::DurableReached {
            op: held_gate_op_for_position(&shell.held, 1),
            result: Err(Failure::Definite),
            source,
        });
        for request in [1, 2] {
            assert!(
                effects.iter().any(|effect| matches!(
                    effect,
                    Effect::Release { request: r, result: Err(RequestError::DurabilityUnproven), .. } if *r == request
                )),
                "request {request} is refused: {effects:?}"
            );
        }
        shell.state.validate().expect("state invariant");
    }
}

/// A renewal that lands after the lease it extends gives nothing back, even
/// though the record it wrote is valid: a peer was entitled to take over in
/// between.
#[test]
fn a_renewal_that_lands_after_the_lease_ran_out_is_no_authority() {
    for (late_ms, holds) in [(TTL_MS - 1, true), (TTL_MS, false)] {
        let mut shell = Shell::new(4, |_| false);
        shell.start();
        shell.hold = |effect| matches!(effect, Effect::CasNodeLease { .. });
        renew_lease(&mut shell, MONO_MS + TTL_MS / 3);
        let Some(Effect::CasNodeLease { op, record, .. }) = shell.held.pop() else {
            panic!("the renew timer issues one lease CAS");
        };
        // Peers wait for the gap on top of the time this node serves.
        assert_eq!(record.clock.for_ms, TTL_MS + GAP_MS);
        assert_eq!(
            record.clock.until_ms,
            MONO_MS + TTL_MS / 3 + TTL_MS + GAP_MS
        );
        let effects = shell.send(Event::NodeLeaseCasCompleted {
            op,
            now_mono_ms: MONO_MS + late_ms,
            result: Ok(LeaseCasOutcome::Applied {
                etag: "renewed".into(),
            }),
            stamped_log_state: None,
        });
        assert_eq!(shell.state.node_authoritative(), holds);
        assert_eq!(shell.state.is_fenced(), !holds, "{effects:?}");
    }
}

/// A forced restart cuts the work of its cell off once. A message on a socket
/// whose news came after that used to begin work that nobody cut off any more:
/// the cell stayed on its old code. The socket goes now, and its message waits,
/// like one on a socket that outlives the restart. Those reach the next isolate
/// in the order in which they came, each once.
#[test]
fn a_forced_restart_admits_no_message_any_more() {
    let mut shell = Shell::new(1, |effect| matches!(effect, Effect::CloseWebSocket { .. }));
    shell.start();
    shell.serve(1, "a");
    let opens = |websocket, kind| Event::WebSocketOpened {
        cell: "a".into(),
        websocket,
        kind,
    };
    let says = |request, websocket| Event::WebSocketRequestAt {
        request,
        cell: "a".into(),
        websocket,
        now_ms: NOW_MS,
        now_mono_ms: MONO_MS,
    };
    let admitted = |effects: &[Effect]| -> Vec<u64> {
        let admitted = effects.iter().filter_map(|effect| match effect {
            Effect::Complete { request, result } => {
                assert_eq!(result, &Ok(cello_logic::Route::Local));
                Some(*request)
            }
            _ => None,
        });
        admitted.collect()
    };
    shell.send(opens(7, WebSocketKind::Hibernatable));
    shell.send(says(2, 7));
    let effects = shell.send(Event::RestartRuntime {
        cell: "a".into(),
        now: true,
    });
    assert!(effects.iter().any(|effect| matches!(
        effect,
        Effect::CancelCellActivity { requests, .. } if *requests == [2]
    )));

    let effects = shell.send(opens(8, WebSocketKind::Regular));
    assert!(effects.iter().any(|effect| matches!(
        effect,
        Effect::CloseWebSocket {
            websocket: 8,
            leaves: true,
            ..
        }
    )));
    for (request, websocket) in [(3, 8), (4, 7), (5, 7)] {
        let effects = shell.send(says(request, websocket));
        assert_eq!(admitted(&effects), [0; 0], "{effects:?}");
    }

    let effects = shell.send(Event::ActivityFinished { request: 2 });
    let stop = |effect: &Effect| matches!(effect, Effect::StopRuntime { .. });
    let stop = effects.iter().position(stop).expect("the restart goes on");
    assert_eq!(admitted(&effects[stop..]), [3, 4, 5], "{effects:?}");
    assert!(shell.state.holds_websocket("a", 7));
}

/// A node that leaves starts nothing any more, and a cell whose turn to start
/// comes then goes back to sleep. It used to keep its place in the line until
/// the next event, which a debug build takes for a broken state.
#[test]
fn a_start_that_a_drain_refuses_gives_its_place_back() {
    let mut cfg = config(4);
    cfg.max_activations = 1;
    cfg.max_releases = 1;
    cfg.idle_isolate_ms = Some(1_000);
    cfg.idle_evict_ms = Some(60_000);
    let mut shell = Shell::with_config(
        |effect| match effect {
            Effect::StartRuntime { cell, .. } => cell == "b",
            Effect::EnsureDurable { .. } => true,
            _ => false,
        },
        cfg,
    );
    shell.start();
    shell.serve(1, "a");
    shell.send(Event::LoadSampled {
        load: zero_load(1),
        now_mono_ms: MONO_MS + 1_500,
    });
    let parked = cello_logic::Phase::Parked { epoch: 1 };
    assert_eq!(shell.state.phase("a"), Some(&parked));

    // Another one leaves already, so the drain does not get to this one yet.
    shell.serve(4, "first");
    for (request, cell) in [(2, "b"), (3, "a")] {
        shell.send(Event::RequestAt {
            request,
            cell: cell.into(),
            now_mono_ms: MONO_MS + 1_600,
        });
    }
    let waits = cello_logic::Phase::WaitingActivation;
    assert_eq!(shell.state.phase("a"), Some(&waits));
    shell.send(Event::Evict {
        cell: "first".into(),
    });
    shell.send(Event::ReleaseAll);
    let starts = shell.held.iter().find_map(|effect| match effect {
        Effect::StartRuntime { op, .. } => Some(*op),
        _ => None,
    });
    let op = starts.expect("b starts");
    let effects = shell.send(Event::RuntimeStarted {
        op,
        isolate: None,
        generation: 0,
        result: Ok(()),
    });
    assert!(effects.iter().any(|effect| matches!(
        effect,
        Effect::Complete {
            request: 3,
            result: Err(RequestError::NodeUnavailable)
        }
    )));
}

/// A cell that restarts has cut off its work, and another one waits for its
/// place. The eviction used to come first and end the restart, and the next
/// request called the eviction off: it ran on the isolate that had to go, and
/// nobody remembered that.
#[test]
fn a_restart_comes_before_an_eviction() {
    let mut shell = Shell::new(1, |effect| matches!(effect, Effect::EnsureDurable { .. }));
    shell.start();
    let asks = |request, cell: &str| Event::RequestAt {
        request,
        cell: cell.into(),
        now_mono_ms: MONO_MS,
    };
    shell.send(asks(1, "a"));
    shell.send(Event::RestartRuntime {
        cell: "a".into(),
        now: true,
    });
    shell.send(asks(2, "b"));
    let effects = shell.send(Event::ActivityFinished { request: 1 });
    let at = |wanted: fn(&Effect) -> bool| effects.iter().position(wanted);
    let starts = at(|effect| matches!(effect, Effect::StartRuntime { cell, .. } if cell == "a"));
    let leaves = at(|effect| matches!(effect, Effect::EnsureDurable { cell, .. } if cell == "a"));
    assert!(starts.is_some() && starts < leaves, "{effects:?}");
    // The next request calls the eviction off, and the new isolate takes it.
    let effects = shell.send(asks(3, "a"));
    let served = |effect: &Effect| matches!(effect, Effect::Complete { request: 3, result } if result.is_ok());
    assert!(effects.iter().any(served), "{effects:?}");
}

/// A node gives a cell up, and the answer comes after it stopped waiting. Then
/// another node takes the cell, and offers it back when it leaves. This one
/// used to answer with the epoch it remembered, so the other asked until its
/// process ended.
#[test]
fn a_cell_given_up_long_ago_comes_back_when_it_is_offered() {
    let mut shell = Shell::new(1, |effect| matches!(effect, Effect::ReleaseOwner { .. }));
    shell.start();
    park_dormant(&mut shell);
    shell.send(Event::Rebalance { cells: 1 });
    let Some(Effect::ReleaseOwner { op, .. }) = shell.held.pop() else {
        panic!("the balancing move releases a: {:?}", shell.held);
    };
    shell.send(Event::TimerFired {
        timer: Timer::OperationDeadline { op },
        now_ms: NOW_MS,
        now_mono_ms: MONO_MS,
    });
    let record = OwnerRecord {
        node: None,
        epoch: 2,
        etag: "given up by another".into(),
    };
    shell.owners.insert("a".into(), record);

    shell.send(Event::HandoffRequestAt {
        request: 9,
        cell: "a".into(),
        released_epoch: 2,
        now_ms: NOW_MS,
        now_mono_ms: MONO_MS,
    });
    assert_eq!(shell.state.accepted_epoch("a"), Some(3));
}

/// A client that writes without a pause, and proofs that take a while: there was
/// always one on its way, so the restart found no moment for it and the cell
/// answered nobody until its time was over. Once its code is done, no message
/// joins the proofs that it waits for. While its code still runs, they all get
/// through, because it can be waiting for one.
#[test]
fn a_restart_that_waits_for_proofs_admits_no_message_any_more() {
    let mut shell = Shell::new(4, |effect| matches!(effect, Effect::AwaitDurable { .. }));
    shell.start();
    shell.serve_socket(2, "a");
    shell.deploy();
    assert!(shell.says(3, "a"), "the handler of 2 can wait for it");
    shell.writes(3);
    assert!(shell.says(4, "a"));
    shell.writes(4);
    shell.writes(2);
    assert!(!shell.says(5, "a"), "only proofs are left");

    let stops = |effects: &[Effect]| {
        let stop = |effect: &Effect| matches!(effect, Effect::StopRuntime { .. });
        effects.iter().position(stop)
    };
    for position in [3, 4, 2] {
        let op = held_gate_op_for_position(&shell.held, position);
        let effects = shell.send(Event::DurableReached {
            op,
            result: Ok(position),
            source: ProofSource::Fleet,
        });
        let released = effects.iter().position(|effect| {
            matches!(effect, Effect::Release { request, result: Ok(()), .. } if *request == position)
        });
        let released = released.expect("what was written is acknowledged");
        match stops(&effects) {
            Some(stop) => {
                assert!(position == 2 && released < stop, "{effects:?}");
                assert!(completes(&effects[stop..], 5), "{effects:?}");
            }
            None => assert_ne!(position, 2, "{effects:?}"),
        }
        assert!(position == 2 || !shell.says(10 + position, "a"));
    }
}

/// An alarm is code like any other: while it runs, messages get through, and
/// once it only waits for its proof, they do not.
#[test]
fn a_restart_admits_messages_while_an_alarm_runs_but_not_while_it_waits() {
    let mut shell = Shell::new(4, |effect| {
        matches!(
            effect,
            Effect::AwaitDurable { .. } | Effect::FireAlarm { .. }
        )
    });
    shell.start();
    shell.serve_socket(2, "a");
    shell.send(Event::ActivityFinished { request: 2 });
    shell.observe_alarm("a", NOW_MS as i64 - 1);
    let due = |timer: &&Timer| matches!(timer, Timer::CellAlarm { .. });
    let timer = shell.timers.iter().rev().find(due).cloned();
    shell.send(Event::TimerFired {
        timer: timer.expect("the observed alarm arms its timer"),
        now_ms: NOW_MS,
        now_mono_ms: MONO_MS,
    });
    let Some(Effect::FireAlarm {
        op, cell, epoch, ..
    }) = shell.held.pop()
    else {
        panic!("the due alarm fires: {:?}", shell.held);
    };
    shell.deploy();
    assert!(shell.says(3, "a"), "the alarm can wait for it");
    shell.send(Event::ActivityFinished { request: 3 });
    assert!(shell.says(4, "a"), "the alarm still runs");
    shell.send(Event::ActivityFinished { request: 4 });
    shell.send(Event::AlarmFinished {
        op,
        cell,
        epoch,
        now_ms: NOW_MS,
        now_mono_ms: MONO_MS,
        result: Ok((AlarmSnapshot::without_wake(None), true, Some(2))),
    });
    assert!(!shell.says(5, "a"), "only its proof is left");
    shell.state.validate().expect("state invariant");
}

/// An effect of a handler waits for its proof on its own, and can outlast the
/// handler. It is no code either.
#[test]
fn a_restart_admits_no_message_while_an_effect_waits_for_its_proof() {
    let mut shell = Shell::new(4, |effect| matches!(effect, Effect::AwaitDurable { .. }));
    shell.start();
    shell.serve_socket(2, "a");
    shell.deploy();
    let gate = shell.send(Event::GateRequestAt {
        request: 3,
        cell: "a".into(),
        now_mono_ms: MONO_MS,
    });
    assert!(completes(&gate, 3), "{gate:?}");
    shell.send(Event::OutputAt {
        request: 3,
        channel: Channel::Fetch,
        position: Some(3),
        observed: None,
        epoch: None,
        now_mono_ms: MONO_MS,
    });
    assert!(shell.says(4, "a"), "the handler of 2 still runs");
    shell.send(Event::ActivityFinished { request: 4 });
    shell.send(Event::ActivityFinished { request: 2 });
    assert!(!shell.says(5, "a"), "only its proof is left");
    shell.state.validate().expect("state invariant");
}

/// One outbound socket too many is refused, and its cell stays. It hears of the
/// close like of any other, so the shell must not take the socket away from it.
#[test]
fn a_socket_over_the_limit_still_belongs_to_its_cell() {
    let mut shell = Shell::new(4, |effect| matches!(effect, Effect::CloseWebSocket { .. }));
    shell.start();
    shell.serve(1, "a");
    let refused = (0..33).filter_map(|websocket| {
        let effects = shell.send(Event::WebSocketOpened {
            cell: "a".into(),
            websocket,
            kind: WebSocketKind::Outbound,
        });
        effects.into_iter().find_map(|effect| match effect {
            Effect::CloseWebSocket {
                websocket, leaves, ..
            } => Some((websocket, leaves)),
            _ => None,
        })
    });
    assert_eq!(refused.collect::<Vec<_>>(), [(32, false)]);
}
