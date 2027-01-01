// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
//! Which run of a facet may open its database.
//!
//! A facet is one database, and each run of it opens that database for itself.
//! An abort ends the run that is there and every call still on its way to it,
//! so that the run created next is alone. Both answers are read and changed
//! under one lock here. The turns that open and close a database take place
//! elsewhere, one after the other in the isolate that runs the facet.

use std::collections::HashMap;

/// A facet's database: its root and its path below it.
pub(super) type FacetKey = (String, Vec<String>);
/// The close of an aborted facet run; `None` until it ends.
pub(super) type FacetClose = tokio::sync::watch::Receiver<Option<Result<(), String>>>;

#[derive(Default)]
pub(super) struct FacetRuns {
    next_call: u64,
    /// The calls that have not reached their facet yet, and why one may not
    /// any more.
    starting: HashMap<u64, (FacetKey, Option<String>)>,
    /// The closes still running, by the database each one releases.
    closes: HashMap<FacetKey, FacetClose>,
}

impl FacetRuns {
    /// A call leaves for its facet, in the turn that makes it.
    pub(super) fn start(&mut self, facet: FacetKey) -> u64 {
        self.next_call += 1;
        self.starting.insert(self.next_call, (facet, None));
        self.next_call
    }

    /// The call reached its facet, or gave up.
    pub(super) fn arrived(&mut self, call: u64) {
        self.starting.remove(&call);
    }

    /// Whether the call may still open its facet. Ask in the turn that opens:
    /// an abort that comes later closes in a turn behind this one.
    pub(super) fn may_open(&self, call: u64) -> Result<(), String> {
        let (_, aborted) = self.starting.get(&call).ok_or("the facet call is over")?;
        aborted.clone().map_or(Ok(()), Err)
    }

    /// End the run of `facet` and of every facet below it, for `reason`.
    /// `close` ends it where it is open. Answers the close of an earlier run that is still
    /// going on: `close` has to wait for it, because the next run waits for
    /// `close` alone.
    pub(super) fn abort(
        &mut self,
        facet: &FacetKey,
        close: FacetClose,
        reason: &str,
    ) -> Option<FacetClose> {
        for ((root, path), aborted) in self.starting.values_mut() {
            if *root == facet.0 && path.starts_with(&facet.1) {
                aborted.get_or_insert_with(|| reason.to_string());
            }
        }
        self.closes.insert(facet.clone(), close)
    }

    /// The close that the next run of `facet` has to wait for.
    pub(super) fn closing(&self, facet: &FacetKey) -> Option<FacetClose> {
        self.closes.get(facet).cloned()
    }

    /// `close` is over, however it ended.
    pub(super) fn closed(&mut self, facet: &FacetKey, close: &FacetClose) {
        let current = self.closes.get(facet);
        if current.is_some_and(|current| current.same_channel(close)) {
            self.closes.remove(facet);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashSet, VecDeque};
    use tokio::sync::watch;

    const RUNS: usize = 3;

    /// What waits for its turn in one isolate.
    #[derive(Clone, Debug)]
    enum Turn {
        Open { run: usize, call: u64 },
        Close { run: usize },
    }

    /// One step of the world around the decisions.
    #[derive(Clone, Copy, Debug)]
    enum Step {
        /// The parent calls the run that is current.
        Call,
        /// The parent aborts it, and the next `get` names another run.
        Abort,
        /// A call goes on once the close it found has ended.
        Queue(usize),
        /// A call has waited long enough, and goes on without that.
        GiveUp(usize),
        /// An isolate takes its next turn.
        Turn(usize),
        /// A close reports, once the one before it has.
        Report(usize),
    }

    struct Call {
        run: usize,
        id: u64,
        waits: Option<FacetClose>,
        gave_up: bool,
        queued: bool,
    }

    struct Close {
        run: usize,
        sender: watch::Sender<Option<Result<(), String>>>,
        receiver: FacetClose,
        before: Option<FacetClose>,
        turned: bool,
        reported: bool,
    }

    /// The real decisions, and around them turns in two isolates. A run of a
    /// class from a loaded Worker takes its turns in that Worker's isolate.
    #[derive(Default)]
    struct World {
        runs: FacetRuns,
        /// The isolate of each run.
        homes: [usize; RUNS],
        current: usize,
        calls: Vec<Call>,
        closes: Vec<Close>,
        isolates: [VecDeque<Turn>; 2],
        open: Vec<usize>,
        answered: Vec<usize>,
    }

    fn facet() -> FacetKey {
        ("root".into(), vec!["facet".into()])
    }

    fn ended(close: &Option<FacetClose>) -> bool {
        close.as_ref().is_none_or(|close| close.borrow().is_some())
    }

    impl World {
        fn steps(&self) -> Vec<Step> {
            let mut steps = Vec::new();
            let calls = self.calls.iter().filter(|call| call.run == self.current);
            let called = calls.count();
            if called < 2 && self.current + 1 < RUNS || called == 0 {
                steps.push(Step::Call);
            }
            if called > 0 && self.current + 1 < RUNS {
                steps.push(Step::Abort);
            }
            for (index, call) in self.calls.iter().enumerate() {
                if !call.queued && ended(&call.waits) {
                    steps.push(Step::Queue(index));
                } else if !call.queued && !self.calls.iter().any(|call| call.gave_up) {
                    steps.push(Step::GiveUp(index));
                }
            }
            for (index, turns) in self.isolates.iter().enumerate() {
                if !turns.is_empty() {
                    steps.push(Step::Turn(index));
                }
            }
            for (index, close) in self.closes.iter().enumerate() {
                if close.turned && !close.reported && ended(&close.before) {
                    steps.push(Step::Report(index));
                }
            }
            steps
        }

        fn take(&mut self, step: Step) -> Result<(), String> {
            match step {
                Step::Call => {
                    let run = self.current;
                    let id = self.runs.start(facet());
                    let waits = self.runs.closing(&facet());
                    self.calls.push(Call {
                        run,
                        id,
                        waits,
                        gave_up: false,
                        queued: false,
                    });
                }
                Step::Abort => {
                    let run = self.current;
                    let (sender, receiver) = watch::channel(None);
                    let before = self.runs.abort(&facet(), receiver.clone(), "ended");
                    self.isolates[self.homes[run]].push_back(Turn::Close { run });
                    let (turned, reported) = (false, false);
                    self.closes.push(Close {
                        run,
                        sender,
                        receiver,
                        before,
                        turned,
                        reported,
                    });
                    self.current += 1;
                }
                Step::GiveUp(index) => {
                    self.calls[index].gave_up = true;
                    self.take(Step::Queue(index))?;
                }
                Step::Queue(index) => {
                    let Call { run, id, .. } = self.calls[index];
                    self.calls[index].queued = true;
                    self.isolates[self.homes[run]].push_back(Turn::Open { run, call: id });
                }
                Step::Turn(isolate) => match self.isolates[isolate].pop_front().unwrap() {
                    Turn::Open { run, call } => {
                        let may = self.runs.may_open(call).is_ok();
                        self.runs.arrived(call);
                        if may {
                            let mut calls = self.calls.iter();
                            let waited = !calls.any(|one| one.id == call && one.gave_up);
                            if waited && self.open.iter().any(|open| *open != run) {
                                return Err(format!("run {run} joins {:?}", self.open));
                            }
                            if !self.open.contains(&run) {
                                self.open.push(run);
                            }
                            self.answered.push(run);
                        } else if run == self.current {
                            return Err(format!("run {run} is current and may not open"));
                        }
                    }
                    Turn::Close { run } => {
                        self.open.retain(|open| *open != run);
                        let close = self.closes.iter_mut().find(|close| close.run == run);
                        close.unwrap().turned = true;
                    }
                },
                Step::Report(index) => {
                    let close = &mut self.closes[index];
                    close.reported = true;
                    close.sender.send_replace(Some(Ok(())));
                    self.runs.closed(&facet(), &close.receiver);
                }
            }
            Ok(())
        }

        /// Two orders that lead to the same of these go on the same way.
        fn state(&self) -> String {
            let place = |wanted: &FacetClose| {
                let mut closes = self.closes.iter();
                closes.position(|close| close.receiver.same_channel(wanted))
            };
            let calls: Vec<_> = self
                .calls
                .iter()
                .map(|call| {
                    let waits = call.waits.as_ref().map(place);
                    (
                        call.run,
                        waits,
                        call.gave_up,
                        call.queued,
                        self.runs.may_open(call.id).is_ok(),
                    )
                })
                .collect();
            let closes: Vec<_> = self
                .closes
                .iter()
                .map(|close| {
                    (
                        close.before.as_ref().map(place),
                        close.turned,
                        close.reported,
                    )
                })
                .collect();
            format!(
                "{} {calls:?} {closes:?} {:?} {:?} {:?}",
                self.current, self.isolates, self.open, self.answered,
            )
        }

        fn end(&self) -> Result<(), String> {
            let left = self.open.iter().find(|run| **run != self.current);
            if let Some(run) = left {
                return Err(format!("run {run} was aborted and stays open"));
            }
            if !self.answered.contains(&self.current) {
                return Err(format!("no call reached run {}", self.current));
            }
            if !self.runs.starting.is_empty() || !self.runs.closes.is_empty() {
                return Err("something is left behind".to_string());
            }
            Ok(())
        }
    }

    /// Every order in which the calls of three runs, the aborts between
    /// them and the turns of two isolates can take place, also when one call
    /// does not wait for a close any longer.
    #[test]
    fn an_aborted_run_never_opens_in_any_order() {
        fn follow(homes: [usize; RUNS], path: &mut Vec<Step>, seen: &mut HashSet<String>) {
            let mut world = World {
                homes,
                ..World::default()
            };
            for step in path.iter() {
                let taken = world.take(*step);
                taken.unwrap_or_else(|error| panic!("{error}: {homes:?} {path:?}"));
            }
            if !seen.insert(world.state()) {
                return;
            }
            let steps = world.steps();
            if steps.is_empty() {
                let end = world.end();
                end.unwrap_or_else(|error| panic!("{error}: {homes:?} {path:?}"));
            }
            for step in steps {
                path.push(step);
                follow(homes, path, seen);
                path.pop();
            }
        }
        for homes in [[0, 0, 0], [0, 0, 1], [0, 1, 0], [0, 1, 1]] {
            let mut seen = HashSet::new();
            follow(homes, &mut Vec::new(), &mut seen);
            assert!(seen.len() > 1_000, "only {} states", seen.len());
        }
    }

    #[test]
    fn an_abort_ends_the_calls_below_it_and_no_others() {
        let key = |path: &[&str]| -> FacetKey {
            (
                "root".into(),
                path.iter().map(ToString::to_string).collect(),
            )
        };
        let mut runs = FacetRuns::default();
        let below = runs.start(key(&["a", "b"]));
        let beside = runs.start(key(&["ab"]));
        let above = runs.start(key(&[]));
        let elsewhere = runs.start(("other".into(), vec!["a".into()]));
        runs.abort(&key(&["a"]), watch::channel(None).1, "ended");
        assert_eq!(runs.may_open(below), Err("ended".to_string()));
        for call in [beside, above, elsewhere] {
            assert_eq!(runs.may_open(call), Ok(()));
        }
    }
}
