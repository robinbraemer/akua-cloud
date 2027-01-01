// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
// A black-box runner, not node code: it boots the real `cello dev` binary.
#![allow(clippy::disallowed_methods)]

//! A transaction that fails leaves the storage as it was. `delete()`,
//! `deleteAll()`, `setAlarm()` and `deleteAlarm()` once waited a step before they
//! wrote. `transactionSync` had rolled back by then, so what they did stayed.

use super::common::DevServer;
use std::path::PathBuf;

/// The fixture takes the methods from the storage itself, tries each of them in
/// every kind of transaction, and names what is wrong.
#[test]
fn a_failed_transaction_leaves_the_storage_as_it_was() {
    let project = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/rollback");
    let copy = tempfile::tempdir().expect("fixture tempdir");
    for file in ["wrangler.json", "worker.js"] {
        std::fs::copy(project.join(file), copy.path().join(file)).expect("copy fixture");
    }
    let server = DevServer::start(copy.path(), 256);
    let answer = server
        .request("/", b"Connection: close\r\n")
        .expect("an answer");
    assert!(answer.ends_with("\r\n\r\n106 cases, 0 wrong"), "{answer}");
}
