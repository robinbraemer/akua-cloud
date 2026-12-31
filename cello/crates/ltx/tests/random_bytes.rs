// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
//! Random bytes against everything here that reads bytes from a disk or a
//! bucket. cello ships with `panic = "abort"`, so a panic on a damaged file
//! ends the whole node and every cell on it, not one activation.

use cello_ltx::bundle::{self, BundleEntry};
use cello_ltx::ltx::{
    checksum_page, decode_database_image, decode_file, decode_file_pages, encode_file,
    encode_file_v0_5_2, parse_filename, Header, PageHeader, Trailer,
};
use cello_ltx::{CHECKSUM_FLAG, TXID};
use proptest::prelude::*;

type Pages = Vec<(u32, Vec<u8>)>;

#[derive(Clone, Debug)]
struct File {
    header: Header,
    pages: Pages,
    post_apply: u64,
    bytes: Vec<u8>,
}

/// Page contents an LZ4 encoder treats differently: noise, one repeated byte,
/// and a short pattern.
fn page(size: usize) -> impl Strategy<Value = Vec<u8>> {
    prop_oneof![
        prop::collection::vec(any::<u8>(), size),
        any::<u8>().prop_map(move |byte| vec![byte; size]),
        prop::collection::vec(any::<u8>(), 1..40).prop_map(move |pattern| pattern
            .iter()
            .copied()
            .cycle()
            .take(size)
            .collect()),
    ]
}

/// A valid file: a snapshot with every page, or a step with some of them.
fn file() -> impl Strategy<Value = File> {
    let size = prop::sample::select(vec![512_u32, 1024, 4096]);
    (size, any::<bool>(), any::<bool>(), 1_usize..6)
        .prop_flat_map(|(size, snapshot, sized_blocks, count)| {
            (
                Just((size, snapshot, sized_blocks)),
                prop::collection::vec((page(size as usize), 1_u32..5), count),
                (2_u64..1 << 40, 0_u64..1000, any::<i64>(), any::<u64>()),
                (any::<u64>(), any::<u64>()),
            )
        })
        .prop_map(|((size, snapshot, sized_blocks), contents, ids, sums)| {
            let (min, more, timestamp, node_id) = ids;
            let mut pages = Pages::new();
            for (data, gap) in contents {
                let last = pages.last().map_or(0, |(pgno, _)| *pgno);
                pages.push((last + if snapshot { 1 } else { gap }, data));
            }
            let min = if snapshot { 1 } else { min };
            let header = Header {
                version: 3,
                page_size: size,
                commit: pages.last().unwrap().0,
                min_txid: TXID(min),
                max_txid: TXID(min + more),
                timestamp,
                pre_apply_checksum: if snapshot { 0 } else { CHECKSUM_FLAG | sums.0 },
                node_id,
                ..Header::default()
            };
            let post_apply = if snapshot {
                pages.iter().fold(CHECKSUM_FLAG, |sum, (pgno, data)| {
                    CHECKSUM_FLAG | (sum ^ checksum_page(*pgno, data))
                })
            } else {
                CHECKSUM_FLAG | sums.1
            };
            let encode = if sized_blocks {
                encode_file_v0_5_2
            } else {
                encode_file
            };
            let bytes = encode(&header, &pages, post_apply).unwrap();
            File {
                header,
                pages,
                post_apply,
                bytes,
            }
        })
}

/// Name, epoch, transaction and bytes of each segment in a bundle.
type Segments = Vec<(String, u64, u64, Vec<u8>)>;

fn segments() -> impl Strategy<Value = Segments> {
    let segment = (
        "[a-zA-Z0-9/_.äß-]{0,40}",
        any::<u64>(),
        any::<u64>(),
        prop::collection::vec(any::<u8>(), 0..200),
    );
    prop::collection::vec(segment, 0..8)
}

fn bundled(segments: &Segments) -> Vec<u8> {
    let entry = |(cell, cell_epoch, txid, bytes): &(String, u64, u64, Vec<u8>)| BundleEntry {
        cell: cell.clone(),
        cell_epoch: *cell_epoch,
        txid: *txid,
        bytes: bytes.clone(),
    };
    bundle::encode(&segments.iter().map(entry).collect::<Vec<_>>()).unwrap()
}

/// Read `bytes` every way there is. Nothing may panic, and a row that is
/// accepted lies inside the object.
fn read_everything(bytes: &[u8]) {
    let _ = Header::parse(bytes).and_then(|header| header.validate());
    let _ = PageHeader::parse(bytes).and_then(|page| page.validate());
    let _ = Trailer::parse(bytes);
    let _ = decode_file(bytes);
    let _ = decode_file_pages(bytes);
    let _ = decode_database_image(bytes);
    for row in bundle::decode_rows(bytes).unwrap_or_default() {
        if let Ok(slice) = bundle::slice(bytes, &row) {
            assert_eq!(slice.len() as u64, row.len);
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: std::env::var("PROPTEST_CASES").ok().and_then(|n| n.parse().ok()).unwrap_or(512),
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn a_file_comes_back_as_it_was_written(file in file()) {
        let decoded = decode_file(&file.bytes).unwrap();
        prop_assert_eq!(decoded.header, file.header);
        prop_assert_eq!(decoded.trailer.post_apply_checksum, file.post_apply);
        prop_assert_eq!(&decode_file_pages(&file.bytes).unwrap(), &file.pages);
        let image = decode_database_image(&file.bytes);
        if file.header.is_snapshot() {
            let whole: Vec<u8> = file.pages.iter().flat_map(|(_, data)| data.clone()).collect();
            prop_assert_eq!(image.unwrap(), whole);
        } else {
            prop_assert!(image.is_err());
        }
    }

    #[test]
    fn a_file_cut_short_or_made_longer_is_refused(file in file(), at in any::<prop::sample::Index>(), more in prop::collection::vec(any::<u8>(), 1..40)) {
        let short = &file.bytes[..at.index(file.bytes.len())];
        read_everything(short);
        prop_assert!(decode_file(short).is_err());
        let long = [&file.bytes[..], &more].concat();
        read_everything(&long);
        prop_assert!(decode_file(&long).is_err());
    }

    /// The checksum covers the pages, not their compressed form, so a changed
    /// bit is refused or changed nothing.
    #[test]
    fn a_file_with_changed_bytes_is_refused_or_reads_the_same(file in file(), changes in prop::collection::vec((any::<prop::sample::Index>(), 1_u8..), 1..4)) {
        let mut bytes = file.bytes.clone();
        for (at, change) in changes {
            let at = at.index(bytes.len());
            bytes[at] ^= change;
        }
        read_everything(&bytes);
        if let Ok(pages) = decode_file_pages(&bytes) {
            prop_assert_eq!(pages, file.pages);
            prop_assert_eq!(decode_file(&bytes).unwrap().header, file.header);
        }
    }

    #[test]
    fn a_bundle_comes_back_as_it_was_written(segments in segments()) {
        let bytes = bundled(&segments);
        let rows = bundle::decode_rows(&bytes).unwrap();
        prop_assert_eq!(rows.len(), segments.len());
        for (row, (cell, epoch, txid, segment)) in rows.iter().zip(&segments) {
            prop_assert_eq!((&row.cell, row.cell_epoch, row.txid), (cell, *epoch, *txid));
            prop_assert_eq!(bundle::slice(&bytes, row).unwrap(), &segment[..]);
        }
    }

    /// A sound segment under a wrong name, epoch or transaction would become
    /// part of another cell. So whatever single bit flips, the directory is
    /// refused or reads the same.
    #[test]
    fn a_bundle_with_any_flipped_bit_names_no_other_cell(segments in segments()) {
        let bytes = bundled(&segments);
        let rows = bundle::decode_rows(&bytes).unwrap();
        for bit in 0..bytes.len() * 8 {
            let mut flipped = bytes.clone();
            flipped[bit / 8] ^= 1 << (bit % 8);
            if let Ok(read) = bundle::decode_rows(&flipped) {
                prop_assert_eq!(&read, &rows, "bit {}", bit);
            }
        }
    }

    #[test]
    fn a_damaged_bundle_never_panics(segments in segments(), cut in any::<prop::sample::Index>(), at in any::<prop::sample::Index>(), change in 1_u8..) {
        let mut bytes = bundled(&segments);
        read_everything(&bytes[..cut.index(bytes.len())]);
        let at = at.index(bytes.len());
        bytes[at] ^= change;
        read_everything(&bytes);
    }

    #[test]
    fn random_bytes_never_panic(bytes in prop::collection::vec(any::<u8>(), 0..400), kind in 0..4, flags in 0_u16..2) {
        // Behind the right checksum and magic, a valid header and a page header the bytes
        // reach the readers that plain noise never gets to.
        let header = Header { version: 3, page_size: 512, commit: 3, min_txid: TXID(1), max_txid: TXID(1), ..Header::default() };
        let page = PageHeader { pgno: 1, flags };
        let bytes = match kind {
            0 => bytes,
            1 => {
                let footer = &bytes[bytes.len() / 2..];
                let sum = crc_fast::checksum(crc_fast::CrcAlgorithm::Crc64Xz, footer);
                [&bytes[..], &sum.to_le_bytes(), &(footer.len() as u32).to_le_bytes(), b"CLB2"].concat()
            }
            2 => [&header.marshal()[..], &bytes].concat(),
            _ => [&header.marshal()[..], &page.marshal(), &bytes].concat(),
        };
        read_everything(&bytes);
    }

    #[test]
    fn a_filename_never_panics(name in ".{0,60}", hex in "[0-9a-fA-F]{0,20}-[0-9a-fA-F]{0,20}(\\.ltx)?") {
        let _ = parse_filename(&name);
        let _ = parse_filename(&hex);
    }
}
