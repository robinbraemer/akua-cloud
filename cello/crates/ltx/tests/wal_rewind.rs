// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
//! A power loss can rewind the WAL: the capture has shipped frames that never
//! reached the disk, SQLite recovers the shorter WAL and appends new commits
//! over the lost frames under the same salts. Ported from
//! `TestDB_SnapshotAfterWALRewind` (litestream #1547, db_wal_rewind_test.go).

// Test files live outside the injected node filesystem the lint guards.
#![allow(clippy::disallowed_methods)]

use cello_ltx::{restore, CheckpointMode, Db, FileReplicaClient, Replica, TXID};
use rusqlite::{params, Connection};
use std::path::{Path, PathBuf};

fn wal_path(db: &Path) -> PathBuf {
    let mut path = db.as_os_str().to_os_string();
    path.push("-wal");
    PathBuf::from(path)
}

fn wal_len(db: &Path) -> u64 {
    std::fs::metadata(wal_path(db)).unwrap().len()
}

fn wal_salts(db: &Path) -> Vec<u8> {
    std::fs::read(wal_path(db)).unwrap()[16..24].to_vec()
}

fn value(version: &str, id: i64) -> String {
    format!("{version}-{id}-{}", "x".repeat(1200))
}

fn update(app: &Connection, version: &str, id: i64) {
    app.execute(
        "UPDATE t SET v = ?1 WHERE id = ?2",
        params![value(version, id), id],
    )
    .unwrap();
}

fn rows(db: &Path) -> Vec<(i64, String)> {
    let conn = Connection::open(db).unwrap();
    let check: String = conn
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .unwrap();
    assert_eq!(check, "ok", "{}", db.display());
    let mut statement = conn.prepare("SELECT id, v FROM t ORDER BY id").unwrap();
    let rows = statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    rows
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// `grow` grows the database before the stale offset. An unfixed snapshot then
/// names pages that only the skipped frames hold, so every later sync fails;
/// without it the skipped frames are lost silently.
async fn snapshot_after_wal_rewind(grow: bool) {
    let dir = tempfile::tempdir().unwrap();
    let bucket = tempfile::tempdir().unwrap();
    let client = || FileReplicaClient::new(bucket.path().to_string_lossy());
    let path = dir.path().join("db.sqlite");

    let db = Db::open(&path).unwrap();
    let app = Connection::open(&path).unwrap();
    app.execute_batch("CREATE TABLE t (id INTEGER PRIMARY KEY, v TEXT)")
        .unwrap();
    for id in 0..200 {
        app.execute(
            "INSERT INTO t (id, v) VALUES (?1, ?2)",
            params![id, value("v0", id)],
        )
        .unwrap();
    }
    let mut replica = Replica::new(db, client());
    let db = replica.db_mut().unwrap();
    db.sync().unwrap();
    db.checkpoint(CheckpointMode::Truncate).unwrap();
    for id in 0..5 {
        update(&app, "v1", id);
    }
    if grow {
        for id in 1000..1020 {
            app.execute(
                "INSERT INTO t (id, v) VALUES (?1, ?2)",
                params![id, value("v1", id)],
            )
            .unwrap();
        }
    }
    db.sync().unwrap();
    let durable_wal = wal_len(&path);

    // Captured and uploaded, then lost in the power cut.
    for id in 100..110 {
        update(&app, "v2", id);
    }
    db.sync().unwrap();
    replica.sync().await.unwrap();
    let stale_offset = wal_len(&path);
    let salts = wal_salts(&path);

    // Copy before closing: the last close checkpoints and removes the WAL.
    let crash = tempfile::tempdir().unwrap();
    copy_dir(dir.path(), crash.path());
    let path = crash.path().join("db.sqlite");
    std::fs::OpenOptions::new()
        .write(true)
        .open(wal_path(&path))
        .unwrap()
        .set_len(durable_wal)
        .unwrap();
    std::fs::remove_file(crash.path().join("db.sqlite-shm")).unwrap();
    drop(app);
    replica.into_db().unwrap().close().unwrap();

    // Restart: the capture opens first, as its contract asks, and the
    // application writes over the lost frames before the first sync.
    let mut replica = Replica::new(Db::open(&path).unwrap(), client());
    let app = Connection::open(&path).unwrap();
    let mut next = 0;
    while wal_len(&path) < stale_offset {
        update(&app, "v3", 150 + next % 20);
        next += 1;
    }
    assert_eq!(wal_len(&path), stale_offset);
    assert_eq!(wal_salts(&path), salts, "the rewind keeps the salts");
    for id in 180..183 {
        update(&app, "v4", id);
    }
    let db = replica.db_mut().unwrap();
    db.sync().unwrap();

    // An idle sync accepts the snapshot, and a later write chains onto it.
    let pos = db.pos().unwrap();
    db.sync().unwrap();
    assert_eq!(db.pos().unwrap(), pos);
    update(&app, "v5", 50);
    db.sync().unwrap();
    replica.sync().await.unwrap();

    let restored = crash.path().join("restored.sqlite");
    restore(&client(), &restored, TXID(0)).await.unwrap();
    let lost: Vec<_> = rows(&path)
        .into_iter()
        .zip(rows(&restored))
        .filter(|(want, got)| want != got)
        .map(|(want, got)| (want.0, want.1[..2].to_string(), got.1[..2].to_string()))
        .collect();
    assert_eq!(lost, [], "(id, committed version, restored version)");
    assert_eq!(rows(&path).len(), rows(&restored).len());
}

#[tokio::test]
async fn snapshot_after_wal_rewind_keeps_frames_before_the_stale_offset() {
    snapshot_after_wal_rewind(false).await;
}

#[tokio::test]
async fn snapshot_after_wal_rewind_keeps_growth_before_the_stale_offset() {
    snapshot_after_wal_rewind(true).await;
}
