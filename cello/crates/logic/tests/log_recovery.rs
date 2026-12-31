// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
// Modified by Ryuz Corp (Cello): tests of the recovery state machine.
// Copyright 2026 Deno Land Inc. Apache-2.0 license.

//! Single paths through [`Recovery`]. Every order of events, with two and
//! three nodes, is the job of the model checker that runs the same code.

use std::collections::BTreeSet;

use cello_logic::log_recovery::*;
use cello_logic::log_tier::*;
use proptest::prelude::*;

const TIMING: Timing = Timing {
    grace_ms: 20_000,
    ask_gap_ms: 90_000,
    heartbeat_ms: 5_000,
    claim_ttl_ms: 30_000,
};

/// Node "a" recovers a log whose rows are on "b".
struct Run {
    recovery: Recovery,
    record: LogRecord,
    over: bool,
    now_ms: u64,
    writes: Writes,
}

impl Run {
    fn new() -> Self {
        let ensemble = BTreeSet::from(["b".to_string()]);
        Self {
            recovery: Recovery::new("a".into(), TIMING),
            record: create_record(ensemble, 0).unwrap(),
            over: true,
            now_ms: 1_000_000,
            writes: Writes::default(),
        }
    }

    fn now(&self) -> Now {
        Now {
            mono_ms: self.now_ms,
            wall_ms: self.now_ms,
            writes: self.writes,
        }
    }

    /// Answer every read and write, up to the next step that takes time.
    fn settle(&mut self, mut step: Step) -> Step {
        loop {
            let now = self.now();
            step = match step {
                Step::Read => {
                    let found = Found {
                        record: &self.record,
                        over: self.over,
                        fleet_acks: true,
                    };
                    self.recovery.step(Event::Record(Some(found)), now)
                }
                Step::Write(record) => {
                    self.record = record;
                    self.took();
                    self.recovery.step(Event::Wrote(true), now)
                }
                step => return step,
            };
        }
    }

    fn took(&mut self) {
        self.writes.took(self.now_ms, &TIMING);
    }

    fn begin(&mut self, mode: Mode) -> Step {
        let step = self.recovery.begin(mode);
        self.settle(step)
    }

    fn step(&mut self, event: Event<'_>) -> Step {
        let step = self.recovery.step(event, self.now());
        self.settle(step)
    }

    fn answer(&mut self, answer: Answer) -> Step {
        self.step(Event::Answers(vec![("b".into(), answer)]))
    }

    /// "b" stays silent for `seconds`, and the bucket shows `sign` of it. "a"
    /// writes every second.
    fn silence(&mut self, seconds: u64, sign: impl Fn(u64) -> LifeSign) -> Step {
        let mut step = Step::Ask;
        for _ in 0..seconds {
            assert_eq!(step, Step::Ask);
            self.took();
            step = self.answer(Answer::Silent(sign(self.now_ms)));
            if step != Step::Wait(None) {
                break;
            }
            self.now_ms += 1_000;
            step = self.step(Event::Waited);
        }
        step
    }
}

fn dead(_: u64) -> LifeSign {
    LifeSign {
        expires_ms: 0,
        owner_ms: None,
    }
}

#[test]
fn a_complete_copy_goes_into_the_bucket_and_the_log_is_sealed() {
    let mut run = Run::new();
    assert_eq!(run.begin(Mode::Sweep), Step::Ask);
    assert_eq!(run.record.claimant.as_deref(), Some("a"));
    assert_eq!(run.answer(Answer::Complete), Step::BringIn { loss: false });
    assert_eq!(run.step(Event::BroughtIn), Step::Done);
    assert_eq!(run.record.state, LogState::Sealed);
}

#[test]
fn a_boot_without_a_copy_gives_the_claim_back_and_shows_that_it_waits() {
    let mut run = Run::new();
    assert_eq!(run.begin(Mode::Boot), Step::Ask);
    assert_eq!(run.answer(Answer::Silent(dead(0))), Step::Wait(None));
    assert!(recovery_unclaimed(&run.record));
    assert_eq!(run.record.owner_ms, Some(run.now_ms));
    // It asks on without the claim, and beats on its own log.
    run.now_ms += TIMING.heartbeat_ms;
    assert_eq!(run.step(Event::Waited), Step::Ask);
    assert!(recovery_unclaimed(&run.record));
    let now = run.now();
    assert!(run.recovery.beat_due(now));
    let beat = run.recovery.beat(&run.record, now).unwrap();
    assert_eq!((beat.claimant, beat.owner_ms), (None, Some(now.wall_ms)));
    // Only what it brings in needs the claim.
    assert_eq!(run.answer(Answer::Complete), Step::BringIn { loss: false });
    assert_eq!(run.record.claimant.as_deref(), Some("a"));
}

/// "b" has only a damaged copy. A silent "c" may have a sound one, so it gets
/// its time as if "b" had nothing. After that "b" shows what is missing.
#[test]
fn a_damaged_copy_does_not_end_the_wait_for_a_silent_member() {
    let mut run = Run::new();
    assert_eq!(run.begin(Mode::Boot), Step::Ask);
    let asked_ms = run.now_ms;
    loop {
        run.took();
        let silent = Answer::Silent(dead(0));
        let answers = vec![("b".into(), Answer::Damaged), ("c".into(), silent)];
        let step = run.step(Event::Answers(answers));
        if step == (Step::BringIn { loss: false }) {
            break;
        }
        assert_eq!(step, Step::Wait(None));
        run.now_ms += 1_000;
        assert_eq!(run.step(Event::Waited), Step::Ask);
        assert!(run.now_ms - asked_ms < 2 * TIMING.grace_ms);
    }
    assert!(run.now_ms - asked_ms >= TIMING.grace_ms);
}

/// A sweep is not the node whose log this is: it leaves no sign of life.
#[test]
fn a_sweep_without_a_copy_gives_the_claim_back() {
    let mut run = Run::new();
    assert_eq!(run.begin(Mode::Sweep), Step::Ask);
    let step = run.answer(Answer::Silent(dead(0)));
    assert_eq!(step, Step::Stop(Stop::Undecided));
    assert!(recovery_unclaimed(&run.record));
    assert_eq!((run.record.claimed_ms, run.record.owner_ms), (None, None));
}

/// Another node uploads its log, and that can take long. The node must not
/// look dead meanwhile: the others may need what is on its disk.
#[test]
fn a_boot_shows_that_it_is_up_behind_the_claim_of_another_node() {
    let mut run = Run::new();
    run.record = start_recovery(&run.record, "c", run.now_ms).unwrap();
    assert_eq!(run.begin(Mode::Boot), Step::Wait(Some("c".into())));
    let now = run.now();
    assert!(run.recovery.beat_due(now));
    let beat = run.recovery.beat(&run.record, now).unwrap();
    assert_eq!(beat.claimant.as_deref(), Some("c"));
    assert_eq!(beat.owner_ms, Some(now.wall_ms));
    // The sign stays when the log is sealed. Without it the node would look
    // to the others as it did before it came up.
    let sealed = finish_recovery(&beat, 0).unwrap();
    assert_eq!(sealed.owner_ms, beat.owner_ms);
    // And it goes on beating while it still gathers what is sealed by now.
    let later = Now {
        mono_ms: now.mono_ms + 5_000,
        wall_ms: now.wall_ms + 5_000,
        writes: run.writes,
    };
    let beat = run.recovery.beat(&sealed, later).unwrap();
    assert_eq!(beat.state, LogState::Sealed);
    assert_eq!(beat.owner_ms, Some(later.wall_ms));
}

#[test]
fn a_silent_member_is_given_up_after_the_grace_and_the_loss_is_recorded() {
    let mut run = Run::new();
    assert_eq!(run.begin(Mode::Boot), Step::Ask);
    let start = run.now_ms;
    assert_eq!(run.silence(60, dead), Step::BringIn { loss: true });
    assert_eq!(run.now_ms - start, TIMING.grace_ms);
    assert_eq!(run.record.claimant.as_deref(), Some("a"));
}

#[test]
fn a_member_that_serves_or_boots_is_not_given_up() {
    let serves = |now: u64| LifeSign {
        expires_ms: now + 5_000,
        owner_ms: None,
    };
    // Its clock is far behind, and it writes only every fifth second.
    let boots = |now: u64| LifeSign {
        expires_ms: 0,
        owner_ms: Some(now / 5_000),
    };
    for sign in [&serves as &dyn Fn(u64) -> LifeSign, &boots] {
        let mut run = Run::new();
        assert_eq!(run.begin(Mode::Boot), Step::Ask);
        assert_eq!(run.silence(300, sign), Step::Ask);
        assert!(run.recovery.silent["b"].left_ms.is_none());
    }
}

/// While the bucket takes nothing, nobody can leave a sign of life there.
/// What a node did not say in that time proves nothing about it.
#[test]
fn silence_does_not_count_while_the_bucket_fails() {
    let mut run = Run::new();
    assert_eq!(run.begin(Mode::Boot), Step::Ask);
    assert_eq!(run.silence(15, dead), Step::Ask);
    // Even a short failure: the other node may have come up during it.
    for _ in 0..3 {
        run.writes.failed();
        assert_eq!(run.step(Event::Failed), Step::Wait(None));
        // It says that it is up as soon as it can.
        assert!(run.recovery.beat_due(run.now()));
        run.now_ms += 1_000;
        assert_eq!(run.step(Event::Waited), Step::Ask);
        assert_eq!(run.answer(Answer::Silent(dead(0))), Step::Wait(None));
    }
    let back = run.now_ms;
    assert_eq!(run.step(Event::Waited), Step::Ask);
    assert_eq!(run.silence(60, dead), Step::BringIn { loss: true });
    assert_eq!(run.now_ms - back, TIMING.grace_ms);
}

/// A full bucket goes on answering, and may refuse only what others write.
/// So what counts is a write of this node that got through, not an answer.
#[test]
fn silence_counts_only_while_own_writes_get_through() {
    let mut run = Run::new();
    assert_eq!(run.begin(Mode::Boot), Step::Ask);
    for _ in 0..600 {
        assert_eq!(run.answer(Answer::Silent(dead(0))), Step::Wait(None));
        run.now_ms += 1_000;
        assert_eq!(run.step(Event::Waited), Step::Ask);
    }
    // A write that got through only after so long proves nothing about before.
    run.took();
    assert_eq!(run.answer(Answer::Silent(dead(0))), Step::Wait(None));
    assert_eq!(run.recovery.silent["b"].left_ms, Some(TIMING.grace_ms));
}

/// A sweep that comes back after a long pause has not asked meanwhile.
#[test]
fn a_pause_without_questions_does_not_count() {
    let mut run = Run::new();
    for _ in 0..4 {
        assert_eq!(run.begin(Mode::Sweep), Step::Ask);
        let step = run.answer(Answer::Silent(dead(0)));
        assert_eq!(step, Step::Stop(Stop::Undecided));
        run.now_ms += TIMING.ask_gap_ms + 1;
    }
}

#[test]
fn a_member_that_refuses_is_up_and_says_why() {
    let mut run = Run::new();
    assert_eq!(run.begin(Mode::Boot), Step::Ask);
    for _ in 0..100 {
        let refused = Answer::Refused("disk is broken".into());
        assert_eq!(run.answer(refused), Step::Wait(None));
        run.now_ms += 1_000;
        assert_eq!(run.step(Event::Waited), Step::Ask);
    }
    let silence = &run.recovery.silent["b"];
    assert_eq!(silence.error.as_deref(), Some("disk is broken"));
    assert_eq!(silence.left_ms, None);
}

#[test]
fn a_live_claim_is_left_alone_and_a_stale_one_taken_over() {
    let mut run = Run::new();
    run.record = start_recovery(&run.record, "c", run.now_ms).unwrap();
    assert_eq!(run.begin(Mode::Sweep), Step::Stop(Stop::AnotherIsOnIt));
    assert_eq!(run.begin(Mode::Boot), Step::Wait(Some("c".into())));
    run.now_ms += TIMING.claim_ttl_ms;
    assert_eq!(run.step(Event::Waited), Step::Ask);
    assert_eq!(run.record.claimant.as_deref(), Some("a"));
}

/// The clock of the other node is an hour ahead or behind. Its claim lives as
/// long as it moves, and dies when it stands still.
#[test]
fn a_claim_counts_by_its_heartbeats_and_not_by_the_time_on_it() {
    for ahead in [true, false] {
        let mut run = Run::new();
        run.now_ms = 10_000_000;
        let its_clock = |now: u64| {
            if ahead {
                now + 3_600_000
            } else {
                now - 3_600_000
            }
        };
        run.record = start_recovery(&run.record, "c", its_clock(run.now_ms)).unwrap();
        assert_eq!(run.begin(Mode::Boot), Step::Wait(Some("c".into())));
        for _ in 0..20 {
            run.now_ms += TIMING.heartbeat_ms;
            run.record = refresh_recovery(&run.record, "c", its_clock(run.now_ms)).unwrap();
            assert_eq!(run.step(Event::Waited), Step::Wait(Some("c".into())));
        }
        run.now_ms += TIMING.claim_ttl_ms - 1;
        assert_eq!(run.step(Event::Waited), Step::Wait(Some("c".into())));
        run.now_ms += 1;
        assert_eq!(run.step(Event::Waited), Step::Ask);
        assert_eq!(run.record.claimant.as_deref(), Some("a"));
    }
}

/// The member wrote its last lease with a clock that is an hour ahead.
#[test]
fn a_lease_from_a_fast_clock_does_not_lengthen_the_grace() {
    let mut run = Run::new();
    assert_eq!(run.begin(Mode::Boot), Step::Ask);
    let start = run.now_ms;
    let sign = |_| LifeSign {
        expires_ms: start + 3_600_000,
        owner_ms: None,
    };
    assert_eq!(run.silence(60, sign), Step::BringIn { loss: true });
    assert_eq!(run.now_ms - start, TIMING.grace_ms);
}

#[test]
fn a_session_that_may_still_run_is_not_fenced() {
    let mut run = Run::new();
    run.over = false;
    assert_eq!(run.begin(Mode::Sweep), Step::Stop(Stop::LeaseLive));
    assert_eq!(run.record.state, LogState::Open);
    run.over = true;
    assert_eq!(run.begin(Mode::Sweep), Step::Ask);
}

/// It looked dead while it uploaded, and another node took over.
#[test]
fn the_log_is_not_sealed_without_the_claim() {
    let mut run = Run::new();
    assert_eq!(run.begin(Mode::Sweep), Step::Ask);
    assert_eq!(run.answer(Answer::Complete), Step::BringIn { loss: false });
    let later = run.now_ms + TIMING.claim_ttl_ms;
    run.record = take_over_recovery(&run.record, "c", later).unwrap();
    let now = run.now();
    let beat = run.recovery.beat(&run.record, now);
    assert_eq!(beat, Err(Stop::TakenOver));
    assert_eq!(run.step(Event::BroughtIn), Step::Stop(Stop::TakenOver));
    assert_eq!(run.record.state, LogState::Recovering);

    // A node that boots still shows that it is up, and then waits.
    let mut run = Run::new();
    assert_eq!(run.begin(Mode::Boot), Step::Ask);
    run.now_ms += TIMING.claim_ttl_ms;
    let taken = take_over_recovery(&run.record, "c", run.now_ms);
    let now = run.now();
    run.record = run.recovery.beat(&taken.unwrap(), now).unwrap();
    assert_eq!(run.record.owner_ms, Some(now.wall_ms));
    assert_eq!(run.answer(Answer::Complete), Step::Wait(Some("c".into())));
}

/// A record that moved is read again. Giving the claim back and sealing do
/// not start over for it.
#[test]
fn a_lost_write_reads_again() {
    let mut run = Run::new();
    let now = run.now();
    let found = Found {
        record: &run.record.clone(),
        over: true,
        fleet_acks: true,
    };
    let mut step = run.recovery.begin(Mode::Sweep);
    for _ in 0..5 {
        assert_eq!(step, Step::Read);
        let claim = run.recovery.step(Event::Record(Some(found)), now);
        assert!(matches!(claim, Step::Write(_)));
        step = run.recovery.step(Event::Wrote(false), now);
    }
    assert_eq!(step, Step::Stop(Stop::LostEveryRace));

    assert_eq!(run.begin(Mode::Sweep), Step::Ask);
    for (event, phase) in [
        (
            Event::Answers(vec![("b".into(), Answer::Silent(dead(0)))]),
            Phase::Release,
        ),
        (Event::BroughtIn, Phase::Seal),
    ] {
        if phase == Phase::Seal {
            run.begin(Mode::Sweep);
            run.answer(Answer::Complete);
        }
        assert_eq!(run.recovery.step(event, now), Step::Read);
        let found = Found {
            record: &run.record.clone(),
            ..found
        };
        let write = run.recovery.step(Event::Record(Some(found)), now);
        assert!(matches!(write, Step::Write(_)));
        assert_eq!(run.recovery.step(Event::Wrote(false), now), Step::Read);
        assert_eq!(run.recovery.phase, phase);
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: std::env::var("PROPTEST_CASES").ok().and_then(|n| n.parse().ok()).unwrap_or(2_000),
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    /// A member that answers and cannot hand out its rows, or whose lease
    /// cannot be read, is never given up, whatever it said before. Only
    /// silence for the whole grace is.
    #[test]
    fn a_refusal_or_an_unread_lease_is_never_given_up(
        said in prop::collection::vec((0..3_u8, 500..8_000_u64), 1..200),
        boot in any::<bool>(),
    ) {
        let mut run = Run::new();
        let mut silent_ms = 0_u64;
        for (what, ms) in said {
            run.writes.took(run.now_ms, &TIMING);
            let mode = if boot { Mode::Boot } else { Mode::Sweep };
            if run.begin(mode) == Step::Ask {
                let answer = match what {
                    0 => Answer::Refused("disk".into()),
                    1 => Answer::Unread,
                    _ => Answer::Silent(LifeSign::default()),
                };
                if matches!(answer, Answer::Refused(_)) {
                    silent_ms = 0;
                }
                if let Step::BringIn { loss } = run.answer(answer) {
                    prop_assert!(loss && what == 2 && silent_ms >= TIMING.grace_ms, "given up after {silent_ms} ms, answer {what}");
                    return Ok(());
                }
            }
            run.now_ms += ms;
            silent_ms += ms;
        }
    }
}
