// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
//! Random damage against the reader that serves one page at a time
//! (`cello_ltx::paged`). It never sees the whole object, so the checksum over
//! the file does not protect it. cello ships with `panic = "abort"`: a panic
//! here ends the whole node, not one activation.

use cello_ltx::compactor::Compactor;
use cello_ltx::ltx::{
    decode_file, decode_file_pages, encode_file, encode_file_v0_5_2, FileInfo, Header, HEADER_SIZE,
};
use cello_ltx::paged::{build_page_map, PageSource, RangeReader};
use cello_ltx::{Db, ReplicaClient, Result, CHECKSUM_FLAG, TXID};
use proptest::prelude::*;
use std::collections::BTreeMap;
use std::sync::Arc;

const PAGE: usize = 512;

/// A chain of objects in memory, by their first transaction.
#[derive(Clone, Debug)]
struct Chain(Arc<BTreeMap<u64, Vec<u8>>>);

impl Chain {
    fn bytes(&self, first: TXID, offset: u64, len: u64) -> Vec<u8> {
        let all = &self.0[&first.0];
        let start = usize::try_from(offset).unwrap_or(usize::MAX).min(all.len());
        let len = usize::try_from(len).unwrap_or(usize::MAX);
        all[start..start.saturating_add(len).min(all.len())].to_vec()
    }

    fn plan(&self) -> Vec<FileInfo> {
        let info = |(txid, bytes): (&u64, &Vec<u8>)| FileInfo {
            level: 0,
            min_txid: TXID(*txid),
            max_txid: TXID(*txid),
            pre_apply_checksum: 0,
            post_apply_checksum: 0,
            size: bytes.len() as i64,
            created_at: None,
        };
        self.0.iter().map(info).collect()
    }

    /// Reads pages `1..=commit` one by one, in the order a cell asks for them.
    fn read(&self, commit: u32) -> Result<Vec<Option<Vec<u8>>>> {
        let map = block_on(build_page_map(self, &self.plan()))?;
        let source = PageSource::new(map, Box::new(self.clone()));
        Ok((1..=commit)
            .map(|pgno| source.read_page_blocking(pgno).ok().flatten())
            .collect())
    }
}

fn block_on<T>(work: impl std::future::Future<Output = T>) -> T {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(work)
}

#[async_trait::async_trait]
impl ReplicaClient for Chain {
    async fn ltx_files(&self, _: i32, _: TXID) -> Result<Vec<FileInfo>> {
        Ok(self.plan())
    }
    async fn open_ltx_file(&self, _: i32, first: TXID, _: TXID) -> Result<Vec<u8>> {
        Ok(self.0[&first.0].clone())
    }
    async fn write_ltx_file(&self, _: i32, _: TXID, _: TXID, _: &[u8]) -> Result<FileInfo> {
        unreachable!("a reader writes nothing")
    }
    async fn delete_ltx_files(&self, _: &[FileInfo]) -> Result<()> {
        unreachable!("a reader deletes nothing")
    }
    async fn delete_all(&self) -> Result<()> {
        unreachable!("a reader deletes nothing")
    }
}

impl RangeReader for Chain {
    fn read_range(&self, info: &FileInfo, offset: u64, len: u64) -> Result<Vec<u8>> {
        Ok(self.bytes(info.min_txid, offset, len))
    }
}

fn page() -> impl Strategy<Value = Vec<u8>> {
    prop_oneof![
        prop::collection::vec(any::<u8>(), PAGE),
        prop::collection::vec(any::<u8>(), 1..40)
            .prop_map(|pattern| { pattern.iter().copied().cycle().take(PAGE).collect() }),
    ]
}

/// A snapshot of `2..9` pages and up to three steps that change some of them.
/// `sized`: the newer page encoding, which has no checksum per page.
fn chain(sized: bool) -> impl Strategy<Value = (Chain, Vec<Vec<u8>>)> {
    let step = prop::collection::btree_map(1_u32..9, page(), 1..5);
    (
        prop::collection::vec(page(), 2..9),
        prop::collection::vec(step, 0..4),
    )
        .prop_map(move |(mut database, steps)| {
            let commit = database.len() as u32;
            let snapshot = (1..).zip(database.iter().cloned()).collect::<Vec<_>>();
            let mut objects = BTreeMap::new();
            for (n, pages) in std::iter::once(snapshot)
                .chain(steps.into_iter().map(|step| step.into_iter().collect()))
                .enumerate()
            {
                let pages: Vec<(u32, Vec<u8>)> =
                    pages.into_iter().filter(|(p, _)| *p <= commit).collect();
                for (pgno, data) in &pages {
                    database[*pgno as usize - 1] = data.clone();
                }
                let txid = TXID(n as u64 + 1);
                let header = Header {
                    version: 3,
                    flags: cello_ltx::ltx::HEADER_FLAG_NO_CHECKSUM,
                    page_size: PAGE as u32,
                    commit,
                    min_txid: txid,
                    max_txid: txid,
                    ..Header::default()
                };
                let encode = if sized {
                    encode_file_v0_5_2
                } else {
                    encode_file
                };
                objects.insert(txid.0, encode(&header, &pages, 0).unwrap());
            }
            (Chain(Arc::new(objects)), database)
        })
}

/// What cello itself writes: every sync of a database, its snapshot, and a
/// compaction whose first half was still written in the newer page encoding.
fn written() -> Vec<(Chain, Vec<Vec<u8>>)> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("db.sqlite");
    let app = rusqlite::Connection::open(&path).unwrap();
    app.execute_batch(&format!(
        "PRAGMA page_size = {PAGE}; CREATE TABLE t (id INTEGER PRIMARY KEY, v TEXT)"
    ))
    .unwrap();
    let mut db = Db::open(&path).unwrap();
    let mut objects = BTreeMap::new();
    for step in 1..=4_u64 {
        app.execute(
            "INSERT OR REPLACE INTO t VALUES (1, ?1), (?2 + 1, hex(randomblob(90)))",
            rusqlite::params![format!("step {step} ").repeat(20), step as i64],
        )
        .unwrap();
        db.sync().unwrap();
        let object = db.read_ltx_file(0, TXID(step), TXID(step)).unwrap();
        objects.insert(step, object);
    }
    let mut snapshot = Vec::new();
    db.snapshot_to_writer(&mut snapshot).unwrap();
    drop((app, db));

    let inputs = objects.iter().map(|(txid, bytes)| {
        let header = decode_file(bytes).unwrap().header;
        let pages = decode_file_pages(bytes).unwrap();
        match txid {
            ..=2 => encode_file_v0_5_2(&header, &pages, 0).unwrap(),
            _ => bytes.clone(),
        }
    });
    let inputs: Vec<_> = inputs.map(std::io::Cursor::new).collect();
    let mut compactor = Compactor::new(Vec::new(), inputs);
    compactor.header_flags = cello_ltx::ltx::HEADER_FLAG_NO_CHECKSUM;
    compactor.compact().unwrap();

    let pages = decode_file_pages(&snapshot).unwrap();
    let database: Vec<_> = pages.into_iter().map(|(_, data)| data).collect();
    let one = |bytes| BTreeMap::from([(1, bytes)]);
    [objects, one(snapshot), one(compactor.into_writer())]
        .map(|objects| (Chain(Arc::new(objects)), database.clone()))
        .to_vec()
}

/// Where an object's page index starts, and its page numbers if it still
/// describes frames that follow each other in page order. `None` otherwise.
fn index(bytes: &[u8]) -> (usize, Option<Vec<u64>>) {
    let end = bytes.len() - 24;
    let len = u64::from_be_bytes(bytes[end..end + 8].try_into().unwrap());
    let Some(start) = end.checked_sub(usize::try_from(len).unwrap_or(usize::MAX)) else {
        return (end, None);
    };
    let mut numbers = Vec::new();
    let mut open = 0_u128;
    let mut shift = 0;
    for byte in &bytes[start..end] {
        open |= u128::from(byte & 0x7f) << shift;
        shift += 7;
        if byte & 0x80 == 0 {
            numbers.push(open as u64);
            (open, shift) = (0, 0);
        } else if shift > 63 {
            return (start, None);
        }
    }
    let mut next = HEADER_SIZE as u64;
    let mut pages = Vec::new();
    let (entries, rest) = numbers.as_chunks::<3>();
    for [pgno, offset, size] in entries {
        if *offset != next || pages.last().map_or(0, |last| *last) >= *pgno {
            return (start, None);
        }
        next += size;
        pages.push(*pgno);
    }
    let whole = rest == [0] && next + 6 == start as u64;
    (start, whole.then_some(pages))
}

/// Which object, where in it, and what happens to the byte there.
type Damage = (prop::sample::Index, prop::sample::Index, u8);

fn damage(chain: &Chain, (object, at, change): &Damage) -> (Chain, usize, usize) {
    let mut objects = (*chain.0).clone();
    let object = object.index(objects.len());
    let bytes = objects.values_mut().nth(object).unwrap();
    let at = at.index(bytes.len());
    bytes[at] ^= change;
    (Chain(Arc::new(objects)), object, at)
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: std::env::var("PROPTEST_CASES").ok().and_then(|n| n.parse().ok()).unwrap_or(1_024),
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn an_intact_chain_reads_back((chain, database) in any::<bool>().prop_flat_map(chain)) {
        let read = chain.read(database.len() as u32).unwrap();
        let expected: Vec<_> = database.into_iter().map(Some).collect();
        prop_assert_eq!(read, expected);
    }

    /// The page encoding cello writes ends each page with a checksum. Whatever
    /// byte is damaged, a page is right or refused. One damage remains: a later
    /// object's index names a wrong page and is still in order, which hides
    /// that the object replaced the right one. Only a checksum of the index
    /// would show it.
    #[test]
    fn a_damaged_page_is_refused(
        (chain, database) in prop_oneof![chain(false), prop::sample::select(written())],
        hit in (any::<prop::sample::Index>(), any::<prop::sample::Index>(), 1_u8..),
    ) {
        let (damaged, object, _) = damage(&chain, &hit);
        let bytes = |chain: &Chain| chain.0[&(object as u64 + 1)].clone();
        let (_, before) = index(&bytes(&chain));
        let (_, after) = index(&bytes(&damaged));
        prop_assert!(before.is_some());
        let Ok(read) = damaged.read(database.len() as u32) else { return Ok(()) };
        prop_assert!(after.is_some(), "a page index with a gap was used");
        let hidden: Vec<u64> = before.unwrap().into_iter().filter(|p| !after.as_ref().unwrap().contains(p)).collect();
        for (pgno, (read, expected)) in (1..).zip(read.iter().zip(&database)) {
            let right = read.as_ref().is_none_or(|read| read == expected);
            prop_assert!(right || (object > 0 && hidden.contains(&pgno)), "page {pgno} of object {object}");
        }
    }

    /// A commit that is too small would cut pages off the end of the database.
    #[test]
    fn a_commit_below_the_pages_of_the_newest_object_is_refused(
        (chain, database) in any::<bool>().prop_flat_map(chain),
        commit in 1_u32..9,
    ) {
        let first = Chain(Arc::new(chain.0.iter().take(1).map(|(txid, bytes)| {
            let mut bytes = bytes.clone();
            bytes[12..16].copy_from_slice(&commit.to_be_bytes());
            (*txid, bytes)
        }).collect()));
        prop_assert_eq!(first.read(1).is_err(), commit < database.len() as u32);
    }

    /// Any bytes at all: an answer or an error, never a panic. One damaged
    /// byte, one arbitrary field, or an object cut short.
    #[test]
    fn no_damage_ends_the_process(
        (chain, database) in any::<bool>().prop_flat_map(chain),
        hit in (any::<prop::sample::Index>(), any::<prop::sample::Index>(), 1_u8..),
        field in prop::option::of((0_usize..HEADER_SIZE, any::<bool>(), prop::sample::select(vec![0_u32, 1, 0x7fff_ffff, u32::MAX]))),
        cut in prop::option::of(any::<prop::sample::Index>()),
    ) {
        let (Chain(mut objects), object, _) = damage(&chain, &hit);
        let bytes = Arc::make_mut(&mut objects).values_mut().nth(object).unwrap();
        if let Some((at, from_end, value)) = field {
            let at = if from_end { bytes.len().saturating_sub(at + 4) } else { at };
            if let Some(field) = bytes.get_mut(at..at + 4) {
                field.copy_from_slice(&value.to_be_bytes());
            }
        }
        if let Some(cut) = cut {
            bytes.truncate(cut.index(bytes.len()));
        }
        let _ = Chain(objects).read(database.len() as u32 + 1);
    }
}

#[test]
fn what_cello_writes_reads_back() {
    for (chain, database) in written() {
        let read = chain.read(database.len() as u32).unwrap();
        assert!(read.into_iter().map(Option::unwrap).eq(database));
    }
}

#[test]
fn a_page_size_of_zero_is_an_error() {
    let pages = [(1_u32, vec![7_u8; PAGE])];
    let header = Header {
        version: 3,
        page_size: PAGE as u32,
        commit: 1,
        min_txid: TXID(1),
        max_txid: TXID(1),
        ..Header::default()
    };
    let sum = CHECKSUM_FLAG | cello_ltx::ltx::checksum_page(1, &pages[0].1);
    let mut bytes = encode_file_v0_5_2(&header, &pages, sum).unwrap();
    let read = |bytes: &[u8]| Chain(Arc::new(BTreeMap::from([(1, bytes.to_vec())]))).read(1);
    assert_eq!(read(&bytes).unwrap(), [Some(pages[0].1.clone())]);
    bytes[8..12].fill(0);
    assert!(read(&bytes).is_err());
}
