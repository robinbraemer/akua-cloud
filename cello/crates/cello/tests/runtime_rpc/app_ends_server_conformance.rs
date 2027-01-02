// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
// A black-box runner, not node code: it boots the real `cello dev` binary.
#![allow(clippy::disallowed_methods)]

//! No app ends the server. Each of these did: the process aborts on a panic
//! and on a full native stack, and every other app on the node went with it.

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
    let too_deep = "Error: Parser error: The selector is nested too deeply.";
    for line in [
        "first use on a full stack: function,function,function,function,function",
        &format!("deep selector: {too_deep}"),
        &format!("deep selector behind a quote: {too_deep}"),
        "deep selector on a full stack: rewrote",
        "close to the limit: <b seen=\"1\">x</b>",
        "many side by side: <b seen=\"1\">x</b>",
        "toJSON on every object: x",
    ] {
        assert!(
            answer.lines().any(|found| found == line),
            "{line}\n{answer}"
        );
    }
}
