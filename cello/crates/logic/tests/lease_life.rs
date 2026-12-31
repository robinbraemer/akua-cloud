// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
// Modified by Ryuz Corp (Cello): random schedules for judging a peer's lease.

//! A peer renews, stalls, crashes and starts again; this node hears its clock
//! now and then and reads its lease now and then. Every delay is random, the
//! two monotonic clocks run at slightly different rates, and every wall clock
//! reading is arbitrary. Whatever happens, a lease that is judged over must be
//! over on the clock of the process that wrote it, and stay over.

use cello_logic::lease_life::{LeaseClock, LeaseLife, LeaseLives, LeaseRead};
use cello_logic::NodeLeaseRecord;
use proptest::prelude::*;

const TTL_MS: u64 = 5_000;
/// Between the end of serving and the end the lease names.
const GAP_MS: u64 = 250;

/// A monotonic clock over real time, which nobody in the fleet can see.
#[derive(Clone, Copy, Debug)]
struct Clock {
    base_ms: u64,
    ppm: i64,
}

impl Clock {
    fn at(self, real_ms: u64) -> u64 {
        self.base_ms + (real_ms as i64 + real_ms as i64 * self.ppm / 1_000_000) as u64
    }

    /// The first instant of real time at which this clock reads `mono_ms`.
    fn when(self, mono_ms: u64) -> u64 {
        let mut real = (mono_ms - self.base_ms) * 1_000_000 / (1_000_000 + self.ppm) as u64;
        real = real.saturating_sub(2);
        while self.at(real) < mono_ms {
            real += 1;
        }
        real
    }
}

/// One process of the peer: its records with the instant each one landed, and
/// the instant on its own clock at which it stopped serving.
#[derive(Clone, Debug)]
struct Process {
    id: u64,
    clock: Clock,
    writes: Vec<(u64, NodeLeaseRecord)>,
    until_mono_ms: u64,
}

#[derive(Clone, Debug)]
struct Life {
    clock: Clock,
    /// Whether it names its clock. A process from before that field does not.
    named: bool,
    pause_ms: u64,
    /// For each renewal: wait before it is sent, time it takes to land, and
    /// what the wall clock claims.
    renewals: Vec<(u64, u64, u64)>,
}

fn process(id: u64, start_ms: u64, life: &Life) -> Process {
    let mut made = Process {
        id,
        clock: life.clock,
        writes: Vec::new(),
        until_mono_ms: 0,
    };
    let mut now = start_ms;
    for &(wait, takes, wall_ms) in &life.renewals {
        now += wait;
        let sent = life.clock.at(now);
        let until_ms = sent + TTL_MS;
        let landed = now + takes;
        let first = made.writes.is_empty();
        // The core refuses a renewal that lands after the lease it extends.
        let in_time = life.clock.at(landed) < if first { until_ms } else { made.until_mono_ms };
        let record = NodeLeaseRecord {
            node: "a".into(),
            addr: "a".into(),
            expires_ms: wall_ms,
            clock: if life.named {
                LeaseClock {
                    id,
                    until_ms: until_ms + GAP_MS,
                    for_ms: TTL_MS + GAP_MS,
                }
            } else {
                LeaseClock::default()
            },
            peer_protocol: 1,
            generation: id.to_string(),
            log_state: None,
            etag: String::new(),
        };
        made.writes.push((landed, record));
        now = landed;
        if !in_time {
            break;
        }
        made.until_mono_ms = until_ms;
    }
    made
}

fn clock() -> impl Strategy<Value = Clock> {
    (
        0..100_000_u64,
        prop_oneof![Just(-499), Just(499), -499..499_i64],
    )
        .prop_map(|(base_ms, ppm)| Clock { base_ms, ppm })
}

fn life() -> impl Strategy<Value = Life> {
    let wall = prop_oneof![1..200_000_u64, Just(u64::MAX)];
    let renewals = prop::collection::vec((0..4_000_u64, 0..4_000_u64, wall), 1..8);
    let named = prop::bool::weighted(0.8);
    (clock(), named, 0..8_000_u64, renewals).prop_map(|(clock, named, pause_ms, renewals)| Life {
        clock,
        named,
        pause_ms,
        renewals,
    })
}

/// What this node does: hear the clock or read the lease. Three instants of
/// real time: started, happened at the peer or in the store, answered.
#[derive(Clone, Copy, Debug)]
enum Step {
    Hear,
    Read { wall_ms: u64 },
}

fn steps() -> impl Strategy<Value = Vec<(u64, u64, u64, Step)>> {
    let step = prop_oneof![
        Just(Step::Hear),
        (0..200_000_u64).prop_map(|wall_ms| Step::Read { wall_ms }),
        (0..200_000_u64).prop_map(|wall_ms| Step::Read { wall_ms }),
    ];
    let one = (0..60_000_u64, 0..3_000_u64, 0..3_000_u64, step);
    prop::collection::vec(one, 1..40).prop_map(|mut all| {
        // The node learns things in the order of the answers.
        all.sort_by_key(|(start, there, back, _)| start + there + back);
        all
    })
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: std::env::var("PROPTEST_CASES").ok().and_then(|n| n.parse().ok()).unwrap_or(4_096),
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn a_lease_judged_over_is_over(
        mine in clock(),
        lives in prop::collection::vec(life(), 1..4),
        steps in steps(),
    ) {
        let mut processes: Vec<Process> = Vec::new();
        let mut now = 0;
        for (n, life) in lives.iter().enumerate() {
            now += life.pause_ms;
            let made = process(n as u64 + 1, now, life);
            now = made.writes.last().unwrap().0;
            processes.push(made);
        }
        let mut known = LeaseLives::default();
        for (start, there, back, step) in steps {
            let (happened, answered) = (start + there, start + there + back);
            let landed = |process: &Process| process.writes.iter().rposition(|w| w.0 <= happened);
            let Some((process, write)) = processes
                .iter()
                .rev()
                .find_map(|process| Some((process, landed(process)?)))
            else {
                continue;
            };
            let Step::Read { wall_ms } = step else {
                let said = process.clock.at(happened);
                known.heard("a", process.id, said, mine.at(answered));
                continue;
            };
            let lease = &process.writes[write].1;
            let read = LeaseRead {
                asked_ms: wall_ms,
                asked_mono_ms: mine.at(start),
                answered_mono_ms: mine.at(answered),
            };
            let verdict = known.clone().judge(lease, read, TTL_MS);
            prop_assert_eq!(verdict, known.judge(lease, read, TTL_MS));
            match verdict {
                LeaseLife::Over => {
                    let known = lease.clock.id != 0;
                    let end = process.until_mono_ms + if known { GAP_MS } else { 0 };
                    prop_assert!(process.clock.at(start) >= end, "taken over {} ms too early", end - process.clock.at(start));
                    // Without a clock both signs must agree.
                    prop_assert!(known || lease.expires_ms <= wall_ms);
                }
                // Whoever waits as told and finds the record untouched is done.
                LeaseLife::Running { until_mono_ms } | LeaseLife::Unproven { until_mono_ms } => {
                    prop_assert!(until_mono_ms <= mine.at(answered) + TTL_MS + GAP_MS + 10);
                    let again = LeaseRead {
                        asked_ms: wall_ms,
                        asked_mono_ms: until_mono_ms,
                        answered_mono_ms: until_mono_ms,
                    };
                    let wall_agrees = lease.clock.id != 0 || lease.expires_ms <= wall_ms;
                    prop_assert_eq!(known.clone().judge(lease, again, TTL_MS) == LeaseLife::Over, wall_agrees);
                }
            }
        }
    }

    /// The moment that counts: the peer loses power. This node heard it once,
    /// `ago` before, and takes over as soon as the lease ends, not a whole
    /// lease later.
    #[test]
    fn one_word_from_the_peer_is_enough_to_be_on_time(
        mine in clock(),
        theirs in clock(),
        ago in 0..10_000_u64,
        back in 0..50_u64,
        wall_ms in 0..200_000_u64,
    ) {
        let mut known = LeaseLives::default();
        let heard = 20_000 - ago;
        known.heard("a", 7, theirs.at(heard), mine.at(heard + back));
        let life = Life { clock: theirs, named: true, pause_ms: 0, renewals: vec![(20_000, 0, wall_ms.max(1))] };
        let peer = process(7, 0, &life);
        // Its last renewal was at 20 s, and nobody has read that one before.
        let end = 25_000 + GAP_MS + back + 30;
        let read = |real: u64| LeaseRead {
            asked_ms: wall_ms,
            asked_mono_ms: mine.at(real),
            answered_mono_ms: mine.at(real),
        };
        prop_assert_eq!(known.judge(&peer.writes[0].1, read(end), TTL_MS), LeaseLife::Over);
    }

    /// Hours can lie between the word and the lease it is used for, so the
    /// drift of two clocks counts. The wait ends after the peer stopped, and no
    /// message, however slow or old, makes it longer.
    #[test]
    fn the_wait_ends_after_the_lease_and_no_word_prolongs_it(
        mine in clock(),
        old in clock(),
        theirs in clock(),
        words in prop::collection::vec((0..36_000_000_u64, prop_oneof![0..50_u64, 0..20_000_u64], any::<bool>()), 1..6),
        gap in 0..5_000_u64,
    ) {
        let mut words = words;
        words.sort_by_key(|(sent, back, _)| sent + back);
        let last = words.last().map(|(sent, back, _)| sent + back).unwrap();
        let life = Life { clock: theirs, named: true, pause_ms: 0, renewals: vec![(last, 0, 1)] };
        let peer = process(7, 0, &life);
        let read = LeaseRead {
            asked_ms: 1,
            asked_mono_ms: mine.at(last + gap),
            answered_mono_ms: mine.at(last + gap),
        };
        let until = |words: &[(u64, u64, bool)]| {
            let mut known = LeaseLives::default();
            for &(sent, back, before) in words {
                let (id, clock) = if before { (6, old) } else { (7, theirs) };
                known.heard("a", id, clock.at(sent), mine.at(sent + back));
            }
            match known.judge(&peer.writes[0].1, read, TTL_MS) {
                LeaseLife::Over => mine.at(last + gap),
                LeaseLife::Running { until_mono_ms } | LeaseLife::Unproven { until_mono_ms } => until_mono_ms,
            }
        };
        // The process before the last one speaks first.
        words.sort_by_key(|(_, _, before)| !before);
        let all = until(&words);
        prop_assert!(theirs.at(mine.when(all)) >= peer.until_mono_ms + GAP_MS);
        for word in &words {
            prop_assert!(all <= until(std::slice::from_ref(word)) + 2);
        }
    }
}
