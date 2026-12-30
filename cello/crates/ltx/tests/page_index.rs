// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
//! The page index of an object that is shorter than its listing said.

// Test files live outside the injected node filesystem the lint guards.
#![allow(clippy::disallowed_methods)]

use cello_ltx::paged::fetch_page_index;
use cello_ltx::{Db, FileReplicaClient, ReplicaClient, TXID};
use rusqlite::Connection;

/// Ports `TestFetchPageIndex` for a truncated file (litestream #1431): the
/// store returns fewer bytes than the listed size. cello ships with
/// `panic = "abort"`, so a slice past the end here would end the whole node,
/// not one activation.
#[tokio::test]
async fn an_object_shorter_than_listed_is_an_error_not_a_panic() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("db.sqlite");
    let mut db = Db::open(&path).unwrap();
    Connection::open(&path)
        .unwrap()
        .execute_batch("CREATE TABLE t(v); INSERT INTO t VALUES (1);")
        .unwrap();
    db.sync().unwrap();
    let bytes = db.read_ltx_file(0, TXID(1), TXID(1)).unwrap();
    let client = FileReplicaClient::new(dir.path().join("replica").to_str().unwrap());
    client
        .write_ltx_file(0, TXID(1), TXID(1), &bytes)
        .await
        .unwrap();

    let mut info = client.ltx_files(0, TXID(1)).await.unwrap().remove(0);
    assert!(!fetch_page_index(&client, &info).await.unwrap().is_empty());
    info.size += 100;
    assert!(fetch_page_index(&client, &info).await.is_err());
}
