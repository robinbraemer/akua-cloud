// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
// A black-box runner, not node code: it boots the real `cello dev` binary.
#![allow(clippy::disallowed_methods)]

//! Opening a facet takes a turn in the isolate that the event which opens it
//! also takes turns in. The place in that queue used to belong to the event's
//! own driver: once one of its timers fired first, the driver queued behind a
//! place that only it could move, and no event in the isolate ran again. The
//! request then never answers, and no later request does.

use super::common::DevServer;
use std::path::PathBuf;

#[test]
fn opening_a_facet_does_not_stop_the_isolate() {
    let project = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/facet-turns");
    let copy = tempfile::tempdir().expect("fixture tempdir");
    for file in ["wrangler.json", "worker.js"] {
        std::fs::copy(project.join(file), copy.path().join(file)).expect("copy fixture");
    }
    let server = DevServer::start(copy.path(), 256);
    for round in 0..8 {
        let answer = server
            .request(&format!("/{round}"), b"Connection: close\r\n")
            .unwrap();
        assert!(answer.ends_with("facets answered 100"), "{answer}");
    }
}
