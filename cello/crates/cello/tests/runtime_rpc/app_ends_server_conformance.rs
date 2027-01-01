// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
// A black-box runner, not node code: it boots the real `cello dev` binary.
#![allow(clippy::disallowed_methods)]

//! No app ends the server. This one did: the process aborts on a panic, and
//! every other app on the node went with it.

use super::common::DevServer;
use std::path::PathBuf;

#[test]
fn an_app_that_fails_in_a_strange_place_gets_an_error() {
    let project = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/app-ends-server");
    let copy = tempfile::tempdir().expect("fixture tempdir");
    for file in ["wrangler.json", "worker.js"] {
        std::fs::copy(project.join(file), copy.path().join(file)).expect("copy fixture");
    }
    let server = DevServer::start(copy.path(), 256);
    let answer = server
        .request("/", b"Connection: close\r\n")
        .expect("the server lives");
    let line = "first use on a full stack: function,function,function,function,function";
    assert!(answer.ends_with(line), "{answer}");
}
