// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.

// A black-box runner against the real binary, so it may read the clock.
#![allow(clippy::disallowed_methods)]

//! An object that still works on something does not leave memory, although no
//! request is open. Cloudflare: each operation "prevents eviction until it
//! completes or for up to 15 minutes from when it starts", timers, `fetch`,
//! TCP, RPC and `waitUntil` alike.
//! <https://developers.cloudflare.com/durable-objects/concepts/durable-object-lifecycle/>
//!
//! Every node here drops an object after two idle seconds, and the work takes
//! five. The constructor writes a line, so a second one means that the object
//! had left memory.

use super::common::DevServer;
use std::io::{Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::time::Duration;

const WORK: Duration = Duration::from_secs(5);

struct Node {
    server: DevServer,
    _project: tempfile::TempDir,
}

impl Node {
    fn start(settings: &[(&str, &str)]) -> Self {
        let project = tempfile::Builder::new()
            .prefix("cello-open-work-")
            .tempdir()
            .expect("a project folder");
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/open-work");
        for file in ["wrangler.json", "index.js"] {
            std::fs::copy(fixture.join(file), project.path().join(file)).expect("the fixture");
        }
        let server = DevServer::start_with_env(project.path(), 128, settings.iter().copied());
        Self {
            server,
            _project: project,
        }
    }

    fn ask(&self, path: &str) -> String {
        self.server
            .request(path, b"Connection: close\r\n")
            .expect("the node listens")
    }

    fn get(&self, path: &str) -> String {
        let response = self.ask(path);
        assert!(response.starts_with("HTTP/1.1 200"), "{path}: {response}");
        let (_, body) = response.split_once("\r\n\r\n").expect("a body");
        body.to_string()
    }

    /// What the object did, and how often it came into memory. Asking wakes it.
    fn read(&self, name: &str) -> (usize, Vec<String>) {
        let mut lines: Vec<String> =
            serde_json::from_str(&self.get(&format!("/read/{name}"))).expect("a list");
        let before = lines.len();
        lines.retain(|line| line != "constructor");
        (before - lines.len(), lines)
    }
}

const SLEEPS: (&str, &str) = ("CELLO_IDLE_ISOLATE_S", "2");

/// Start `kind`, wait until it is through, and expect the same object still.
#[track_caller]
fn finishes(kind: &str, port: u16) {
    let node = Node::start(&[SLEEPS]);
    node.get(&format!(
        "/start/{kind}?ms={}&port={port}",
        WORK.as_millis()
    ));
    std::thread::sleep(WORK + Duration::from_millis(500));
    assert_eq!(node.read(kind), (1, vec!["done".to_string()]), "{kind}");
}

/// Answers each connection after `WORK`.
fn slow_server() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let port = listener.local_addr().expect("bound").port();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.expect("a connection");
            std::thread::spawn(move || {
                std::thread::sleep(WORK);
                let _ = stream.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok",
                );
                let _ = stream.read(&mut [0; 1024]);
            });
        }
    });
    port
}

#[test]
fn an_object_without_work_leaves_memory() {
    let node = Node::start(&[SLEEPS]);
    node.get("/start/nothing");
    std::thread::sleep(WORK);
    assert_eq!(node.read("nothing").0, 2);
    assert!(!node.server.logs().contains("unfinished work"));
}

#[test]
fn a_wait_until_promise_keeps_its_object() {
    let node = Node::start(&[SLEEPS]);
    node.get("/start/waitUntil");
    std::thread::sleep(WORK);
    assert_eq!(node.read("waitUntil").0, 1);
}

#[test]
fn a_timeout_keeps_its_object() {
    finishes("setTimeout", 0);
}

#[test]
fn an_interval_keeps_its_object() {
    let node = Node::start(&[SLEEPS]);
    node.get("/start/setInterval?ms=500");
    std::thread::sleep(WORK);
    let (starts, ticks) = node.read("setInterval");
    assert!(starts == 1 && ticks.len() >= 7, "{starts} {ticks:?}");
}

#[test]
fn a_running_fetch_keeps_its_object() {
    finishes("fetch", slow_server());
}

#[test]
fn a_tcp_connection_keeps_its_object() {
    finishes("tcp", slow_server());
}

#[test]
fn a_call_to_another_object_keeps_its_object() {
    finishes("rpc", 0);
}

#[test]
fn a_block_keeps_its_object() {
    finishes("block", 0);
}

#[test]
fn the_work_of_a_facet_keeps_its_root() {
    let node = Node::start(&[SLEEPS]);
    node.get(&format!("/start/part?ms={}", WORK.as_millis()));
    std::thread::sleep(WORK + Duration::from_millis(500));
    assert_eq!(node.get("/part/part"), "true");
    assert_eq!(node.read("part").0, 1);
}

#[test]
fn an_rpc_target_a_worker_holds_keeps_its_object() {
    let node = Node::start(&[SLEEPS]);
    let path = format!("/worker-holds/held?ms={}", WORK.as_millis());
    assert_eq!(node.get(&path), "touched");
    assert_eq!(node.read("held").0, 1);
    // Given back, it keeps nothing.
    std::thread::sleep(WORK);
    assert_eq!(node.read("held").0, 2);
}

#[test]
fn an_rpc_target_another_object_holds_keeps_its_object() {
    let node = Node::start(&[SLEEPS]);
    let path = format!("/object-holds/held?ms={}", WORK.as_millis());
    assert_eq!(node.get(&path), "touched");
    assert_eq!(node.read("held").0, 1);
}

/// `CELLO_BACKGROUND_BUDGET_S` is Cloudflare's limit for a Worker. It ended
/// the work of an object too, whether objects fall asleep or not.
#[test]
fn the_time_limit_of_a_worker_is_none_for_an_object() {
    let node = Node::start(&[("CELLO_BACKGROUND_BUDGET_S", "1")]);
    node.get("/start/steps?ms=500");
    node.get("/start/setInterval?ms=500");
    std::thread::sleep(WORK);
    assert_eq!(node.read("steps"), (1, vec!["step".to_string(); 6]));
    let (_, ticks) = node.read("setInterval");
    assert!(ticks.len() >= 7, "{ticks:?}");
}

/// Past the limit an object is evictable again, and the app reads why its work
/// ended. An interval is one operation. New operations extend the time.
#[test]
fn old_work_no_longer_keeps_an_object_and_the_app_hears_of_its_end() {
    let node = Node::start(&[SLEEPS, ("CELLO_OBJECT_WORK_LIMIT_S", "2")]);
    node.get("/start/waitUntil");
    node.get("/start/setInterval?ms=500");
    node.get("/start/steps?ms=1000");
    std::thread::sleep(Duration::from_millis(6_500));
    let logs = node.server.logs();
    let (starts, ticks) = node.read("setInterval");
    assert!(starts == 2 && ticks.len() < 10, "{starts} {ticks:?}");
    assert_eq!(node.read("waitUntil").0, 2);
    assert_eq!(node.read("steps"), (1, vec!["step".to_string(); 6]));
    let line = "WARN Durable Object Works \"setInterval\" left memory with unfinished work";
    assert_eq!(logs.matches(line).count(), 1, "{logs}");
    let line = "WARN Durable Object Works \"waitUntil\" no longer follows a waitUntil() promise";
    assert_eq!(logs.matches(line).count(), 1, "{logs}");
    assert_eq!(logs.matches("WARN Durable Object").count(), 2, "{logs}");
}

/// The limit is for requests that wait for an answer. An object that leaves
/// something open with every request must not refuse the later ones.
#[test]
fn work_left_behind_does_not_use_up_the_request_limit() {
    let node = Node::start(&[("CELLO_MAX_CELL_REQUESTS", "2")]);
    for _ in 0..5 {
        assert_eq!(node.get("/fetch/many"), "answered");
    }
}

/// Work counts until it ends, not for as long as the limit allows.
#[test]
fn finished_work_no_longer_keeps_its_object() {
    let node = Node::start(&[SLEEPS]);
    node.get("/start/setTimeout?ms=1000");
    std::thread::sleep(Duration::from_secs(6));
    assert_eq!(node.read("setTimeout"), (2, vec!["done".to_string()]));
}

/// A caller that gave up never gives the target back. It counts for as long as
/// an operation then, from its last use.
#[test]
fn a_forgotten_rpc_target_does_not_keep_its_object_for_ever() {
    let node = Node::start(&[SLEEPS, ("CELLO_OBJECT_WORK_LIMIT_S", "2")]);
    node.get("/worker-gives-up/late");
    node.get("/worker-reads-once/stream");
    std::thread::sleep(Duration::from_millis(7_500));
    assert_eq!(node.read("late").0, 2);
    assert_eq!(node.read("stream").0, 2);
}

#[test]
fn a_used_rpc_target_keeps_its_object_past_the_limit() {
    let node = Node::start(&[SLEEPS, ("CELLO_OBJECT_WORK_LIMIT_S", "4")]);
    node.get("/worker-touches/used?ms=3500");
    let touched = vec!["touched".to_string(); 3];
    assert_eq!(node.read("used"), (1, touched));
}

/// Cloudflare: "Calling `abort` immediately resets a Durable Object". A timer
/// that does it belongs to no request, and the interval would keep the broken
/// object in memory.
#[test]
fn a_late_abort_resets_the_object_at_once() {
    let node = Node::start(&[]);
    node.get("/start/abort?ms=1000");
    let running = std::thread::scope(|threads| {
        let running = threads.spawn(|| node.ask("/slow/abort?ms=20000"));
        // Requests that keep coming must not keep it broken either.
        for _ in 0..30 {
            std::thread::sleep(Duration::from_millis(50));
            node.ask("/read/abort");
        }
        running.join().expect("the running request")
    });
    assert!(
        running.starts_with("HTTP/1.1 500") && running.contains("reset by the app"),
        "{running}"
    );
    assert_eq!(node.read("abort"), (2, vec!["kept".to_string()]));
}

/// Nothing can settle such a promise any more, so past the limit it is not
/// followed. Until then the object, and no other, refuses more of them.
#[test]
fn promises_that_never_settle_do_not_pile_up() {
    let node = Node::start(&[
        ("CELLO_MAX_UNFINISHED_REQUESTS", "3"),
        ("CELLO_OBJECT_WORK_LIMIT_S", "3"),
    ]);
    for _ in 0..3 {
        assert_eq!(node.get("/fetch/many"), "answered");
    }
    std::thread::sleep(Duration::from_millis(200));
    for path in ["/fetch/many", "/read/many"] {
        let refused = node.ask(path);
        assert!(refused.starts_with("HTTP/1.1 503"), "{refused}");
    }
    assert_eq!(node.get("/fetch/other"), "answered");
    let logs = node.server.logs();
    let line = "ERROR Durable Object Works \"many\" answers 503: 3 earlier requests";
    assert_eq!(logs.matches(line).count(), 1, "{logs}");
    std::thread::sleep(Duration::from_secs(4));
    assert_eq!(node.read("many").0, 1);
    let logs = node.server.logs();
    let line = "WARN Durable Object Works \"many\" no longer follows a waitUntil() promise";
    assert_eq!(logs.matches(line).count(), 1, "once a minute: {logs}");
}

/// Not followed is not cancelled: another request may still settle it.
#[test]
fn a_promise_settled_past_the_limit_still_goes_on() {
    let node = Node::start(&[("CELLO_OBJECT_WORK_LIMIT_S", "1")]);
    node.get("/start/settledLater");
    std::thread::sleep(Duration::from_secs(3));
    node.get("/settle/settledLater");
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(node.read("settledLater"), (1, vec!["done".to_string()]));
}

/// A server that keeps every connection open until the client closes it.
fn silent_server() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let port = listener.local_addr().expect("bound").port();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.expect("a connection");
            std::thread::spawn(
                move || while stream.read(&mut [0; 64]).is_ok_and(|read| read > 0) {},
            );
        }
    });
    port
}

/// A timeout signal alone keeps nothing in memory. While other requests do,
/// it still fires, however long the work already runs.
#[test]
fn a_signal_past_the_limit_still_fires() {
    let node = Node::start(&[("CELLO_OBJECT_WORK_LIMIT_S", "1")]);
    node.get("/start/signal?ms=3500");
    for _ in 0..20 {
        std::thread::sleep(Duration::from_millis(200));
        node.read("signal");
    }
    assert_eq!(node.read("signal"), (1, vec!["done".to_string()]));
}

/// An agent holds its connection while it waits for a person to approve. The
/// connection belongs to the event, so forgetting the event would close it.
#[test]
fn a_connection_outlasts_the_limit_while_its_work_waits() {
    let node = Node::start(&[("CELLO_OBJECT_WORK_LIMIT_S", "1")]);
    node.get(&format!("/start/tcpWaits?port={}", silent_server()));
    std::thread::sleep(Duration::from_secs(3));
    node.get("/settle/tcpWaits");
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(node.read("tcpWaits"), (1, vec!["done".to_string()]));
}

/// One it closed itself is no reason to follow the promise.
#[test]
fn a_closed_connection_does_not_count() {
    let node = Node::start(&[("CELLO_OBJECT_WORK_LIMIT_S", "1")]);
    node.get(&format!("/start/tcpClosed?port={}", silent_server()));
    std::thread::sleep(Duration::from_secs(3));
    let logs = node.server.logs();
    assert!(logs.contains("no longer follows"), "{logs}");
}

const TOKEN: (&str, &str) = ("CELLO_OPERATOR_TOKEN", "open-work");

/// Deploy the app once more, with new code, and have the node take it.
fn redeploy(node: &Node) {
    let project = node._project.path();
    let index = project.join("index.js");
    let code = std::fs::read_to_string(&index).expect("the worker");
    std::fs::write(&index, code + "\n// Second version.\n").expect("the second version");
    let built = cello::deploy::build(&cello::deploy::Options {
        config: Some(project.to_path_buf()),
        bucket: None,
        endpoint: None,
        region: None,
        dry_run: false,
        json: false,
        vars: cello::deploy::VarOverrides::None,
        local_images: false,
        sourcemap: None,
        no_activate: false,
        read_roots: Vec::new(),
    })
    .expect("a build");
    super::common::shared_runtime().block_on(async {
        let database = project.join(".cello/dev/objects.sqlite3");
        let bucket = cello::dev::open_local_bucket(&database).expect("the bucket");
        cello::fleet::validate_bucket(&bucket)
            .await
            .expect("a bucket");
        bucket.probe_cas().await.expect("a working bucket");
        cello::deploy::write(&bucket, &built)
            .await
            .expect("a deploy");
    });
    let mut stream = TcpStream::connect(("127.0.0.1", node.server.internal_port()))
        .expect("the internal listener");
    write!(
        stream,
        "POST /reload HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {}\r\n\
         Content-Length: 0\r\nConnection: close\r\n\r\n",
        TOKEN.1
    )
    .expect("the request is written");
    let mut answer = String::new();
    stream.read_to_string(&mut answer).expect("an answer");
    assert!(answer.contains("\"adopted\""), "{answer}");
}

/// A socket of the object `name`, which accepts it with `accept()`.
fn connect(node: &Node, name: &str) -> TcpStream {
    let mut socket =
        TcpStream::connect(("127.0.0.1", node.server.port())).expect("the node listens");
    socket
        .write_all(
            format!(
                "GET /fetch/{name} HTTP/1.1\r\nHost: localhost\r\nUpgrade: websocket\r\n\
                 Connection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\
                 Sec-WebSocket-Version: 13\r\n\r\n"
            )
            .as_bytes(),
        )
        .expect("the handshake is written");
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let mut byte = [0];
        socket.read_exact(&mut byte).expect("an answer");
        head.extend(byte);
    }
    assert!(head.starts_with(b"HTTP/1.1 101"), "{head:?}");
    socket
}

/// A deploy disconnects such a socket. What its client still says until it
/// hears of that is not for the new object, which never accepted it.
#[test]
fn a_deploy_leaves_the_new_object_no_stranger() {
    let node = Node::start(&[TOKEN]);
    let (before, _) = node.read("talks");
    let mut socket = connect(&node, "talks");
    let mut says = socket.try_clone().expect("a second handle");
    let talks = std::thread::spawn(move || {
        // A masked text frame of one letter, until nobody listens any more.
        while says.write_all(&[0x81, 0x81, 0, 0, 0, 0, b'x']).is_ok() {
            std::thread::sleep(Duration::from_millis(2));
        }
    });
    redeploy(&node);
    for _ in 0..10 {
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(node.read("talks"), (before + 1, Vec::new()));
    }
    let mut heard = Vec::new();
    socket
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("a timeout");
    let _ = socket.read_to_end(&mut heard);
    // A close frame begins with its length and the code.
    let code = heard.get(2..4).map(|code| [code[0], code[1]]);
    assert_eq!(code.map(u16::from_be_bytes), Some(1012), "{heard:?}");
    let _ = socket.shutdown(std::net::Shutdown::Both);
    talks.join().expect("the client ends");
}

/// Soon after a deploy the host is patient with an object it wants to restart:
/// an open WebSocket may hold it back for a minute. A reset must not wait.
#[test]
fn a_late_abort_does_not_wait_for_a_websocket_after_a_deploy() {
    let node = Node::start(&[TOKEN]);
    node.read("abort");
    redeploy(&node);
    node.read("abort");
    let _socket = connect(&node, "abort");
    let before = node.read("abort").0;
    node.get("/start/abort?ms=300");
    std::thread::sleep(Duration::from_millis(600));
    let asked = std::time::Instant::now();
    assert_eq!(node.read("abort"), (before + 1, vec!["kept".to_string()]));
    assert!(asked.elapsed() < WORK, "{:?}", asked.elapsed());
}
