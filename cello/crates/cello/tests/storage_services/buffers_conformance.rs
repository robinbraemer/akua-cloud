// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
// A black-box runner, not node code: it boots the real `cello dev` binary.
#![allow(clippy::disallowed_methods)]

//! The V8 binding shows no bytes of a buffer that JavaScript can resize. Random
//! bytes for one took the whole server down, and a SQL bind stored an empty blob.

use super::common::DevServer;
use std::path::PathBuf;

/// The fixture hands every kind of buffer to every way that takes bytes, and
/// names where something else arrived.
#[test]
fn bytes_arrive_from_every_kind_of_buffer() {
    let project = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/buffers");
    let copy = tempfile::tempdir().expect("fixture tempdir");
    for file in ["wrangler.json", "worker.js"] {
        std::fs::copy(project.join(file), copy.path().join(file)).expect("copy fixture");
    }
    let server = DevServer::start(copy.path(), 256);
    let answer = server
        .request("/", b"Connection: close\r\n")
        .expect("an answer");
    assert!(answer.ends_with("cases, 0 wrong"), "{answer}");
}
