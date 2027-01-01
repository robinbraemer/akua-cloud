// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
// A black-box runner, not node code: it boots the real `cello dev` binary.
#![allow(clippy::disallowed_methods)]

//! The host stops an event inside a storage transaction: the object aborts, its
//! CPU limit runs out, or its isolate is full. None of the transaction may
//! stay, and the next event must find an object that works. Left open, the
//! transaction took in every later write, acknowledged it, and lost it at the
//! next restart.

use super::common::DevServer;
use std::path::PathBuf;

fn start() -> (DevServer, tempfile::TempDir) {
    let project = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/stopped-event");
    let copy = tempfile::tempdir().expect("fixture tempdir");
    for file in ["wrangler.json", "worker.js"] {
        std::fs::copy(project.join(file), copy.path().join(file)).expect("copy fixture");
    }
    (DevServer::start(copy.path(), 256), copy)
}

fn request(server: &DevServer, path: &str) -> String {
    server.request(path, b"Connection: close\r\n").unwrap()
}

fn stopped_event(how: &str, error: &str) {
    let (server, _copy) = start();
    let neighbor = how == "memory";
    for (place, kept) in [
        ("sync", "before,after"),
        ("async", "before,after"),
        ("nested", "before,after"),
        ("facet", "before,after,before"),
        // What another request of the object hears.
        ("beside", "before"),
        // In what the event left to `waitUntil`.
        ("later", "before"),
    ]
    .into_iter()
    .chain(neighbor.then_some(("neighbor", "before")))
    {
        let answer = request(&server, &format!("/{how}/{place}"));
        let body = answer.split("\r\n\r\n").nth(1).unwrap_or_default();
        let (stopped, entries) = body.split_once(" | ").unwrap_or((body, ""));
        assert!(
            stopped.contains(error) && entries == kept,
            "{how} {place}: {answer}"
        );
    }
}

#[test]
fn an_abort_leaves_no_open_transaction() {
    stopped_event("abort", "the application aborted");
}

#[test]
fn an_exit_leaves_no_open_transaction() {
    stopped_event(
        "exit",
        "The Node.js process.exit(1) API was called. Canceling the request.",
    );
}

/// The Worker has answered, and its event still runs. An exit ends all of it.
#[test]
fn an_exit_ends_what_a_worker_left_to_wait_until() {
    let (server, _copy) = start();
    let answer = request(&server, "/exit/worker");
    assert!(answer.contains("answered"), "{answer}");
    std::thread::sleep(std::time::Duration::from_millis(800));
    let entries = request(&server, "/exit/entries");
    assert!(entries.ends_with("\r\n\r\nbefore,kept"), "{entries}");
}

#[test]
fn the_cpu_limit_leaves_no_open_transaction() {
    stopped_event("cpu", "CPU");
}

#[test]
fn a_full_heap_leaves_no_open_transaction_and_a_running_server() {
    stopped_event("memory", "memory limit");
}

#[test]
fn a_heap_filled_by_one_call_leaves_a_running_server() {
    // The one call can use up the CPU limit as well.
    stopped_event("json", "exceeded");
}
