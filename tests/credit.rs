//! Credited is what the row paid (ADR 0009 addendum, validator issue 14): the chain's own split of
//! the stored row, checked against the big-integer reference, with the burn entry and every line
//! that is not payable credited nothing.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::arithmetic_side_effects)]
#![allow(clippy::cast_possible_truncation)]

mod common;

use common::reference;
use sn46_payout::credit::{CreditLine, credited_from_emissions, credited_from_row, row_shares};
use sn46_types::ids::Uid;

fn row(list: &[(u16, u16)]) -> Vec<(Uid, u16)> {
    list.iter().map(|(u, w)| (Uid::new(*u), *w)).collect()
}
fn line(uid: u16, payable: bool) -> CreditLine {
    CreditLine { uid: Uid::new(uid), payable }
}
fn same_as_reference(pool: u64, list: &[(u16, u16)]) -> Vec<(Uid, u64)> {
    let got = row_shares(pool, &row(list));
    let want: Vec<(Uid, u64)> =
        reference::row_shares(pool, list).into_iter().map(|(u, s)| (Uid::new(u), s)).collect();
    assert_eq!(got, want);
    got
}

#[test]
fn experiment_b_three_to_one_is_paid_by_prefix_floors() {
    // Experiment B, `[m1 3, m2 1]` over 16,399,999,960: 12,299,999,970 and 4,099,999,990.
    let shares = same_as_reference(16_399_999_960, &[(3, 3), (4, 1)]);
    assert_eq!(shares, vec![(Uid::new(3), 12_299_999_970), (Uid::new(4), 4_099_999_990)]);
}

#[test]
fn the_whole_pool_is_paid_where_per_entry_floors_would_leave_dust() {
    // Three equal entries over 10: floors per entry pay 3 + 3 + 3; the chain pays 3 + 3 + 4.
    let shares = same_as_reference(10, &[(1, 1), (2, 1), (3, 1)]);
    assert_eq!(shares.iter().map(|(_, s)| *s).collect::<Vec<_>>(), vec![3, 3, 4]);
}

#[test]
fn a_row_is_read_as_the_chain_reads_it_sorted_last_entry_wins_zeros_dropped() {
    let shares = same_as_reference(100, &[(9, 1), (2, 0), (5, 7), (9, 3)]);
    assert_eq!(shares, vec![(Uid::new(5), 70), (Uid::new(9), 30)]);
}

#[test]
fn a_row_with_no_weight_credits_nobody() {
    assert!(row_shares(1_000, &[]).is_empty());
    assert!(row_shares(1_000, &row(&[(1, 0), (2, 0)])).is_empty());
    assert_eq!(credited_from_row(1_000, &row(&[(1, 0)]), &[line(1, true)]), vec![0]);
}

#[test]
fn the_burn_entry_is_nobodys_credit_and_a_line_not_payable_gets_nothing() {
    // Burn UID 0 holds 1 of 10: its share is burned by the chain, no line is credited it.
    let stored = row(&[(0, 1), (5, 6), (6, 3)]);
    let credited = credited_from_row(1_000, &stored, &[line(5, true), line(6, false)]);
    assert_eq!(credited, vec![600, 0], "UID 6 changed hands: its 300 is not the line's");
}

#[test]
fn a_line_whose_uid_is_not_in_the_row_is_credited_nothing() {
    let credited = credited_from_row(1_000, &row(&[(0, 1), (5, 1)]), &[line(7, true)]);
    assert_eq!(credited, vec![0]);
}

#[test]
fn a_uid_is_credited_to_one_line_only() {
    let stored = row(&[(5, 65_535)]);
    let credited = credited_from_row(1_000, &stored, &[line(5, true), line(5, true)]);
    assert_eq!(credited, vec![1_000, 0]);
}

#[test]
fn yuma_credits_the_chains_incentive_per_uid() {
    let emissions = [0, 50, 0, 0, 0, 900, 70];
    let lines = [line(5, true), line(6, false), line(9, true), line(1, true), line(5, true)];
    assert_eq!(credited_from_emissions(&emissions, &lines), vec![900, 0, 0, 50, 0]);
}

#[test]
fn shares_match_the_reference_on_random_rows_and_never_pass_the_pool() {
    let mut seed = 0x5eed_u64;
    let mut next = || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        seed >> 16
    };
    for _ in 0..2_000 {
        let pool = next() >> (next() % 48);
        let len = (next() % 40) as usize;
        let list: Vec<(u16, u16)> =
            (0..len).map(|_| ((next() % 64) as u16, (next() % 65_536) as u16)).collect();
        let shares = same_as_reference(pool, &list);
        let paid: u128 = shares.iter().map(|(_, s)| u128::from(*s)).sum();
        assert!(shares.is_empty() || paid == u128::from(pool), "the whole pool is paid");
    }
}
