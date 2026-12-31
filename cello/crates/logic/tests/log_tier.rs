// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
// Modified by Ryuz Corp (Cello): random tests of the log tier's decisions.
// Copyright 2026 Deno Land Inc. Apache-2.0 license.

use cello_logic::log_tier::TailRows;
use proptest::prelude::*;
use std::collections::BTreeSet;

/// What a copy of a row holds: damaged, the row, or other content that is sound
/// as well.
type Copy = (u64, Option<char>);

fn offer(tail: &mut TailRows<char>, (txid, copy): Copy) {
    tail.offer(txid, copy.map(|copy| (copy.into(), copy)));
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: std::env::var("PROPTEST_CASES").ok().and_then(|n| n.parse().ok()).unwrap_or(20_000),
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    /// Copies turn up in any order and at two places. Nobody may miss an
    /// acknowledged row afterwards, only a row with exactly one content is
    /// uploaded and none behind a gap, and a cell of which every acknowledged
    /// row is certain must not wait. Two sound copies that differ are kept
    /// both, whatever turned up in between.
    #[test]
    fn a_tail_is_complete_exactly_if_every_acknowledged_row_is_certain(
        covered in prop_oneof![0..8_u64, Just(u64::MAX)],
        acked in 0..12_u64,
        copies in prop::collection::vec(
            (0..14_u64, prop::option::weighted(0.8, prop_oneof![15 => Just('a'), 1 => Just('b')])),
            0..50,
        ),
        elsewhere in 0..50_usize,
    ) {
        let copies: Vec<Copy> = copies;
        let (mut tail, mut other) = (TailRows::default(), TailRows::default());
        for (at, copy) in copies.iter().enumerate() {
            offer(if at < elsewhere { &mut tail } else { &mut other }, *copy);
        }
        tail.absorb(other);
        let contents = |row: u64| -> BTreeSet<char> {
            copies.iter().filter(|(txid, _)| *txid == row).filter_map(|(_, copy)| *copy).collect()
        };
        let seen: BTreeSet<u64> = copies.iter().map(|(txid, _)| *txid).collect();
        let certain: BTreeSet<u64> = seen.iter().copied().filter(|row| contents(*row).len() == 1).collect();
        prop_assert_eq!(tail.damaged(), seen.iter().any(|row| contents(*row).is_empty()));
        prop_assert_eq!(tail.last(), seen.last().copied());
        for row in 0..14 {
            prop_assert_eq!(tail.disputed(row), contents(row).len() > 1);
        }

        let missing = (1..=acked).find(|txid| *txid > covered && !certain.contains(txid));
        prop_assert_eq!(tail.missing(covered, acked), missing);

        // The log of a dead node: how far it acknowledged is not known.
        for through in [acked, u64::MAX] {
            let known = seen.iter().copied().filter(|txid| *txid > covered && *txid <= through);
            let known: BTreeSet<u64> = known.collect();
            // Up to the first number without a certain row, if anything follows.
            let end = known.last().map_or(0, |last| last + 1);
            let stop = (covered.saturating_add(1)..end).find(|txid| !certain.contains(txid));
            let expected: Vec<u64> = known.iter().copied().take_while(|txid| Some(*txid) != stop && stop.is_none_or(|stop| *txid < stop)).collect();

            let (rows, rest) = tail.clone().uploads(covered, through);
            prop_assert_eq!(rest.as_ref().map(|(txid, _)| *txid), stop);
            prop_assert_eq!(rows.iter().map(|(txid, _)| *txid).collect::<Vec<_>>(), expected);
            for (txid, copy) in &rows {
                prop_assert_eq!(contents(*txid), BTreeSet::from([*copy]));
            }
            if missing.is_none() && through == acked {
                prop_assert_eq!(stop, None);
                prop_assert_eq!(rows.len() as u64, acked.saturating_sub(covered));
            }
            // Nothing is dropped behind the stop, neither a copy nor a row.
            let kept: BTreeSet<(u64, char)> = rest.into_iter().flat_map(|(_, rest)| rest.into_copies()).collect();
            let behind = known.iter().filter(|txid| stop.is_some_and(|stop| **txid >= stop));
            let behind: BTreeSet<(u64, char)> = behind.flat_map(|txid| contents(*txid).into_iter().map(|copy| (*txid, copy))).collect();
            prop_assert_eq!(kept, behind);
        }
    }
}
