// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
// A black-box runner, not node code: it boots the real `cello dev` binary.
#![allow(clippy::disallowed_methods)]

//! Two requests of one object overlap, and one of them is in a critical
//! section. What one request got acknowledged must not vanish with the
//! transaction of the other, and an abort must leave an object that answers.

use super::common::DevServer;
use std::path::PathBuf;

fn cases(cases: &[(&str, &str)]) {
    let project = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/critical-section");
    let copy = tempfile::tempdir().expect("fixture tempdir");
    for file in ["wrangler.json", "worker.js"] {
        std::fs::copy(project.join(file), copy.path().join(file)).expect("copy fixture");
    }
    let server = DevServer::start(copy.path(), 256);
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|(path, expected)| {
            let answer = server
                .request(path, b"Connection: close\r\n")
                .expect("an answer");
            let body = answer.split("\r\n\r\n").nth(1).unwrap_or_default();
            (body != *expected).then(|| format!("{path}: {body:?}, not {expected:?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn what_arrives_during_a_foreign_transaction_waits_for_its_end() {
    cases(&[
        ("/overlap/timer", "acknowledged"),
        ("/overlap/r2", "acknowledged"),
        ("/overlap/kv", "acknowledged"),
        ("/overlap/d1", "acknowledged"),
        ("/overlap/fetch", "acknowledged"),
        ("/overlap/object", "acknowledged"),
    ]);
}

/// workerd answers the same.
#[test]
fn storage_calls_that_nobody_awaits_take_effect_in_their_order() {
    cases(&[("/unawaited", "[a] [b,c] [d] [before,d] [before,d] null")]);
}

/// The gate stayed shut: its holder was gone, and the next request waited for
/// it forever.
#[test]
fn an_object_answers_after_an_abort_next_to_a_transaction() {
    cases(&[("/abort", "0 of 120 hang")]);
}

/// Cloudflare promises the order of the calls on one stub.
#[test]
fn calls_on_one_stub_arrive_in_their_order() {
    cases(&[
        ("/order/object", "20 of 20 in order"),
        ("/order/facet", "20 of 20 in order"),
        ("/order/target", "20 of 20 in order"),
    ]);
}

#[test]
fn only_nested_calls_to_the_own_service_count_as_recursion() {
    cases(&[
        ("/beside", "30"),
        ("/nested", "32"),
        ("/through/rpc/40", "32"),
        ("/through/fetch/40", "32"),
    ]);
}

/// Code of an aborted object can still run, in the call of another one. Storage
/// that keeps nothing any more must not say that it did.
#[test]
fn the_storage_of_an_aborted_object_refuses() {
    cases(&[("/said/", "no,no,no,no,no,no,no,no,no: early")]);
}

/// A request can wake in the turn that ends its object or in a later one, when
/// the next object already runs. Either way nobody hears of it any more.
#[test]
fn a_request_of_an_ended_object_leaves_no_trace() {
    cases(&[
        ("/ended/object", "aborted: early, outside: []"),
        ("/ended/abort", "ended: early, outside: []"),
        ("/ended/abort-later", "ended: early, outside: []"),
        ("/ended/delete", "Facet was deleted.: , outside: []"),
        (
            "/ended/delete-later",
            "Facet was deleted.: early, outside: []",
        ),
    ]);
}
