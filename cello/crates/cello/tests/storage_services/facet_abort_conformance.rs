// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
// A black-box runner, not node code: it boots the real `cello dev` binary.
#![allow(clippy::disallowed_methods)]

//! A facet call that `ctx.facets.abort()` overtakes on its way to the facet must
//! not open it any more. It once did, beside the run that had taken its place:
//! it took the database over, so the new run lost sight of its own rows, and
//! after a write of both the facet never opened again.

use super::common::DevServer;
use std::path::PathBuf;

fn answer(path: &str) -> String {
    let project = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/facet-abort");
    let copy = tempfile::tempdir().expect("fixture tempdir");
    for file in ["wrangler.json", "worker.js"] {
        std::fs::copy(project.join(file), copy.path().join(file)).expect("copy fixture");
    }
    let server = DevServer::start(copy.path(), 256);
    server
        .request(path, b"Connection: close\r\n")
        .expect("an answer")
}

#[test]
fn an_abort_ends_a_call_that_is_still_opening_the_facet() {
    let answer = answer("/");
    assert!(answer.ends_with("\r\n\r\n0 of 48 wrong"), "{answer}");
}

/// A facet of a loaded Worker runs in another isolate. An abort inside its
/// transaction once left that open, and its end reset the whole object.
#[test]
fn an_abort_inside_a_loaded_facets_transaction_leaves_the_object_alone() {
    let answer = answer("/loaded");
    assert!(answer.ends_with("\r\n\r\n0 of 48 wrong "), "{answer}");
}
