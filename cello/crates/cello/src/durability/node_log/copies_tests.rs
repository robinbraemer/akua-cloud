// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
// Modified by Ryuz Corp (Cello): tests of rows whose copies are damaged or gone.
// Copyright 2026 Deno Land Inc. Apache-2.0 license.

//! A row can be on this node's disk, in a bundle and at a follower. Every copy
//! is sound, damaged (one flipped bit) or absent, in every combination.

use super::*;
use crate::ownership_store::{NodeLeaseWire, NodeLoadWire};
use crate::replication::ActivationOptions;
use std::future::Future;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Sound,
    Damaged,
    Absent,
}
use State::*;

/// Every way in which `N` copies can be sound, damaged or absent.
fn every<const N: usize>() -> impl Iterator<Item = [State; N]> {
    (0..3_usize.pow(N as u32)).map(|case| {
        std::array::from_fn(|at| [Sound, Damaged, Absent][case / 3_usize.pow(at as u32) % 3])
    })
}

fn flipped(bytes: &[u8]) -> Vec<u8> {
    let mut bytes = bytes.to_vec();
    let middle = bytes.len() / 2;
    bytes[middle] ^= 1;
    bytes
}

/// The follower: it hands out what a test put there.
#[derive(Default)]
struct Follower {
    /// Cell, transaction and segment, all of one epoch.
    rows: Mutex<Vec<(String, u64, Vec<u8>)>>,
    /// Which one. Zero stands for the first.
    epoch: std::sync::atomic::AtomicU64,
    asked: std::sync::atomic::AtomicU64,
    /// What happens elsewhere while it answers the next question.
    meanwhile: Mutex<Option<futures_util::future::BoxFuture<'static, ()>>>,
}

impl LogTransport for Follower {
    fn post<'a>(
        &'a self,
        _node: &'a str,
        _addr: &'a str,
        path: &'a str,
        _body: Vec<u8>,
        _deadline: Option<Duration>,
    ) -> std::pin::Pin<Box<dyn Future<Output = anyhow::Result<bytes::Bytes>> + Send + 'a>> {
        Box::pin(async move {
            self.asked.fetch_add(1, Ordering::SeqCst);
            let rows = self.rows.lock().unwrap().clone();
            let meanwhile = self.meanwhile.lock().unwrap().take();
            if let Some(meanwhile) = meanwhile {
                meanwhile.await;
            }
            let end = rows.len() as u64;
            let entries = (1..)
                .zip(rows)
                .map(|(seq, (cell, txid, bytes))| Entry {
                    seq,
                    cell,
                    cell_epoch: self.epoch.load(Ordering::SeqCst).max(1),
                    txid,
                    bytes,
                })
                .collect();
            Ok(bytes::Bytes::from(if path == "/peer/log/seal" {
                serde_json::to_vec(&SealResp {
                    end,
                    base: Some(0),
                    fragment_epoch: 1,
                    held_fragment_epoch: Some(1),
                })?
            } else {
                encode_tail_resp(&TailResp {
                    range: TailRange {
                        fragment_epoch: 1,
                        base: 0,
                        end,
                        complete: true,
                    },
                    entries,
                })
            }))
        })
    }
}

const HOUR: i64 = 3_600_000;

/// Its number, its file on this disk, and its segment.
type Row = (u64, PathBuf, Vec<u8>);

/// One server with its follower and its bucket.
struct Cloud {
    /// Its background loops run as long as this lives.
    _replication: crate::ltx_repl::Replication,
    ltx: Arc<crate::ltx_repl::LtxRepl>,
    manager: Arc<NodeLogManager>,
    bucket: Arc<Bucket>,
    follower: Arc<Follower>,
    record: log_tier::LogRecord,
    watch: PathBuf,
    _dir: tempfile::TempDir,
}

/// Closed epochs are in `cells/<cell>/ltx/e<epoch>/`.
fn objects_of(cell: &str, epoch: u64) -> String {
    format!("cells/{cell}/ltx/e{epoch}/")
}

impl Cloud {
    async fn new() -> Self {
        let dir = tempfile::tempdir().expect("test dir");
        let bucket = Arc::new(
            crate::dev::open_local_bucket(&dir.path().join("objects.sqlite3")).expect("dev bucket"),
        );
        let watch = dir.path().join("watch");
        let replication = crate::ltx_repl::Replication::start(
            bucket.as_ref().clone(),
            &watch,
            None,
            "test".into(),
            None,
        )
        .expect("replication starts");
        let ownership = Arc::new(crate::ownership_store::BucketOwnership::new(
            bucket.as_ref().clone(),
            bucket.as_ref().clone(),
            "n0".into(),
            "test-probe-key".into(),
        ));
        let follower = Arc::new(Follower::default());
        let ltx = replication.ltx();
        let manager = Arc::new(NodeLogManager::new_with_log_transport(
            "n0/gen1",
            bucket.clone(),
            Arc::new(OwnLog {
                ownership,
                nudge: Box::new(|| {}),
                write_lock: tokio::sync::Mutex::new(()),
            }),
            ltx.clone(),
            follower.clone(),
            cello_logic::log_evict::EvictionPolicy::default(),
        ));
        let record =
            log_tier::create_record(BTreeSet::from(["n1".to_string()]), 0).expect("ensemble");
        let cloud = Self {
            _replication: replication,
            ltx,
            manager,
            bucket,
            follower,
            record,
            watch,
            _dir: dir,
        };
        cloud.lease("n1", "gen0", None, HOUR).await;
        cloud.lease("n0", "gen1", Some(&cloud.record), HOUR).await;
        cloud
    }

    async fn lease(
        &self,
        node: &str,
        generation: &str,
        log: Option<&log_tier::LogRecord>,
        for_ms: i64,
    ) {
        let wire = NodeLeaseWire {
            node: node.into(),
            expires_ms: crate::ownership_store::now_ms().saturating_add_signed(for_ms),
            addr: format!("{node}:8081"),
            probe_public_key: String::new(),
            peer_protocol: 1,
            paced_handoff: false,
            generation: generation.into(),
            serving: None,
            log: log.map(|record| log_to_wire(record, true)),
            load: NodeLoadWire::default(),
        };
        let key = lease_key(node);
        let wire = serde_json::to_vec(&wire).unwrap();
        self.bucket.put(&key, wire).await.expect("lease publishes");
    }

    /// Another node, which knows nothing but the bucket.
    fn elsewhere(&self) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let bucket = self.bucket.as_ref().clone();
        let node =
            crate::ltx_repl::Replication::start(bucket, dir.path(), None, "test".into(), None)
                .unwrap();
        Self {
            ltx: node.ltx(),
            _replication: node,
            manager: self.manager.clone(),
            bucket: self.bucket.clone(),
            follower: self.follower.clone(),
            record: self.record.clone(),
            watch: dir.path().to_path_buf(),
            _dir: dir,
        }
    }

    /// The facets of an object that opened in this epoch.
    fn facets(&self, root: &str, epoch: u64) -> crate::runtime::facet_streams::FacetStreams {
        let facets = crate::runtime::facet_streams::FacetStreams::default();
        let spec = cello_logic::RestoreSpec {
            epoch,
            fresh: epoch == 1,
            took_over: false,
            resume_local: false,
            prior: None,
        };
        facets.register(root, &spec);
        facets
    }

    async fn open_facet(
        &self,
        facets: &crate::runtime::facet_streams::FacetStreams,
        root: &str,
        epoch: u64,
        names: &[String],
    ) -> anyhow::Result<PathBuf> {
        let path = |cell: &str, epoch| self.database(cell, epoch);
        (facets.open(Some(&self._replication), path, root, epoch, names)).await
    }

    /// From now on the bucket fails this kind of write to such a key.
    fn refuse(&self, write: &str, key: &str) {
        let row = if write == "INSERT" { "NEW" } else { "OLD" };
        self.objects(&format!(
            "CREATE TRIGGER refuse BEFORE {write} ON objects WHEN {row}.key LIKE '{key}'
             BEGIN SELECT RAISE(ABORT, 'refused'); END"
        ));
    }

    fn allow(&self) {
        self.objects("DROP TRIGGER refuse");
    }

    fn objects(&self, sql: &str) {
        let objects = rusqlite::Connection::open(self._dir.path().join("objects.sqlite3"));
        let objects = objects.unwrap();
        objects.busy_timeout(Duration::from_secs(5)).unwrap();
        objects.execute_batch(sql).unwrap();
    }

    fn database(&self, cell: &str, epoch: u64) -> PathBuf {
        let epoch = format!("e{epoch}");
        self.watch
            .join(cell)
            .join("ltx")
            .join(epoch)
            .join("db.sqlite")
    }

    async fn activate(&self, cell: &str, epoch: u64) -> anyhow::Result<()> {
        let options = ActivationOptions {
            cell,
            epoch,
            fresh: epoch == 1,
            took_over: false,
            resume_local: false,
            prior: None,
        };
        self.ltx.activate(options).await.map(|_| ())
    }

    /// A cell with `writes` rows that the follower confirmed and that are only
    /// on this disk. Returns the segment of each.
    async fn confirmed(&self, cell: &str, writes: u64) -> Vec<Row> {
        self.activate(cell, 1).await.expect("a new cell opens");
        (0..writes)
            .map(|_| self.write(cell, 1, "hello", false))
            .collect()
    }

    fn write(&self, cell: &str, epoch: u64, text: &str, by_bundle: bool) -> Row {
        rusqlite::Connection::open(self.database(cell, epoch))
            .unwrap()
            .execute_batch(&format!(
                "CREATE TABLE IF NOT EXISTS t(x); INSERT INTO t VALUES('{text}');"
            ))
            .unwrap();
        (self.ltx).stage_confirmed_row_for_test(cell, epoch, by_bundle)
    }

    /// How many writes an open cell has.
    fn writes(&self, cell: &str, epoch: u64) -> i64 {
        rusqlite::Connection::open(self.database(cell, epoch))
            .and_then(|db| db.query_row("SELECT COUNT(*) FROM t", [], |row| row.get(0)))
            .unwrap_or(-1)
    }

    async fn saved(&self, cell: &str, epoch: u64) {
        let saved = self.ltx.sync_wait(cell, epoch, Duration::from_secs(5));
        let saved = saved.await;
        assert!(matches!(saved, crate::replication::SyncWait::Durable));
    }

    /// The log of the process `gen-9`, which is dead.
    async fn dead(&self) -> &'static str {
        self.lease("n0", "gen-9", Some(&self.record), -HOUR).await;
        "n0/gen-9"
    }

    async fn closed(&self) -> BTreeMap<String, String> {
        self.manager.recovery_report().await.unwrap().closed
    }

    fn entry(&self, cell: &str, txid: u64, bytes: &[u8]) {
        let row = (cell.to_string(), txid, bytes.to_vec());
        self.follower.rows.lock().unwrap().push(row);
    }

    async fn bundle(&self, session: &str, name: &str, cell: &str, rows: &[(u64, Vec<u8>)]) {
        if rows.is_empty() {
            return;
        }
        let entries: Vec<_> = rows
            .iter()
            .map(|(txid, bytes)| cello_ltx::bundle::BundleEntry {
                cell: cell.into(),
                cell_epoch: 1,
                txid: *txid,
                bytes: bytes.clone(),
            })
            .collect();
        let body = cello_ltx::bundle::encode(&entries).expect("bundle encodes");
        let rows = cello_ltx::bundle::decode_rows(&body).expect("bundle decodes");
        let key = format!("log/{session}/bundle/{name}.ltxb");
        self.bucket.put(&key, body).await.expect("bundle lands");
        self.manager.bundle_index.lock().unwrap().insert(key, rows);
    }

    /// What the bucket has of the cell. Nothing damaged may ever be there.
    async fn in_bucket(&self, cell: &str) -> Vec<u64> {
        let mut rows = Vec::new();
        for meta in self.bucket.list(&objects_of(cell, 1)).await.unwrap() {
            let key = meta.location.as_ref().to_string();
            let (bytes, _) = self.bucket.get(&key).await.unwrap().unwrap();
            let file = cello_ltx::ltx::decode_file(&bytes);
            let header = file
                .unwrap_or_else(|error| panic!("{key} is damaged: {error}"))
                .header;
            rows.extend(header.min_txid.0..=header.max_txid.0);
        }
        rows.sort_unstable();
        rows
    }

    async fn loss_records(&self) -> Vec<serde_json::Value> {
        let mut records = Vec::new();
        for meta in self.bucket.list("log/").await.unwrap() {
            let key = meta.location.as_ref().to_string();
            if key.ends_with(".loss.json") {
                let (bytes, _) = self.bucket.get(&key).await.unwrap().unwrap();
                records.push(serde_json::from_slice(&bytes).unwrap());
            }
        }
        records
    }
}

fn offered(copies: &[State], rows: &[Row]) -> Vec<(u64, Vec<u8>)> {
    copies
        .iter()
        .zip(rows)
        .filter(|(copy, _)| **copy != Absent)
        .map(|(copy, (txid, _, bytes))| match copy {
            Damaged => (*txid, flipped(bytes)),
            _ => (*txid, bytes.clone()),
        })
        .collect()
}

/// Two rows, each on this disk, at the follower and in a bundle. The cell opens
/// again exactly if a sound copy of each row is left somewhere, with both
/// writes, and nothing damaged reaches the bucket.
#[test]
fn a_reset_cell_opens_with_the_first_sound_copy_of_every_row() {
    crate::asyncrt::shared_test_runtime().block_on(async {
        let cloud = Cloud::new().await;
        let _registered = cloud.ltx.register_durability(cloud.manager.clone());
        let mut wrong = Vec::new();
        for (case, copies) in every::<6>().enumerate() {
            let cell = format!("Shelf:{case}");
            let rows = cloud.confirmed(&cell, 2).await;
            let (own, others) = copies.split_at(2);
            let (follower, bundle) = others.split_at(2);
            cloud.follower.rows.lock().unwrap().clear();
            for (txid, bytes) in offered(follower, &rows) {
                cloud.entry(&cell, txid, &bytes);
            }
            let bundled = offered(bundle, &rows);
            cloud
                .bundle("n0/gen1", &format!("e1-{case:08}"), &cell, &bundled)
                .await;
            for (copy, (_, path, bytes)) in own.iter().zip(&rows) {
                match copy {
                    Sound => {}
                    Damaged => std::fs::write(path, flipped(bytes)).unwrap(),
                    Absent => std::fs::remove_file(path).unwrap(),
                }
            }
            cloud.ltx.discard(&cell, 1);
            let asked = cloud.follower.asked.load(Ordering::SeqCst);
            let opened = cloud.activate(&cell, 2).await;
            let asked = cloud.follower.asked.load(Ordering::SeqCst) - asked;

            let left = (0..2).all(|row| (0..3).any(|place| copies[place * 2 + row] == Sound));
            let kept = own == [Sound, Sound];
            let writes = (opened.as_ref().ok()).map(|()| cloud.writes(&cell, 2));
            let saved = cloud
                .bucket
                .list(&objects_of(&cell, 1))
                .await
                .unwrap()
                .len();
            let mut sound = true;
            for meta in cloud.bucket.list(&objects_of(&cell, 1)).await.unwrap() {
                let object = cloud
                    .bucket
                    .get(meta.location.as_ref())
                    .await
                    .unwrap()
                    .unwrap()
                    .0;
                sound &= cello_ltx::ltx::decode_file(&object).is_ok();
            }
            if writes != left.then_some(2) || !sound || (!left && saved > 0) || (kept && asked > 0)
            {
                let opened = opened.err().map(|error| format!("{error:#}"));
                wrong.push(format!("{copies:?}: {writes:?}, sound {sound}, {opened:?}"));
            }
            if opened_epoch(&cloud, &cell) {
                cloud.ltx.discard(&cell, 2);
            }
        }
        assert!(
            wrong.is_empty(),
            "{} of 729 wrong, such as {:#?}",
            wrong.len(),
            &wrong[..wrong.len().min(8)]
        );
    });
}

fn opened_epoch(cloud: &Cloud, cell: &str) -> bool {
    cloud.ltx.is_resident(cell, 2)
}

/// Two copies that are both sound and differ. Nobody can tell which one was
/// acknowledged, so the cell stays closed and says so.
#[test]
fn a_cell_with_two_different_sound_copies_of_a_row_stays_closed() {
    crate::asyncrt::shared_test_runtime().block_on(async {
        let cloud = Cloud::new().await;
        let _registered = cloud.ltx.register_durability(cloud.manager.clone());
        let rows = cloud.confirmed("Shelf:a", 2).await;
        let other = cloud.confirmed("Shelf:b", 2).await;
        assert_ne!(rows[1].2, other[1].2, "another row with the same number");
        cloud.entry("Shelf:a", rows[0].0, &rows[0].2);
        cloud.entry("Shelf:a", rows[1].0, &other[1].2);
        std::fs::remove_file(&rows[0].1).unwrap();
        cloud.ltx.discard("Shelf:a", 1);
        let error = cloud
            .activate("Shelf:a", 2)
            .await
            .expect_err("it stays closed");
        let error = format!("{error:#}");
        assert!(error.contains("copies of it differ"), "{error}");
        assert_eq!(cloud.closed().await.get("Shelf:a"), Some(&error));
        assert!(cloud.in_bucket("Shelf:a").await.is_empty());

        // It finds the right copy, and nobody says any more that it is closed.
        cloud.follower.rows.lock().unwrap().clear();
        cloud.entry("Shelf:a", rows[0].0, &rows[0].2);
        cloud.activate("Shelf:a", 2).await.expect("it opens");
        assert_eq!(cloud.writes("Shelf:a", 2), 2);
        assert_eq!(cloud.closed().await, BTreeMap::new());
    });
}

/// A few bits of an LZ4 frame mean nothing. Two copies that differ only there
/// have the same content, and the cell must not stay closed over them.
#[test]
fn two_copies_with_the_same_content_agree() {
    crate::asyncrt::shared_test_runtime().block_on(async {
        let cloud = Cloud::new().await;
        let (txid, _, bytes) = cloud.confirmed("Shelf:a", 1).await.remove(0);
        let mut rows = GatheredRows::new();
        assert!(offer_row(&mut rows, "Shelf:a", 1, txid, bytes.clone()));
        let mut harmless = 0;
        for bit in 0..bytes.len() * 8 {
            let mut other = bytes.clone();
            other[bit / 8] ^= 1 << (bit % 8);
            harmless += usize::from(offer_row(&mut rows, "Shelf:a", 1, txid, other));
        }
        let rows = &rows[&("Shelf:a".to_string(), 1)];
        assert!(!rows.disputed(txid), "the same content");
        assert!(harmless > 0, "no such bit in this row");
    });
}

/// The log of a dead session: two bundles and the follower have two rows.
/// Everything that is sound somewhere reaches the bucket, nothing damaged does,
/// and a row that nobody has sound is on record as lost, by name. The log is
/// sealed either way: one row must not keep every other cell closed.
#[test]
fn a_recovery_brings_in_the_first_sound_copy_of_every_row() {
    crate::asyncrt::shared_test_runtime().block_on(async {
        let cloud = Cloud::new().await;
        let mut wrong = Vec::new();
        for (case, copies) in every::<6>().enumerate() {
            let cell = format!("Shelf:{case}");
            let session = format!("n0/gen-{case}");
            let rows = cloud.confirmed(&cell, 2).await;
            cloud.ltx.discard(&cell, 1);
            let dead = format!("gen-{case}");
            cloud.lease("n0", &dead, Some(&cloud.record), -HOUR).await;
            cloud.follower.rows.lock().unwrap().clear();
            for (txid, bytes) in offered(&copies[4..], &rows) {
                cloud.entry(&cell, txid, &bytes);
            }
            for (bundle, copies) in [&copies[..2], &copies[2..4]].into_iter().enumerate() {
                let bundled = offered(copies, &rows);
                cloud
                    .bundle(&session, &format!("e1-{bundle:08}"), &cell, &bundled)
                    .await;
            }
            let done = cloud.manager.recover_as(&session, Mode::Boot).await;

            let has = |row: usize, state| (0..3).any(|place| copies[place * 2 + row] == state);
            // What nobody shows, nobody misses, unless a later row is there.
            let known = |row: usize| has(row, Sound) || has(row, Damaged);
            let first_lost = (0..2).find(|row| !has(*row, Sound) && (*row..2).any(known));
            let expected: Vec<u64> = (0..2)
                .filter(|row| has(*row, Sound) && first_lost.is_none_or(|lost| *row < lost))
                .map(|row| rows[row].0)
                .collect();
            let mut saved = Vec::new();
            for meta in cloud.bucket.list(&objects_of(&cell, 1)).await.unwrap() {
                let object = cloud
                    .bucket
                    .get(meta.location.as_ref())
                    .await
                    .unwrap()
                    .unwrap()
                    .0;
                match cello_ltx::ltx::decode_file(&object) {
                    Ok(file) => saved.extend(file.header.min_txid.0..=file.header.max_txid.0),
                    Err(_) => saved.push(u64::MAX),
                }
            }
            saved.sort_unstable();
            let named = cloud.loss_records().await.iter().any(|record| {
                record["rows"].as_array().into_iter().flatten().any(|row| {
                    row["cell"] == cell.as_str()
                        && Some(row["txid"].as_u64().unwrap()) == first_lost.map(|row| rows[row].0)
                })
            });
            if saved != expected || named != first_lost.is_some() || done.is_err() {
                let done = done.err().map(|error| format!("{error:#}"));
                wrong.push(format!(
                    "{copies:?}: {saved:?} instead of {expected:?}, named {named}, {done:?}"
                ));
            }
        }
        assert!(
            wrong.is_empty(),
            "{} of 729 wrong, such as {:#?}",
            wrong.len(),
            &wrong[..wrong.len().min(8)]
        );
    });
}

/// The cell runs, and the segment on its own disk is damaged before it is
/// saved. That is no proof, whichever way it is saved.
#[test]
fn a_running_cell_does_not_save_a_damaged_row() {
    crate::asyncrt::shared_test_runtime().block_on(async {
        for at in 0..2 {
            let cloud = Cloud::new().await;
            let _registered = cloud.ltx.register_durability(cloud.manager.clone());
            let rows = cloud.confirmed("Shelf:a", 2).await;
            std::fs::write(&rows[at].1, flipped(&rows[at].2)).unwrap();
            let saved = cloud
                .ltx
                .sync_wait("Shelf:a", 1, Duration::from_secs(5))
                .await;
            assert!(
                !matches!(saved, crate::replication::SyncWait::Durable),
                "row {at}"
            );
            assert!(cloud.in_bucket("Shelf:a").await.is_empty());
        }
    });
}

/// The same with the bundle loop, and then the cell gets its row back from the
/// follower. It runs all the time, so nobody else would ever repair it.
#[test]
fn a_damaged_row_is_not_bundled_and_comes_back_from_the_follower() {
    crate::asyncrt::shared_test_runtime().block_on(async {
        for absent in [false, true] {
            let cloud = Cloud::new().await;
            let _registered = cloud.ltx.register_durability(cloud.manager.clone());
            let rows = cloud.confirmed("Shelf:a", 2).await;
            if absent {
                std::fs::remove_file(&rows[0].1).unwrap();
            } else {
                std::fs::write(&rows[0].1, flipped(&rows[0].2)).unwrap();
            }
            let shipper = FleetShipper {
                node: "n0/gen1".to_string(),
                transport: cloud.manager.transport.clone(),
                live_log: cloud.manager.live_log.clone(),
                record: cloud.record.clone(),
                activated: Arc::new(std::sync::atomic::AtomicBool::new(true)),
                epoch: cloud.record.epoch,
                members: vec![Member {
                    node: "n1".to_string(),
                    addr: "n1:8081".to_string(),
                }],
                lanes: Vec::new(),
                pipeline: 4,
                seq: std::sync::atomic::AtomicU64::new(0),
                degraded: Arc::new(std::sync::atomic::AtomicBool::new(false)),
                outstanding: Arc::new(std::sync::atomic::AtomicU64::new(0)),
                policy: cloud.manager.policy.clone(),
                stream: None,
                stream_transport: false,
            };
            *cloud.manager.inner.lock().unwrap() = Some(Arc::new(shipper));
            cloud.ltx.want_rows_saved_for_test("Shelf:a", 1);
            crate::asyncrt::sleep(Duration::from_millis(4_500)).await;
            let bundles = cloud.bucket.list("log/n0/gen1/bundle/").await.unwrap();
            assert!(bundles.is_empty(), "the damaged row counts as saved");

            for (txid, _, bytes) in &rows {
                cloud.entry("Shelf:a", *txid, bytes);
            }
            let started = mono_ms();
            // In a bundle, or by itself once the follower takes nothing more.
            loop {
                let bundled = cloud.manager.uncovered_bundle_rows().await.unwrap();
                if !bundled.is_empty() || cloud.in_bucket("Shelf:a").await == [1, 2] {
                    break;
                }
                assert!(mono_ms() - started < 15_000, "it stands for good");
                crate::asyncrt::sleep(Duration::from_millis(200)).await;
            }
            for (_, path, bytes) in &rows {
                assert_eq!(&std::fs::read(path).unwrap(), bytes);
            }
        }
    });
}

/// Of one cell a dead log has two sound copies of a row that differ. Every
/// other cell comes back, the log can go, and this one stays closed on every
/// node, with all copies and by name, until somebody decides.
#[test]
fn a_cell_with_two_different_copies_holds_up_no_other() {
    crate::asyncrt::shared_test_runtime().block_on(async {
        for (first, second) in [
            ("e1-1", "e1-2"),
            ("e1-1", "follower"),
            ("follower", "follower"),
        ] {
            let cloud = Cloud::new().await;
            let mut rows = cloud.confirmed("Shelf:a", 2).await;
            crate::asyncrt::sleep(Duration::from_millis(5)).await;
            rows.push(cloud.write("Shelf:a", 1, "hello", false));
            let other = cloud.confirmed("Shelf:b", 2).await;
            let made_ms = |row: &Row| {
                let header = cello_ltx::ltx::Header::parse(&row.2).unwrap();
                header.timestamp as u64
            };
            let since_ms = made_ms(&rows[1]).min(made_ms(&other[1]));
            assert!(since_ms < made_ms(&rows[2]));
            for cell in ["Shelf:a", "Shelf:b"] {
                cloud.ltx.discard(cell, 1);
            }
            let dead = cloud.dead().await;
            for (place, rows) in [(first, &rows), (second, &other)] {
                let rows: Vec<_> = rows.iter().map(|row| (row.0, row.2.clone())).collect();
                // The second place has another row 2 and not the first one.
                let rows = if place == second && rows.len() == 2 {
                    &rows[1..]
                } else {
                    &rows
                };
                if place == "follower" {
                    rows.iter()
                        .for_each(|(txid, bytes)| cloud.entry("Shelf:a", *txid, bytes));
                } else {
                    cloud.bundle(dead, place, "Shelf:a", rows).await;
                }
            }
            for (txid, _, bytes) in &other {
                cloud.entry("Shelf:b", *txid, bytes);
            }
            cloud
                .manager
                .recover_as(dead, Mode::Sweep)
                .await
                .expect("the log is recovered");
            assert_eq!(cloud.in_bucket("Shelf:b").await, [1, 2]);
            assert_eq!(cloud.in_bucket("Shelf:a").await, [1]);
            let closed = "cells/Shelf:a/ltx/closed-e1.ltxb";
            let (copies, _) = cloud.bucket.get(closed).await.unwrap().unwrap();
            let kept = copies.clone();
            let mut kept: Vec<_> = (cello_ltx::bundle::decode_rows(&kept).unwrap().iter())
                .map(|row| {
                    (
                        row.txid,
                        cello_ltx::bundle::slice(&kept, row).unwrap().to_vec(),
                    )
                })
                .collect();
            let mut all = vec![
                (2, rows[1].2.clone()),
                (2, other[1].2.clone()),
                (3, rows[2].2.clone()),
            ];
            kept.sort();
            all.sort();
            assert!(kept == all, "the copies are gone with the log");

            // Another node knows nothing but the bucket.
            let dir = tempfile::tempdir().unwrap();
            let bucket = cloud.bucket.as_ref().clone();
            let elsewhere =
                crate::ltx_repl::Replication::start(bucket, dir.path(), None, "test".into(), None)
                    .unwrap();
            let open = |cell| ActivationOptions {
                cell,
                epoch: 2,
                fresh: false,
                took_over: true,
                resume_local: false,
                prior: None,
            };
            elsewhere
                .ltx()
                .activate(open("Shelf:b"))
                .await
                .expect("it is back");
            let error = elsewhere
                .ltx()
                .activate(open("Shelf:a"))
                .await
                .err()
                .expect("it is closed");
            assert!(format!("{error:#}").contains(closed), "{error:#}");
            elsewhere.ltx().check_unfolded_cells().await;
            assert!(elsewhere.ltx().unfolded_cells().contains_key("Shelf:a"));

            // Whoever asks hears of it, also before anybody calls the cell.
            for _ in 0..2 {
                let disputed = cloud.manager.recovery_report().await.unwrap().disputed;
                assert_eq!(disputed.keys().collect::<Vec<_>>(), ["Shelf:a"]);
                let missing = disputed["Shelf:a"];
                assert_eq!(missing.writes, 2, "the second and the third");
                assert_eq!(missing.since_ms, since_ms, "the first of them");
            }
            elsewhere.ltx().reopen_cell("Shelf:a").await.unwrap();
            assert_eq!(
                elsewhere.ltx().disputed_cells().await.unwrap(),
                BTreeMap::new()
            );
            let given_up = "cells/Shelf:a/ltx/given-up-e1.ltxb";
            let (still, _) = cloud.bucket.get(given_up).await.unwrap().unwrap();
            assert_eq!(still, copies, "nothing is thrown away");
            elsewhere
                .ltx()
                .activate(open("Shelf:a"))
                .await
                .expect("somebody decided");
            elsewhere.ltx().check_unfolded_cells().await;
            assert_eq!(elsewhere.ltx().unfolded_cells(), BTreeMap::new());
        }
    });
}

/// The bucket takes one of the two objects that close a cell, and not the other.
/// Then the log stays, with both copies, and the next attempt closes the cell. As
/// soon as it is closed, whoever asks hears of it.
#[test]
fn a_log_stays_until_its_cell_is_closed() {
    crate::asyncrt::shared_test_runtime().block_on(async {
        for refused in ["closed/%", "%/ltx/closed-%"] {
            let cloud = Cloud::new().await;
            let rows = cloud.confirmed("Shelf:a", 2).await;
            let other = cloud.confirmed("Shelf:b", 2).await;
            for cell in ["Shelf:a", "Shelf:b"] {
                cloud.ltx.discard(cell, 1);
            }
            let dead = cloud.dead().await;
            for (txid, _, bytes) in rows.iter().chain(&other[1..]) {
                cloud.entry("Shelf:a", *txid, bytes);
            }
            cloud.refuse("INSERT", refused);
            let failed = cloud.manager.recover_as(dead, Mode::Sweep).await;
            failed.expect_err("the cell could not be closed");
            let closed = || async {
                let lock = cloud.bucket.get("cells/Shelf:a/ltx/closed-e1.ltxb").await;
                let listed = cloud.elsewhere().ltx.disputed_cells().await.unwrap();
                (lock.unwrap().is_some(), listed.len())
            };
            assert_eq!(closed().await, (false, 0), "{refused}");
            cloud.allow();
            cloud.manager.recover_as(dead, Mode::Sweep).await.unwrap();
            assert_eq!(closed().await, (true, 1), "{refused}");
        }
    });
}

/// While somebody opens a cell again, a recovery that did not finish the first
/// time closes it once more. It must not disappear from the list.
#[test]
fn a_cell_that_closes_again_while_it_opens_is_still_named() {
    crate::asyncrt::shared_test_runtime().block_on(async {
        let cloud = Cloud::new().await;
        let rows = cloud.confirmed("Shelf:a", 1).await;
        let other = cloud.confirmed("Shelf:b", 2).await;
        let mut both = GatheredRows::new();
        for (_, _, bytes) in [&rows[0], &other[0]] {
            assert!(offer_row(&mut both, "Shelf:a", 1, 1, bytes.clone()));
        }
        cloud.ltx.discard("Shelf:a", 1);
        let (_, both) = both.pop_first().unwrap();
        cloud.ltx.close_cell("Shelf:a", 1, both).await.unwrap();
        cloud.objects(
            "CREATE TABLE before AS SELECT * FROM objects WHERE key LIKE '%closed%';
             CREATE TRIGGER again AFTER DELETE ON objects WHEN OLD.key LIKE '%/ltx/closed-%'
             BEGIN INSERT OR REPLACE INTO objects SELECT * FROM before; END",
        );
        cloud.ltx.reopen_cell("Shelf:a").await.unwrap();
        cloud.objects("DROP TRIGGER again");
        let activated = cloud.activate("Shelf:a", 2).await;
        activated.expect_err("it is closed once more");
        assert_eq!(cloud.ltx.disputed_cells().await.unwrap().len(), 1);
        cloud.ltx.reopen_cell("Shelf:a").await.unwrap();
        cloud.activate("Shelf:a", 2).await.expect("it opens");
        assert_eq!(cloud.ltx.disputed_cells().await.unwrap().len(), 0);
    });
}

/// Rows of two epochs of a cell are disputed. Whoever opens it says so once.
#[test]
fn a_cell_that_closed_twice_opens_at_once() {
    crate::asyncrt::shared_test_runtime().block_on(async {
        let cloud = Cloud::new().await;
        for epoch in ["e1", "e2"] {
            let key = format!("cells/Shelf:a/ltx/closed-{epoch}.ltxb");
            cloud.bucket.put(&key, vec![1]).await.unwrap();
        }
        (cloud.activate("Shelf:a", 3).await).expect_err("it is closed");
        cloud.ltx.reopen_cell("Shelf:a").await.unwrap();
        cloud.activate("Shelf:a", 3).await.expect("it opens");
    });
}

/// The entries of cells that opened again stay for good. With many of them the
/// answer still comes before `akua` gives up, although the bucket takes its time.
#[test]
fn many_old_entries_hold_up_no_answer() {
    crate::asyncrt::shared_test_runtime().block_on(async {
        use object_store::throttle::{ThrottleConfig, ThrottledStore};
        use object_store::ObjectStoreExt as _;
        const OLD: u32 = 300;
        let each = Duration::from_millis(20);
        let config = ThrottleConfig {
            wait_list_with_delimiter_per_call: each,
            ..Default::default()
        };
        let store = object_store::memory::InMemory::new();
        let store: Arc<dyn object_store::ObjectStore> =
            Arc::new(ThrottledStore::new(store, config));
        let body = r#"{"since_ms":1,"writes":2}"#;
        for n in 0..OLD {
            let key = format!("closed/Shelf:{n}").into();
            store.put(&key, body.into()).await.unwrap();
        }
        let lock = "cells/Shelf:7/ltx/closed-e1.ltxb".into();
        store.put(&lock, body.into()).await.unwrap();
        let dir = tempfile::tempdir().unwrap();
        let ltx = crate::ltx_repl::LtxRepl::start_with_store_for_test(dir.path(), store);
        let started = std::time::Instant::now();
        let disputed = ltx.disputed_cells().await.unwrap();
        let took = started.elapsed();
        assert_eq!(disputed.keys().collect::<Vec<_>>(), ["Shelf:7"]);
        // One after the other: 6 s. All at once: 20 ms, and that would be too
        // much for a bucket.
        assert!(took < each * OLD / 6, "{took:?}");
        assert!(took >= each * OLD / 64, "{took:?}");
    });
}

/// A process dies between any two steps of closing a cell or opening it again.
/// The cell is then either closed and on the list, or open and not on it.
#[test]
fn a_closed_cell_and_its_list_entry_outlive_a_crash_together() {
    crate::asyncrt::shared_test_runtime().block_on(async {
        let (closed, given_up) = (
            "cells/Shelf:a/ltx/closed-e1.ltxb",
            "cells/Shelf:a/ltx/given-up-e1.ltxb",
        );
        for died in ["closing", "copying", "renaming"] {
            let cloud = Cloud::new().await;
            let rows = cloud.confirmed("Shelf:a", 2).await;
            let other = cloud.confirmed("Shelf:b", 2).await;
            for cell in ["Shelf:a", "Shelf:b"] {
                cloud.ltx.discard(cell, 1);
            }
            let dead = cloud.dead().await;
            for (txid, _, bytes) in rows.iter().chain(&other[1..]) {
                cloud.entry("Shelf:a", *txid, bytes);
            }
            if died == "closing" {
                // The entry was written, the lock was not, and the log is not
                // sealed: the next one starts again.
                cloud.bucket.put("closed/Shelf:a", vec![1]).await.unwrap();
                assert!(cloud.ltx.disputed_cells().await.unwrap().is_empty());
            }
            cloud.manager.recover_as(dead, Mode::Sweep).await.unwrap();
            // Whoever goes on after the crash knows nothing but the bucket.
            let dir = tempfile::tempdir().unwrap();
            let bucket = cloud.bucket.as_ref().clone();
            let next =
                crate::ltx_repl::Replication::start(bucket, dir.path(), None, "test".into(), None)
                    .unwrap();
            let next = Cloud {
                ltx: next.ltx(),
                _replication: next,
                watch: dir.path().to_path_buf(),
                ..cloud
            };
            let cloud = next;
            let disputed = || async { cloud.ltx.disputed_cells().await.unwrap().len() };
            assert_eq!(disputed().await, 1, "{died}");
            let (copies, _) = cloud.bucket.get(closed).await.unwrap().unwrap();
            if died == "copying" {
                cloud.bucket.put(given_up, copies.clone()).await.unwrap();
                assert_eq!(disputed().await, 1);
                cloud
                    .activate("Shelf:a", 2)
                    .await
                    .expect_err("still closed");
            }
            if died == "renaming" {
                cloud.bucket.put(given_up, copies.clone()).await.unwrap();
                cloud.bucket.delete(closed).await.unwrap();
                assert_eq!(disputed().await, 0, "it opens");
            }
            cloud.ltx.reopen_cell("Shelf:a").await.unwrap();
            cloud.ltx.reopen_cell("Shelf:a").await.expect("once more");
            cloud.activate("Shelf:a", 2).await.expect("it opens");
            assert_eq!(cloud.writes("Shelf:a", 2), 1, "with the write before");
            assert_eq!(disputed().await, 0);
            assert_eq!(cloud.bucket.get(given_up).await.unwrap().unwrap().0, copies);
        }
    });
}

/// A facet was written twice and deleted. The first row was in the bucket and
/// went with it, or none was. Its server dies, and the follower and a bundle
/// still have rows: they are neither a loss nor uploaded again. The facet that
/// was created in its place comes back whole.
#[test]
fn the_rows_of_a_deleted_facet_are_neither_lost_nor_uploaded_again() {
    crate::asyncrt::shared_test_runtime().block_on(async {
        for uploaded in 0..3 {
            let cloud = Cloud::new().await;
            let name = |names: &[&str]| {
                let names: Vec<_> = names.iter().map(ToString::to_string).collect();
                crate::engine_api::facet_cell("Shelf:a", &names)
            };
            let (old, below) = (name(&["app"]), name(&["app", "below"]));
            let new = name(&["app\0id"]);
            let names: [&[&str]; 3] = [&["app"], &["app", "below"], &["app\0id"]];
            let facets = cloud.facets("Shelf:a", 1);
            cloud.activate("Shelf:a", 1).await.unwrap();
            for (facet, names) in [&old, &below, &new].into_iter().zip(names) {
                let names: Vec<_> = names.iter().map(ToString::to_string).collect();
                (cloud.open_facet(&facets, "Shelf:a", 1, &names).await).unwrap();
                let rows: Vec<_> = (0..3)
                    .map(|_| cloud.write(facet, 1, "hello", false))
                    .map(|row| (row.0, row.2))
                    .collect();
                if facet != &new {
                    (cloud.ltx.upload_rows(facet, 1, &rows[..uploaded]).await).unwrap();
                }
                let left = if facet == &new {
                    &rows
                } else {
                    &rows[uploaded..]
                };
                for (txid, bytes) in left {
                    cloud.entry(facet, *txid, bytes);
                }
                let bundle = format!("e1-{}", facet.len() + usize::from(facet == &new));
                cloud.bundle("n0/gen-9", &bundle, facet, &left[..1]).await;
            }
            let app = ["app".to_string()];
            let delete = || {
                let local = |cell: &str| cloud.watch.join(cell);
                facets.delete(Some(&cloud._replication), local, "Shelf:a", 1, &app)
            };
            let left = || async {
                let left = cloud.bucket.list(&format!("cells/{old}/")).await.unwrap();
                let left = left.iter().map(|meta| meta.location.filename().unwrap());
                left.map(ToString::to_string).collect::<Vec<_>>()
            };
            // Without the mark a row that is gone looks like a loss.
            let before = left().await;
            cloud.refuse("INSERT", "%/retired.json");
            delete().await.expect_err("the bucket takes no mark");
            assert_eq!(left().await, before, "{uploaded}");
            cloud.allow();
            // Twice, as after a failure. Only the marks stay.
            for _ in 0..2 {
                let resident = vec![old.clone(), below.clone()];
                (cloud.ltx.delete_streams(&old, 1, resident).await).unwrap();
            }
            assert_eq!(left().await, ["retired.json"; 2]);
            cloud.ltx.discard(&new, 1);
            let dead = cloud.dead().await;
            cloud.manager.recover_as(dead, Mode::Sweep).await.unwrap();
            assert_eq!(cloud.loss_records().await, Vec::<serde_json::Value>::new());
            for facet in [&old, &below] {
                assert!(cloud.in_bucket(facet).await.is_empty(), "{uploaded}");
            }
            assert_eq!(cloud.in_bucket(&new).await, [1, 2, 3]);
        }
    });
}

/// A facet is deleted, and then the deletion itself gets lost: its object falls
/// back to the state before, with a loss on record or because its owner said so.
/// It opens the facet under the old name again, and what the facet confirms from
/// now on must come back like any other write. Once more after a second time.
#[test]
fn a_facet_counts_again_after_its_deletion_got_lost() {
    crate::asyncrt::shared_test_runtime().block_on(async {
        let mut wrong = Vec::new();
        for (times, server_dies) in [(0, true), (1, true), (1, false), (2, true), (2, false)] {
            let cloud = Cloud::new().await;
            let _registered = cloud.ltx.register_durability(cloud.manager.clone());
            let (root, app) = ("Shelf:a", ["app".to_string()]);
            let facet = crate::engine_api::facet_cell(root, &app);
            cloud.activate(root, 1).await.unwrap();
            cloud.saved(root, 1).await;
            for epoch in 1..=times {
                let facets = cloud.facets(root, epoch);
                cloud.open_facet(&facets, root, epoch, &app).await.unwrap();
                cloud.write(&facet, epoch, "old", false);
                cloud.saved(&facet, epoch).await;
                cloud.write(&facet, epoch, "older", false);
                let local = |cell: &str| cloud.watch.join(cell);
                let node = Some(&cloud._replication);
                facets.delete(node, local, root, epoch, &app).await.unwrap();
                // The object comes back with the next epoch, as it does whenever
                // somebody opens it from the bucket.
                cloud.ltx.discard(root, epoch);
                cloud.activate(root, epoch + 1).await.unwrap();
            }
            let epoch = times + 1;
            let facets = cloud.facets(root, epoch);
            cloud.open_facet(&facets, root, epoch, &app).await.unwrap();
            cloud.follower.epoch.store(epoch, Ordering::SeqCst);
            for text in ["new", "newer"] {
                let (txid, _, bytes) = cloud.write(&facet, epoch, text, false);
                cloud.entry(&facet, txid, &bytes);
            }
            cloud.ltx.discard(&facet, epoch);
            let writes = if server_dies {
                let dead = cloud.dead().await;
                cloud.manager.recover_as(dead, Mode::Sweep).await.unwrap();
                let next = cloud.elsewhere();
                next.activate(&facet, epoch + 1).await.expect("it opens");
                next.writes(&facet, epoch + 1)
            } else {
                match cloud.activate(&facet, epoch + 1).await {
                    Ok(()) => cloud.writes(&facet, epoch + 1),
                    Err(error) => {
                        wrong.push(format!("{times} times, it stays closed: {error:#}"));
                        continue;
                    }
                }
            };
            let losses = cloud.loss_records().await.len();
            if (writes, losses) != (2, 0) {
                wrong.push(format!(
                    "{times} times deleted, server dies {server_dies}: {writes} of 2, {losses} losses"
                ));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    });
}

/// The bucket covers every row of a retired epoch, up to the highest number
/// there is. Nothing is missing behind that, and nobody has a row of it.
#[test]
fn nothing_is_missing_behind_the_last_number() {
    let nobody = GatheredRows::new();
    let wanted = |covered, acked| Wanted::from([(("Shelf:a".to_string(), 1), (covered, acked))]);
    for (covered, acked, missing) in [(u64::MAX, 3, None), (2, 3, Some(3)), (3, 3, None)] {
        let wanted = wanted(covered, acked);
        let first = first_missing(&wanted, &nobody).next();
        assert_eq!(first.map(|(_, txid)| txid), missing, "{covered} {acked}");
    }
}

/// A node stands still while it deletes a facet. Meanwhile the deletion got lost,
/// and another node owns the object and writes to the facet. The first node goes
/// on, and takes only what there was when it began.
#[test]
fn a_late_deletion_spares_what_the_next_owner_wrote() {
    crate::asyncrt::shared_test_runtime().block_on(async {
        let cloud = Cloud::new().await;
        let facet = crate::engine_api::facet_cell("Shelf:a", &["app".to_string()]);
        cloud.confirmed(&facet, 1).await;
        cloud.saved(&facet, 1).await;
        let next = cloud.elsewhere();
        next.activate(&facet, 2).await.unwrap();
        next.write(&facet, 2, "new", false);
        next.saved(&facet, 2).await;
        cloud.ltx.delete_local(&facet, 1);
        (cloud
            .ltx
            .delete_streams(&facet, 1, vec![facet.clone()])
            .await)
            .unwrap();
        assert!(cloud.in_bucket(&facet).await.is_empty());
        let later = cloud.bucket.list(&objects_of(&facet, 2)).await.unwrap();
        assert!(!later.is_empty(), "the write of the next owner is gone");
    });
}

/// The same, but two different copies of a write of the next owner closed the
/// facet. The object that closes it, and later the copies that its owner gave
/// up, belong to that owner too.
#[test]
fn a_late_deletion_spares_the_copies_of_a_closed_facet() {
    crate::asyncrt::shared_test_runtime().block_on(async {
        let cloud = Cloud::new().await;
        let facet = crate::engine_api::facet_cell("Shelf:a", &["app".to_string()]);
        cloud.confirmed(&facet, 1).await;
        cloud.saved(&facet, 1).await;
        cloud.ltx.delete_local(&facet, 1);
        let next = cloud.elsewhere();
        cloud.follower.epoch.store(2, Ordering::SeqCst);
        let mut disputed = Vec::new();
        for (cell, text) in [(facet.as_str(), "confirmed"), ("Shelf:b", "other")] {
            next.activate(cell, 2).await.unwrap();
            next.write(cell, 2, "saved", false);
            next.saved(cell, 2).await;
            let (txid, _, bytes) = next.write(cell, 2, text, false);
            cloud.entry(&facet, txid, &bytes);
            disputed.push(txid);
        }
        assert_eq!(disputed[0], disputed[1]);
        let dead = cloud.dead().await;
        cloud.manager.recover_as(dead, Mode::Sweep).await.unwrap();
        let late = || (cloud.ltx).delete_streams(&facet, 1, vec![facet.clone()]);
        let later = cloud.elsewhere();
        late().await.unwrap();
        assert_eq!(later.ltx.disputed_cells().await.unwrap().len(), 1);
        let opened = later.activate(&facet, 3).await;
        opened.expect_err("it opens without the write that was confirmed");
        later.ltx.reopen_cell(&facet).await.unwrap();
        late().await.unwrap();
        let given_up = format!("cells/{facet}/ltx/given-up-e2.ltxb");
        let copies = cloud.bucket.get(&given_up).await.unwrap();
        assert!(copies.is_some(), "the copies are gone");
    });
}

/// Nothing runs below a facet that is deleted in epoch 9. What is below it goes
/// all the same, with a mark. Later epochs stay, and so does what is beside it.
#[test]
fn a_deletion_takes_all_below_and_nothing_beside_or_later() {
    crate::asyncrt::shared_test_runtime().block_on(async {
        let cloud = Cloud::new().await;
        let facet = |names: &[&str]| {
            let names: Vec<_> = names.iter().map(ToString::to_string).collect();
            crate::engine_api::facet_cell("Shelf:a", &names)
        };
        let gone = ["e1/0", "e9/0", "closed-e9.ltxb", "given-up-e1.ltxb", "none"];
        let later = ["closed-e10.ltxb", "e10/0", "e90/0", "given-up-e11.ltxb"];
        let cells = [
            (facet(&["app"]), true),
            (facet(&["app", "below"]), true),
            (facet(&["apq"]), false),
            ("Shelf:a".to_string(), false),
        ];
        for (cell, _) in &cells {
            for name in gone.iter().chain(&later) {
                let key = format!("cells/{cell}/ltx/{name}");
                cloud.bucket.put(&key, vec![1]).await.unwrap();
            }
        }
        (cloud.ltx.delete_streams(&cells[0].0, 9, vec![]).await).unwrap();
        for (cell, deleted) in cells {
            let base = format!("cells/{cell}/ltx/");
            let mut left = BTreeSet::new();
            for meta in cloud.bucket.list(&base).await.unwrap() {
                left.insert(meta.location.as_ref().replace(&base, ""));
            }
            let mut expected = BTreeSet::from(later.map(String::from));
            if deleted {
                expected.insert("retired.json".into());
            } else {
                expected.extend(gone.map(String::from));
            }
            assert_eq!(left, expected, "{cell}");
        }
    });
}

/// One bit of a bundle is wrong, outside of the rows. That is a damaged copy of
/// its rows: with the follower everything comes back, and without it what is
/// missing is on record. The other bundles and cells come back either way.
#[test]
fn an_unreadable_bundle_holds_up_nothing() {
    crate::asyncrt::shared_test_runtime().block_on(async {
        let cloud = Cloud::new().await;
        let rows = cloud.confirmed("Shelf:a", 3).await;
        let all: Vec<_> = rows.iter().map(|row| (row.0, row.2.clone())).collect();
        cloud.ltx.discard("Shelf:a", 1);
        cloud
            .bundle("n0/gen1", "sound", "Shelf:0000", &all[1..2])
            .await;
        let (sound, _) = cloud
            .bucket
            .get("log/n0/gen1/bundle/sound.ltxb")
            .await
            .unwrap()
            .unwrap();
        let payload = all[1].1.len();
        // The name of the cell is not covered by any checksum.
        let name = payload + 2..payload + 2 + "Shelf:0000".len();
        let mut unreadable = 0;
        for at in (payload..sound.len()).filter(|at| !name.contains(at)) {
            for with_follower in [false, true] {
                let case = at * 2 + usize::from(with_follower);
                let (cell, neighbour) = (format!("Shelf:{case:04}"), format!("Shelf:n{case}"));
                let generation = format!("gen-{case}");
                let dead = format!("n0/{generation}");
                cloud
                    .lease("n0", &generation, Some(&cloud.record), -HOUR)
                    .await;
                cloud.bundle(&dead, "e1-1", &cell, &all[..1]).await;
                cloud.bundle(&dead, "e1-2", &cell, &all[1..2]).await;
                cloud.bundle(&dead, "e1-3", &cell, &all[2..]).await;
                cloud.bundle(&dead, "e1-4", &neighbour, &all).await;
                let key = format!("log/{dead}/bundle/e1-2.ltxb");
                let mut bytes = cloud.bucket.get(&key).await.unwrap().unwrap().0.to_vec();
                bytes[at] ^= 1;
                let readable = cello_ltx::bundle::decode_rows(&bytes).is_ok();
                cloud.bucket.put(&key, bytes).await.unwrap();
                cloud.follower.rows.lock().unwrap().clear();
                if with_follower {
                    cloud.entry(&cell, 2, &all[1].1);
                }
                let losses = cloud.loss_records().await.len();
                let done = cloud.manager.recover_as(&dead, Mode::Sweep).await;
                done.unwrap_or_else(|error| panic!("byte {at}: {error:#}"));
                assert_eq!(cloud.in_bucket(&neighbour).await, [1, 2, 3], "byte {at}");
                let back = cloud.in_bucket(&cell).await;
                let expected: &[u64] = if with_follower { &[1, 2, 3] } else { &[1] };
                assert_eq!(back, expected, "byte {at}");
                // One that still reads may name another cell or epoch, and what
                // is missing there is on record as well.
                if !with_follower || !readable {
                    assert!(cloud.loss_records().await.len() > losses, "byte {at}");
                }
                unreadable += usize::from(!readable);
            }
        }
        assert!(unreadable > 0);
    });
}

/// The bundles of a dead log do not fit into the memory at once. A row is
/// damaged in the first part and sound in a later one, or at the follower.
#[test]
fn a_damaged_row_waits_for_the_later_bundles() {
    crate::asyncrt::shared_test_runtime().block_on(async {
        for at_follower in [false, true] {
            let cloud = Cloud::new().await;
            cloud
                .manager
                .gather_window_bytes
                .store(1, Ordering::Relaxed);
            let rows = cloud.confirmed("Shelf:a", 4).await;
            let rows: Vec<_> = rows.iter().map(|row| (row.0, row.2.clone())).collect();
            cloud.ltx.discard("Shelf:a", 1);
            let dead = cloud.dead().await;
            let mut early = rows[..3].to_vec();
            early[1].1 = flipped(&early[1].1);
            cloud.bundle(dead, "e1-1", "Shelf:a", &early).await;
            if at_follower {
                cloud.entry("Shelf:a", 2, &rows[1].1);
                cloud.bundle(dead, "e1-2", "Shelf:a", &rows[3..]).await;
            } else {
                cloud.bundle(dead, "e1-2", "Shelf:a", &rows[1..2]).await;
                cloud.bundle(dead, "e1-3", "Shelf:a", &rows[3..]).await;
            }
            cloud.manager.recover_as(dead, Mode::Sweep).await.unwrap();
            assert_eq!(cloud.in_bucket("Shelf:a").await, [1, 2, 3, 4]);
            assert!(cloud.loss_records().await.is_empty());
        }
    });
}

/// Two copies of a row differ, and the row behind them is in a bundle that does
/// not fit into the memory with them. It is kept with the copies, not lost.
#[test]
fn a_dispute_waits_for_the_later_bundles() {
    crate::asyncrt::shared_test_runtime().block_on(async {
        let cloud = Cloud::new().await;
        (cloud.manager.gather_window_bytes).store(1, Ordering::Relaxed);
        let rows = cloud.confirmed("Shelf:a", 3).await;
        let other = cloud.confirmed("Shelf:b", 2).await;
        for cell in ["Shelf:a", "Shelf:b"] {
            cloud.ltx.discard(cell, 1);
        }
        let dead = cloud.dead().await;
        // The first row comes after both copies of the second one, or the first
        // of them would be uploaded before anybody saw the other.
        for (at, row) in [&rows[1], &other[1], &rows[0], &rows[2]].iter().enumerate() {
            let row = [(row.0, row.2.clone())];
            (cloud.bundle(dead, &format!("e1-{at}"), "Shelf:a", &row)).await;
        }
        cloud.manager.recover_as(dead, Mode::Sweep).await.unwrap();
        let disputed = cloud.ltx.disputed_cells().await.unwrap();
        assert_eq!(disputed["Shelf:a"].writes, 2);
        assert!(cloud.loss_records().await.is_empty());
    });
}

/// Another process uploaded rows of the dead log and deleted their bundle after
/// this one had looked. They are safe, and so is everything behind them.
#[test]
fn a_row_that_is_safe_by_now_does_not_count_as_lost() {
    crate::asyncrt::shared_test_runtime().block_on(async {
        let cloud = Cloud::new().await;
        let rows = cloud.confirmed("Shelf:a", 3).await;
        cloud.ltx.discard("Shelf:a", 1);
        assert_eq!(cloud.ltx.covered_txid("Shelf:a", 1, 3).await, 0);
        let dir = tempfile::tempdir().unwrap();
        let bucket = cloud.bucket.as_ref().clone();
        let elsewhere =
            crate::ltx_repl::Replication::start(bucket, dir.path(), None, "test".into(), None)
                .unwrap();
        let saved: Vec<_> = rows[..2].iter().map(|row| (row.0, row.2.clone())).collect();
        elsewhere
            .ltx()
            .upload_rows("Shelf:a", 1, &saved)
            .await
            .unwrap();
        cloud.entry("Shelf:a", 3, &rows[2].2);
        let dead = cloud.dead().await;
        cloud.manager.recover_as(dead, Mode::Sweep).await.unwrap();
        assert_eq!(cloud.in_bucket("Shelf:a").await, [1, 2, 3]);
        assert!(cloud.loss_records().await.is_empty());
    });
}

/// A write that only a bundle confirmed is as good as any other.
#[test]
fn a_reset_cell_knows_what_only_a_bundle_confirmed() {
    crate::asyncrt::shared_test_runtime().block_on(async {
        let cloud = Cloud::new().await;
        let _registered = cloud.ltx.register_durability(cloud.manager.clone());
        cloud.activate("Shelf:a", 1).await.unwrap();
        let (txid, path, bytes) = cloud.write("Shelf:a", 1, "hello", true);
        std::fs::remove_file(path).unwrap();
        cloud.ltx.discard("Shelf:a", 1);
        let opened = cloud.activate("Shelf:a", 2).await;
        opened.expect_err("nobody has its write");
        cloud
            .bundle("n0/gen1", "e1-1", "Shelf:a", &[(txid, bytes)])
            .await;
        cloud
            .activate("Shelf:a", 2)
            .await
            .expect("the bundle has it");
        assert_eq!(cloud.writes("Shelf:a", 2), 1);
    });
}

/// While the follower answers, a bundle takes over its row and it drops it.
/// Whoever looks at the bundles first finds the row in neither place.
#[test]
fn a_row_that_moves_into_a_bundle_meanwhile_is_found() {
    crate::asyncrt::shared_test_runtime().block_on(async {
        let cloud = Cloud::new().await;
        let _registered = cloud.ltx.register_durability(cloud.manager.clone());
        let (txid, path, bytes) = cloud.confirmed("Shelf:a", 1).await.remove(0);
        std::fs::remove_file(path).unwrap();
        cloud.ltx.discard("Shelf:a", 1);
        let (bucket, manager) = (cloud.bucket.clone(), cloud.manager.clone());
        *cloud.follower.meanwhile.lock().unwrap() = Some(Box::pin(async move {
            let entry = cello_ltx::bundle::BundleEntry {
                cell: "Shelf:a".into(),
                cell_epoch: 1,
                txid,
                bytes,
            };
            let body = cello_ltx::bundle::encode(&[entry]).unwrap();
            let rows = cello_ltx::bundle::decode_rows(&body).unwrap();
            let key = "log/n0/gen1/bundle/e1-1.ltxb";
            bucket.put(key, body).await.unwrap();
            manager
                .bundle_index
                .lock()
                .unwrap()
                .insert(key.into(), rows);
        }));
        cloud
            .activate("Shelf:a", 2)
            .await
            .expect("the bundle has it");
        assert_eq!(cloud.writes("Shelf:a", 2), 1);
    });
}

/// Many running cells have a damaged row, some of them only a bundle can help,
/// and one nobody. Each gets its own row back, and the follower is asked once
/// for all of them, less and less often for the last one.
#[test]
fn running_cells_get_their_rows_back_from_followers_and_bundles() {
    crate::asyncrt::shared_test_runtime().block_on(async {
        let cloud = Cloud::new().await;
        let _registered = cloud.ltx.register_durability(cloud.manager.clone());
        let mut damaged = Vec::new();
        for n in 0..12 {
            let cell = format!("Shelf:{n}");
            let rows = cloud.confirmed(&cell, 3).await;
            let rows_of_all: Vec<_> = rows.iter().map(|row| (row.0, row.2.clone())).collect();
            match n {
                0 => {}
                1..6 => {
                    cloud
                        .bundle("n0/gen1", &format!("e1-{n}"), &cell, &rows_of_all)
                        .await
                }
                _ => rows
                    .iter()
                    .for_each(|row| cloud.entry(&cell, row.0, &row.2)),
            }
            std::fs::write(&rows[1].1, flipped(&rows[1].2)).unwrap();
            damaged.push((cell, rows));
        }
        let started = mono_ms();
        let mut open: Vec<_> = (1..12).collect();
        while !open.is_empty() || mono_ms() - started < 16_000 {
            assert!(
                mono_ms() - started < 30_000,
                "they stand for good: {open:?}"
            );
            for (cell, _) in &damaged {
                let _ = cloud.ltx.sync_wait(cell, 1, Duration::from_secs(5)).await;
            }
            let mut left = Vec::new();
            for n in open {
                let saved = cloud.in_bucket(&damaged[n].0).await;
                if saved != [1, 2, 3] {
                    left.push(n);
                }
            }
            open = left;
            crate::asyncrt::sleep(Duration::from_millis(100)).await;
        }
        for (_, rows) in &damaged[1..] {
            assert_eq!(std::fs::read(&rows[1].1).unwrap(), rows[1].2);
        }
        // After 1, 2, 4 and 8 seconds.
        let asked = cloud.follower.asked.load(Ordering::SeqCst);
        assert!((3..=6).contains(&asked), "{asked} questions in 16 s");
    });
}

/// A facet is reset and nobody calls it again. Its object must not move before
/// the bucket has the facet's tail: the next owner sees nothing else.
#[test]
fn an_object_does_not_move_without_the_tails_of_its_facets() {
    crate::asyncrt::shared_test_runtime().block_on(async {
        let cloud = Cloud::new().await;
        let _registered = cloud.ltx.register_durability(cloud.manager.clone());
        let facet = crate::engine_api::facet_cell("Shelf:a", &["app".into(), "below".into()]);
        cloud.activate(&facet, 1).await.unwrap();
        cloud.write(&facet, 1, "one", false);
        cloud.saved(&facet, 1).await;
        let (txid, path, bytes) = cloud.write(&facet, 1, "two", false);
        std::fs::remove_file(path).unwrap();
        cloud.ltx.discard(&facet, 1);
        // Another object, and one whose name begins the same way.
        for other in ["Shelf:b", "Shelf:ab"] {
            cloud
                .manager
                .before_release(other)
                .await
                .expect("nothing holds it");
        }
        // The way the core takes, down to the record of the owner.
        let bucket = cloud.bucket.as_ref().clone();
        let store = Arc::new(crate::ownership_store::BucketOwnership::new(
            bucket.clone(),
            bucket,
            "n0".into(),
            "test-probe-key".into(),
        ));
        let guard = cello_logic::CasGuard::Absent;
        store.cas_owner("Shelf:a", guard, 1).await.unwrap();
        let release = || async {
            let node_log = Some(cloud.manager.clone());
            let ownership = crate::actor::Ownership::Bucket(store.clone());
            let released = ownership.release(node_log, "Shelf:a", 1).await;
            let owner = store.read_owner("Shelf:a").await.unwrap().unwrap().node;
            (released.is_ok(), owner)
        };
        let kept = release().await;
        assert_eq!(
            kept,
            (false, Some("n0".into())),
            "a write of its facet is missing"
        );
        assert_eq!(cloud.in_bucket(&facet).await, [1]);
        cloud.entry(&facet, txid, &bytes);
        assert_eq!(release().await, (true, None));
        assert_eq!(cloud.in_bucket(&facet).await, [1, 2]);
    });
}

/// What this disk still has of a write goes only after its log came back
/// without a loss.
#[test]
fn a_restart_keeps_its_own_rows_until_nothing_is_missing() {
    crate::asyncrt::shared_test_runtime().block_on(async {
        for sound in [true, false] {
            let cloud = Cloud::new().await;
            for (txid, _, bytes) in &cloud.confirmed("Shelf:a", 2).await {
                let bytes = if sound { bytes.clone() } else { flipped(bytes) };
                cloud.entry("Shelf:a", *txid, &bytes);
            }
            cloud.ltx.discard("Shelf:a", 1);
            let kept = cloud.database("Shelf:a", 1).with_file_name("undrained");
            let count = || std::fs::read_dir(&kept).map_or(0, Iterator::count);
            assert_eq!(count(), 2);
            cloud.dead().await;

            // The next process on this disk.
            let bucket = cloud.bucket.as_ref().clone();
            let next = crate::ltx_repl::Replication::start(
                bucket,
                &cloud.watch,
                None,
                "test".into(),
                None,
            )
            .unwrap();
            assert_eq!(count(), 2, "before anybody knows whether they are needed");
            let manager = NodeLogManager::new_with_log_transport(
                "n0/gen2",
                cloud.bucket.clone(),
                Arc::new(OwnLog {
                    ownership: cloud.manager.ownership.clone(),
                    nudge: Box::new(|| {}),
                    write_lock: tokio::sync::Mutex::new(()),
                }),
                next.ltx(),
                cloud.follower.clone(),
                cello_logic::log_evict::EvictionPolicy::default(),
            );
            manager.recover_self().await.expect("the log is recovered");
            assert_eq!(count(), if sound { 0 } else { 2 });
        }
    });
}

/// A recovery that fails is said, and no longer once it worked.
#[test]
fn a_recovery_that_fails_is_reported() {
    crate::asyncrt::shared_test_runtime().block_on(async {
        let cloud = Cloud::new().await;
        let (txid, _, bytes) = cloud.confirmed("Shelf:a", 1).await.remove(0);
        cloud.ltx.discard("Shelf:a", 1);
        let dead = cloud.dead().await;
        cloud
            .bundle(dead, "e1-1", "Shelf:a", &[(txid, bytes)])
            .await;
        cloud
            .bucket
            .put(&lease_key("n0"), b"?".to_vec())
            .await
            .unwrap();
        cloud
            .manager
            .recover_as(dead, Mode::Sweep)
            .await
            .expect_err("it fails");
        cloud.dead().await;
        let failing = cloud.manager.recovery_report().await.unwrap().failing;
        assert_eq!(
            failing.keys().collect::<Vec<_>>(),
            ["n0:8081"],
            "{failing:?}"
        );
        cloud.manager.recover_as(dead, Mode::Sweep).await.unwrap();
        let report = cloud.manager.recovery_report().await.unwrap();
        assert!(report.failing.is_empty());
    });
}

/// Only a write of the object above says that a facet was deleted and that the
/// next one of its name is another. Before that write is safe, nothing of the
/// old one goes, and the new one cannot confirm anything: a crash would find
/// the old name, and nothing behind it, or not the new one.
#[test]
fn a_deleted_facet_goes_after_the_write_that_deletes_it() {
    crate::asyncrt::shared_test_runtime().block_on(async {
        let cloud = Cloud::new().await;
        let facets = crate::runtime::facet_streams::FacetStreams::default();
        let spec = cello_logic::RestoreSpec {
            epoch: 1,
            fresh: true,
            took_over: false,
            resume_local: false,
            prior: None,
        };
        cloud.activate("Shelf:a", 1).await.unwrap();
        facets.register("Shelf:a", &spec);
        let (old, new) = (["app".to_string()], ["app\0id".to_string()]);
        let open = |names| {
            let path = |cell: &str, epoch| cloud.database(cell, epoch);
            facets.open(Some(&cloud._replication), path, "Shelf:a", 1, names)
        };
        let delete = || {
            let local = |cell: &str| cloud.watch.join(cell);
            facets.delete(Some(&cloud._replication), local, "Shelf:a", 1, &old)
        };
        let stream = crate::engine_api::facet_cell("Shelf:a", &old);
        open(&old).await.unwrap();
        cloud.write(&stream, 1, "old", false);
        cloud.saved(&stream, 1).await;

        let (_, path, bytes) = cloud.write("Shelf:a", 1, "deleted", false);
        std::fs::write(&path, flipped(&bytes)).unwrap();
        let limit = Duration::from_secs(1);
        let opened = crate::asyncrt::timeout(limit, open(&new)).await;
        assert!(!opened.is_ok_and(|opened| opened.is_ok()));
        let deleted = crate::asyncrt::timeout(limit, delete()).await;
        assert!(!deleted.is_ok_and(|deleted| deleted.is_ok()));
        assert_eq!(cloud.in_bucket(&stream).await, [1]);

        std::fs::write(&path, bytes).unwrap();
        open(&new).await.expect("the object above is safe");
        delete().await.expect("the object above is safe");
        assert!(cloud.in_bucket(&stream).await.is_empty());
    });
}
