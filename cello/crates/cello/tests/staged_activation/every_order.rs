// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
//! Releases that die anywhere, and a node that starts at any moment.
//!
//! A release uploads a version, and activates it while the fleet still runs
//! what it saw. The real release and the real load of a starting node run
//! against one bucket. A gate holds every write of a release and every read of
//! a pointer or a queue attachment by the node, and the test goes through all
//! orders in which they can happen. A release may die in front of each of its
//! writes, and the next one follows it, or two run at once. A node writes
//! nothing here, so one that starts at every possible moment stands for any
//! number of them. A running node adopts a deployment with the same load.

use super::{version_ref, Fleet};
use cello::bucket::Bucket;
use cello::deploy::Built;
use futures_util::{future::LocalBoxFuture, stream::BoxStream, FutureExt};
use object_store::{
    path::Path, CopyOptions, GetOptions, GetResult, ListResult, MultipartUpload, ObjectMeta,
    ObjectStore, ObjectStoreExt, PutMultipartOptions, PutOptions, PutPayload, PutResult, Result,
};
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex};
use tokio::sync::{Notify, Semaphore};

/// The script that visitors reach. Every release brings a new one along.
const DOOR: &str = "staged-app";
const QUEUE: &str = "staged-work";

#[derive(Debug)]
struct Gate {
    arrived: Notify,
    go: Semaphore,
    saw: Mutex<Saw>,
}

/// All that decides what a side does next: what it read, which of its writes
/// went through, and for each key how often it was written when it last looked.
#[derive(Debug, Default)]
struct Saw {
    answers: DefaultHasher,
    writes: BTreeMap<String, u64>,
}

/// How often each key was written.
type Writes = Arc<Mutex<BTreeMap<String, u64>>>;

#[derive(Clone, Copy, Debug)]
enum Held {
    Reads,
    Writes,
    /// Writes, and reads of what other releases write too.
    Both,
}

/// The same bucket behind a gate.
#[derive(Debug)]
struct Gated {
    inner: Arc<dyn ObjectStore>,
    gate: Arc<Gate>,
    held: Held,
    writes: Writes,
}

impl Gated {
    async fn pass(&self, path: &Path, read: bool) {
        let held = match (path.filename(), self.held) {
            (_, Held::Both) if path.as_ref() == "deploy/current.json" => true,
            (Some("consumer.json"), Held::Both) => true,
            (Some("current.json" | "consumer.json"), Held::Reads) => read,
            (Some("current.json" | "consumer.json"), _) => !read,
            _ => false,
        };
        if held {
            self.gate.arrived.notify_one();
            self.gate.go.acquire().await.expect("open gate").forget();
        }
    }
}

impl Gated {
    fn saw(&self, path: &Path, answer: &impl Hash) {
        let mut saw = self.gate.saw.lock().unwrap();
        (path.as_ref(), answer).hash(&mut saw.answers);
        let writes = self.writes.lock().unwrap().get(path.as_ref()).copied();
        saw.writes.insert(path.to_string(), writes.unwrap_or(0));
    }
}

impl std::fmt::Display for Gated {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "gated {}", self.inner)
    }
}

#[async_trait::async_trait]
impl ObjectStore for Gated {
    async fn put_opts(&self, to: &Path, body: PutPayload, how: PutOptions) -> Result<PutResult> {
        self.pass(to, false).await;
        let result = self.inner.put_opts(to, body, how).await;
        if result.is_ok() {
            *self
                .writes
                .lock()
                .unwrap()
                .entry(to.to_string())
                .or_default() += 1;
        }
        self.saw(to, &result.is_ok());
        result
    }

    async fn put_multipart_opts(
        &self,
        to: &Path,
        how: PutMultipartOptions,
    ) -> Result<Box<dyn MultipartUpload>> {
        self.inner.put_multipart_opts(to, how).await
    }

    async fn get_opts(&self, from: &Path, how: GetOptions) -> Result<GetResult> {
        self.pass(from, true).await;
        let body = match self.inner.get(from).await {
            Ok(there) => Some(there.bytes().await?),
            Err(_) => None,
        };
        self.saw(from, &body);
        self.inner.get_opts(from, how).await
    }

    fn delete_stream(
        &self,
        paths: BoxStream<'static, Result<Path>>,
    ) -> BoxStream<'static, Result<Path>> {
        self.inner.delete_stream(paths)
    }

    fn list(&self, prefix: Option<&Path>) -> BoxStream<'static, Result<ObjectMeta>> {
        self.inner.list(prefix)
    }

    async fn list_with_delimiter(&self, prefix: Option<&Path>) -> Result<ListResult> {
        self.inner.list_with_delimiter(prefix).await
    }

    async fn copy_opts(&self, from: &Path, to: &Path, how: CopyOptions) -> Result<()> {
        self.inner.copy_opts(from, to, how).await
    }
}

/// One side, running until it stands at its gate or is done.
struct Side<'a, T> {
    gate: Arc<Gate>,
    runs: Option<LocalBoxFuture<'a, T>>,
}

impl<'a, T> Side<'a, T> {
    /// `work` gets the bucket behind the gate of this side.
    fn new(
        bucket: &Bucket,
        held: Held,
        writes: &Writes,
        work: impl FnOnce(Bucket) -> LocalBoxFuture<'a, T>,
    ) -> Self {
        let gate = Arc::new(Gate {
            arrived: Notify::new(),
            go: Semaphore::new(0),
            saw: Mutex::default(),
        });
        let gated = |inner: &Arc<dyn ObjectStore>| {
            Arc::new(Gated {
                inner: inner.clone(),
                gate: gate.clone(),
                held,
                writes: writes.clone(),
            })
        };
        let mut bucket = bucket.clone();
        bucket.store = gated(&bucket.store);
        bucket.cas_store = gated(&bucket.cas_store);
        Self {
            gate,
            runs: Some(work(bucket)),
        }
    }

    /// Runs to the next gate. What it returns is its result, if it is done.
    async fn on(&mut self) -> Option<T> {
        let runs = self.runs.as_mut().expect("a side that is not done");
        tokio::select! {
            biased;
            done = runs => {
                self.runs = None;
                Some(done)
            }
            () = self.gate.arrived.notified() => None,
        }
    }

    /// Lets the access it stands at happen.
    async fn step(&mut self) -> Option<T> {
        self.gate.go.add_permits(1);
        self.on().await
    }
}

/// Goes through every sequence of choices, one run after the other. A run ends
/// where it comes to a state that another one went on from.
#[derive(Default)]
struct Orders {
    known: HashSet<u64>,
    taken: Vec<(usize, usize)>,
    at: usize,
}

impl Orders {
    fn pick(&mut self, of: usize, state: Option<u64>) -> Option<usize> {
        if !self.repeats() {
            if state.is_some_and(|state| !self.known.insert(state)) {
                return None;
            }
            self.taken.push((0, of));
        }
        let (choice, options) = self.taken[self.at];
        assert_eq!(options, of, "the same choices lead to the same place");
        self.at += 1;
        Some(choice)
    }

    /// This run still does what the one before it did.
    fn repeats(&self) -> bool {
        self.at < self.taken.len()
    }

    fn next(&mut self) -> bool {
        self.at = 0;
        while let Some((choice, of)) = self.taken.pop() {
            if choice + 1 < of {
                self.taken.push((choice + 1, of));
                return true;
            }
        }
        false
    }
}

/// One generation that the fleet pointer named.
#[derive(Clone, Debug, Hash, PartialEq)]
struct Truth {
    primary: String,
    scripts: BTreeMap<String, String>,
}

/// The versions that one release uploads and activates together. Without any it
/// activates the door that is there: what a server does when it starts.
type Release<'a> = &'a [&'a Built];

struct World<'a> {
    fleet: &'a Fleet,
    /// In memory, because this writes a lot.
    bucket: Bucket,
    /// Every version there is, by its hash.
    built: BTreeMap<&'a str, &'a Built>,
    truth: Truth,
    /// The pointers and the queue attachments that every run begins with.
    begin: Vec<(String, Option<Vec<u8>>)>,
}

impl<'a> World<'a> {
    fn new(fleet: &'a Fleet, start: Release<'a>, later: &[Release<'a>]) -> Self {
        let memory = Arc::new(object_store::memory::InMemory::new());
        let mut bucket = fleet.bucket.clone();
        bucket.store = memory.clone();
        bucket.cas_store = memory;
        let later = later.iter().copied().flatten().copied();
        let mut keys = vec![
            "deploy/current.json".to_string(),
            format!("deploy/queues/{QUEUE}/consumer.json"),
        ];
        for built in later.clone() {
            keys.push(format!("deploy/{}/current.json", built.script_name));
        }
        for built in start {
            keys.push(format!("deploy/{}/current.json", built.script_name));
        }
        fleet.block(release(bucket.clone(), start)).expect("begin");
        keys.sort();
        keys.dedup();
        let begin = keys.into_iter().map(|key| {
            let there = fleet.block(bucket.get(&key)).expect("read");
            (key, there.map(|(body, _)| body.to_vec()))
        });
        Self {
            built: start
                .iter()
                .copied()
                .chain(later)
                .map(|one| (one.version.as_str(), one))
                .collect(),
            truth: fleet.block(committed(&bucket)).expect("begun"),
            begin: begin.collect(),
            bucket,
            fleet,
        }
    }

    fn consumes(&self, script: &str, version: &str) -> bool {
        let built = self.built[version];
        assert_eq!(built.script_name, script);
        let mut queues = built.manifest.queue_consumers.iter();
        queues.any(|consumer| consumer.queue == QUEUE)
    }

    /// The node loaded `graph`, and `while_it_did` counted one after the other.
    /// It is one of them, whole, with whoever reads the queue there.
    fn check(&self, graph: &cello::generation::DeploymentGraph, while_it_did: &[Truth]) {
        let loaded: BTreeMap<_, _> = std::iter::once(&graph.primary)
            .chain(&graph.cohosted)
            .map(|one| (one.script_name.as_str(), one.version.as_str()))
            .collect();
        let is = |truth: &Truth| {
            let mut scripts = truth.scripts.iter();
            truth.primary == graph.primary.script_name
                && loaded.iter().all(|(script, version)| {
                    truth
                        .scripts
                        .get(*script)
                        .is_some_and(|counts| counts == version)
                })
                && scripts.all(|(script, version)| {
                    !self.consumes(script, version) || loaded.contains_key(script.as_str())
                })
        };
        assert!(
            while_it_did.iter().any(is),
            "the node runs {loaded:?}, and what counted is {while_it_did:?}"
        );
    }

    async fn reset(&self) {
        for (key, body) in &self.begin {
            let bucket = &self.bucket;
            match body {
                Some(body) => bucket.put(key, body.clone()).await.expect("begin"),
                None => bucket.delete(key).await.expect("begin"),
            }
        }
    }

    /// Notes what counts now, if that is new.
    async fn note(&self, counted: &mut Vec<Truth>) {
        let truth = committed(&self.bucket).await.expect("a pointer");
        if counted.last() != Some(&truth) {
            counted.push(truth);
        }
    }

    /// A node that starts now, with nobody in between.
    async fn start_now(&self, counted: &[Truth]) {
        match load(self.bucket.clone()).await {
            Ok(graph) => self.check(&graph, &counted[counted.len() - 1..]),
            Err(error) => panic!("no node starts, {counted:?}: {error:#}"),
        }
    }

    /// The bucket, what each side saw of it, and what the test remembers.
    async fn state<T>(
        &self,
        sides: &[Option<Side<'_, T>>],
        writes: &Writes,
        rest: impl Hash,
    ) -> u64 {
        let mut state = DefaultHasher::new();
        rest.hash(&mut state);
        for (key, _) in &self.begin {
            let there = self.bucket.get(key).await.expect("read");
            there.map(|(body, _)| body).hash(&mut state);
        }
        let writes = writes.lock().unwrap();
        for side in sides {
            side.is_some().hash(&mut state);
            let Some(side) = side else { continue };
            let saw = side.gate.saw.lock().unwrap();
            saw.answers.finish().hash(&mut state);
            for (key, then) in &saw.writes {
                (key, *then == writes.get(key).copied().unwrap_or(0)).hash(&mut state);
            }
        }
        state.finish()
    }

    /// Two releases at once, and one of them can die. A node can start after each
    /// of their steps. How often it goes from one to the other is limited, and
    /// with `EVERY_ORDER=1` it is not: two of the tests then run for more than 18
    /// minutes.
    async fn two_at_once(&self, both: [Release<'a>; 2], orders: &mut Orders) {
        self.reset().await;
        let bucket = &self.bucket;
        let writes = Writes::default();
        let mut counted = vec![self.truth.clone()];
        let mut done = [false; 2];
        let mut sides = both.map(|one| {
            Some(Side::new(bucket, Held::Both, &writes, |bucket| {
                release(bucket, one).boxed_local()
            }))
        });
        for side in &mut sides {
            if let Some(result) = side.as_mut().expect("begins").on().await {
                finished(result);
                *side = None;
            }
        }
        let mut dies = true;
        let mut switches = std::env::var("EVERY_ORDER").is_err().then_some(3);
        let mut last: Option<usize> = None;
        while sides.iter().any(Option::is_some) {
            let goes_on = last.filter(|at| sides[*at].is_some());
            let open = (0..2).filter(|at| sides[*at].is_some());
            let open =
                open.filter(|at| switches != Some(0) || goes_on.is_none_or(|last| last == *at));
            let open: Vec<usize> = open.collect();
            let mut state = None;

            if !orders.repeats() {
                self.start_now(&counted).await;
                // Without a limit it makes no difference who went last.
                let limit = switches.map(|switches| (switches, goes_on));
                let rest = (dies, limit, done, counted.last());
                state = Some(self.state(&sides, &writes, rest).await);
            }
            let options = open.len() * (1 + usize::from(dies));
            let Some(choice) = orders.pick(options, state) else {
                return;
            };
            let at = open[choice % open.len()];
            if let (Some(switches), Some(last)) = (&mut switches, goes_on) {
                *switches -= usize::from(last != at);
            }
            last = Some(at);
            if choice >= open.len() {
                dies = false;
                sides[at] = None;
                continue;
            }
            if let Some(result) = sides[at].as_mut().expect("open").step().await {
                done[at] = result.is_ok();
                finished(result);
                sides[at] = None;
            }
            self.note(&mut counted).await;
        }
        self.start_now(&counted).await;
        // Who was told that a release counts finds it there afterwards. Only
        // the door can be a newer one.
        let scripts = &counted.last().expect("begins").scripts;
        let newer_door = both.iter().all(|release| !release.is_empty());
        for (release, _) in both.iter().zip(done).filter(|(_, done)| *done) {
            for built in *release {
                let there = scripts[&built.script_name] == built.version;
                let newer = newer_door && built.script_name == DOOR;
                assert!(
                    there || newer,
                    "{} got lost: {counted:?}",
                    built.script_name
                );
            }
        }
    }

    /// One release after the other, and a node that starts meanwhile.
    async fn run(&self, later: &[Release<'a>], orders: &mut Orders) {
        let bucket = &self.bucket;
        let writes = Writes::default();
        self.reset().await;
        let mut counted = vec![self.truth.clone()];
        let mut later: VecDeque<Release> = later.iter().copied().collect();
        let mut writer: Option<Side<anyhow::Result<()>>> = None;
        let mut node = None;
        let mut began = 0;
        let mut loaded = false;
        loop {
            while writer.is_none() {
                let Some(next) = later.pop_front() else { break };
                let mut side = Side::new(bucket, Held::Writes, &writes, |bucket| {
                    release(bucket, next).boxed_local()
                });
                match side.on().await {
                    None => writer = Some(side),
                    Some(result) => finished(result),
                }
            }
            let writing = writer.is_some();
            if !writing && loaded {
                break;
            }
            let options = usize::from(writing) * 2 + usize::from(!loaded);
            let choice = orders.pick(options, None).expect("no state is known");
            match (writing, choice) {
                // The release makes its next write.
                (true, 0) => {
                    let done = writer.as_mut().expect("writes").step().await;
                    self.note(&mut counted).await;
                    if let Some(done) = done {
                        finished(done);
                        writer = None;
                    }
                }
                // It dies in front of it.
                (true, 1) => writer = None,
                // The node makes its next read, or starts.
                _ => {
                    let done = match &mut node {
                        None => {
                            began = counted.len() - 1;
                            let side = Side::new(bucket, Held::Reads, &writes, |bucket| {
                                load(bucket).boxed_local()
                            });
                            node.insert(side).on().await
                        }
                        Some(node) => node.step().await,
                    };
                    if let Some(graph) = done {
                        let graph = graph.unwrap_or_else(|error| {
                            panic!("a node does not start, {counted:?}: {error:#}")
                        });
                        self.check(&graph, &counted[began..]);
                        loaded = true;
                    }
                }
            }
        }
        self.start_now(&counted).await;
    }

    fn every_order(&self, run: impl AsyncFn(&mut Orders)) {
        let mut orders = Orders::default();
        let mut runs = 0;
        while runs == 0 || orders.next() {
            self.fleet.block(run(&mut orders));
            runs += 1;
        }
        println!("{runs} orders");
    }
}

async fn load(bucket: Bucket) -> anyhow::Result<cello::generation::DeploymentGraph> {
    cello::generation::DeploymentGraph::load(&bucket, "test-node".to_string()).await
}

/// What akua does: upload, look what the fleet runs, and activate while that is
/// still so. Who loses a race looks again.
async fn release(bucket: Bucket, all: Release<'_>) -> anyhow::Result<()> {
    for built in all {
        cello::deploy::write_staged(&bucket, built).await?;
    }
    loop {
        let seen = committed(&bucket).await;
        let named = all
            .iter()
            .map(|one| version_ref(&one.script_name, &one.version));
        let door = seen.iter().filter(|_| all.is_empty());
        let door = door.map(|seen| version_ref(&seen.primary, &seen.scripts[&seen.primary]));
        let pins: Vec<_> = named.chain(door).collect();
        let seen = seen.iter().flat_map(|seen| &seen.scripts);
        let seen: Vec<_> = seen
            .map(|(script, version)| version_ref(script, version))
            .collect();
        match cello::deploy::activate_expecting(&bucket, &pins, Some(DOOR), &seen).await {
            Err(error) if format!("{error:#}").contains("lost a race") => {}
            done => {
                // It was rehearsed with these, and counts with no others.
                let mut counts = done?.components;
                for pin in &pins {
                    counts.remove(&pin.script);
                }
                let counts = counts
                    .iter()
                    .map(|(script, one)| version_ref(script, &one.version));
                let beside = seen
                    .into_iter()
                    .filter(|one| pins.iter().all(|pin| pin.script != one.script));
                assert!(counts.eq(beside), "counts with what it did not see");
                return Ok(());
            }
        }
    }
}

/// A release only fails when a script it does not name still reads the queue.
fn finished(done: anyhow::Result<()>) {
    if let Err(error) = done {
        let error = format!("{error:#}");
        assert!(error.contains("is consumed by serving script"), "{error}");
    }
}

/// What the fleet pointer names.
async fn committed(bucket: &Bucket) -> Option<Truth> {
    let pointer = cello::fleet::read_current_pointer(bucket).await.ok()?;
    let scripts = pointer
        .components
        .expect("an activated generation")
        .into_iter();
    Some(Truth {
        primary: pointer.script_name.expect("a primary script"),
        scripts: scripts.map(|(script, one)| (script, one.version)).collect(),
    })
}

fn another(project: &std::path::Path, marker: &str) -> Built {
    Fleet::bump(project, marker);
    Fleet::build(project)
}

/// The door sends, and only the queue leads to who reads.
struct Apps {
    fleet: Fleet,
    helper: [Built; 2],
    door: [Built; 3],
    consumer: [Built; 3],
    /// The consumer without its queue, and another one that wants it.
    without: Built,
    other: Built,
}

fn apps() -> Apps {
    let fleet = Fleet::new();
    let door = fleet.project("app");
    Fleet::add_queue_producer(&door, "WORK", QUEUE);
    let helper = fleet.project("helper");
    let consumer = fleet.project("consumer");
    let other = Fleet::build(&fleet.project_renamed("other", "consumer", "staged-other"));
    let three = |project: &std::path::Path| {
        [
            Fleet::build(project),
            another(project, "v2"),
            another(project, "v3"),
        ]
    };
    let (door, versions) = (three(&door), three(&consumer));
    Fleet::drop_queues(&consumer);
    Apps {
        without: another(&consumer, "without"),
        consumer: versions,
        helper: [Fleet::build(&helper), another(&helper, "v2")],
        other,
        door,
        fleet,
    }
}

impl Apps {
    fn start(&self) -> [&Built; 3] {
        [&self.door[0], &self.helper[0], &self.consumer[0]]
    }

    fn one_after_the_other(&self, later: &[Release]) {
        let start = self.start();
        let world = World::new(&self.fleet, &start, later);
        world.every_order(async |orders| world.run(later, orders).await);
    }

    fn both_at_once(&self, both: [Release; 2]) {
        let start = self.start();
        let world = World::new(&self.fleet, &start, &both);
        world.every_order(async |orders| world.two_at_once(both, orders).await);
    }
}

#[test]
fn two_versions_of_the_reader() {
    let apps = apps();
    let [_, door, next] = &apps.door;
    apps.one_after_the_other(&[&[&apps.consumer[1], door], &[&apps.consumer[2], next]]);
}

#[test]
fn a_reader_lets_go_and_another_one_takes_over() {
    let apps = apps();
    let [_, door, next] = &apps.door;
    apps.one_after_the_other(&[&[&apps.without, door], &[&apps.other, next]]);
}

#[test]
fn a_reader_lets_go_and_then_a_server_starts() {
    let apps = apps();
    apps.one_after_the_other(&[&[&apps.without, &apps.door[1]], &[]]);
}

#[test]
fn a_new_reader_while_a_server_starts() {
    let apps = apps();
    apps.both_at_once([&[&apps.consumer[1], &apps.door[1]], &[]]);
}

#[test]
fn a_reader_lets_go_while_another_one_takes_over() {
    let apps = apps();
    let [_, door, next] = &apps.door;
    apps.both_at_once([&[&apps.without, door], &[&apps.other, next]]);
}

#[test]
fn two_apps_at_once() {
    let apps = apps();
    let [_, door, next] = &apps.door;
    apps.both_at_once([&[&apps.consumer[1], door], &[&apps.helper[1], next]]);
}
