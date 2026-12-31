// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
// Modified by Ryuz Corp (Cello): a copy with one wrong bit is noticed.
// Copyright 2026 Deno Land Inc. Apache-2.0 license.

use cello_ltx::ltx::{
    check_file, decode_file_pages, encode_file, encode_file_v0_5_2, Header,
    HEADER_FLAG_NO_CHECKSUM, VERSION,
};
use cello_ltx::TXID;

/// One flipped bit that changes anything, or a missing end: that is no copy.
/// Where LZ4 has bits that mean nothing, the content and its checksum stay.
#[test]
fn check_file_notices_every_change_of_the_content() {
    let header = Header {
        version: VERSION,
        flags: HEADER_FLAG_NO_CHECKSUM,
        page_size: 512,
        commit: 2,
        min_txid: TXID(5),
        max_txid: TXID(5),
        wal_offset: 32,
        wal_size: 1072,
        ..Header::default()
    };
    let pages = [
        (1, vec![7; 512]),
        (2, (0..512).map(|at| at as u8).collect()),
    ];
    for bytes in [
        encode_file(&header, &pages, Default::default()).unwrap(),
        encode_file_v0_5_2(&header, &pages, Default::default()).unwrap(),
    ] {
        let checksum = check_file(&bytes, TXID(5), TXID(5)).unwrap();
        assert!(check_file(&bytes, TXID(5), TXID(6)).is_err());
        assert!(check_file(&bytes, TXID(4), TXID(5)).is_err());
        for bit in 0..bytes.len() * 8 {
            let mut damaged = bytes.clone();
            damaged[bit / 8] ^= 1 << (bit % 8);
            if let Ok(sum) = check_file(&damaged, TXID(5), TXID(5)) {
                assert_eq!(sum, checksum, "bit {bit}");
                assert_eq!(decode_file_pages(&damaged).unwrap(), pages, "bit {bit}");
            }
        }
        for end in 0..bytes.len() {
            assert!(check_file(&bytes[..end], TXID(5), TXID(5)).is_err());
        }
    }
}
