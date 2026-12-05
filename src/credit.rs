//! What a paying epoch credited each line of a summary: the chain's own split of the row that
//! paid, never a balance change (ADR 0009 addendum of 2 Dec, validator issue 14).
//!
//! From the spec-497 epoch (`null_epoch.rs`, `run_epoch.rs::apportion_units`):
//! - Under null consensus the miners' pool is split by the elected UID's stored row: its positive
//!   entries in ascending UID order (a repeated UID: its last entry wins), entry `i` paid
//!   `floor(P_i x pool / S) - floor(P_(i-1) x pool / S)` with `P_i` the prefix sum and `S` the row
//!   sum. The whole pool is paid; that is not `floor(pool x w / S)` per entry, which leaves up to
//!   one rao per entry unpaid.
//! - What the row gives a hotkey of the owner's coldkey is burned: such a line, like any line whose
//!   UID changed hands, is not payable and is credited nothing.
//! - Under Yuma the split is consensus, not our row: the chain's per-UID record of the epoch's
//!   miner incentive (`IncentiveAlphaEmittedToMiners`) is what each UID got.
//!
//! Settlement credits that per-UID record ([`credited_from_emissions`]) in both modes, under Null
//! once our row is known to be the one that paid: the chain masks entries before it splits (a
//! target re-registered after the row, a non-owner's weight on itself), which moves shares and
//! rounding, and the record already has them (Codex pass 1). [`row_shares`] and
//! [`credited_from_row`] are the split itself, exact for an unmasked row: what a row will pay, and
//! the check that the record is our row's (the DO localnet run of 2 Dec matched it rao for rao).

use std::collections::{BTreeMap, BTreeSet};

use sn46_types::ids::Uid;

/// One summary line as crediting sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CreditLine {
    pub uid: Uid,
    /// At the paying block the UID was still held by the line's hotkey, and that hotkey is not of
    /// the owner's coldkey: only then can what the UID was paid be the line's.
    pub payable: bool,
}

/// What the chain pays each positive entry of a stored row out of `pool`, by UID ascending: its
/// `apportion_units`. Empty when the row has no weight in it (the chain then pays every UID
/// equally, which is not a row of ours and is credited to nobody).
pub fn row_shares(pool: u64, row: &[(Uid, u16)]) -> Vec<(Uid, u64)> {
    // As the chain reads a row: one weight per UID, the last entry winning, zeros dropped.
    let weights: BTreeMap<Uid, u16> = row.iter().copied().collect();
    let entries: Vec<(Uid, u16)> = weights.into_iter().filter(|(_, w)| *w > 0).collect();
    let sum = entries.iter().fold(0u128, |sum, (_, w)| sum.saturating_add(u128::from(*w)));
    if sum == 0 {
        return Vec::new();
    }
    let mut prefix = 0u128;
    let mut allocated = 0u64;
    let mut shares = Vec::with_capacity(entries.len());
    for (uid, weight) in entries {
        // At most 65,536 entries of 65,535 (below 2^32) times 2^64: below 2^96, so nothing here can
        // overflow.
        prefix = prefix.saturating_add(u128::from(weight));
        let through = prefix.saturating_mul(u128::from(pool)).checked_div(sum).unwrap_or(0);
        let through = u64::try_from(through).unwrap_or(pool);
        debug_assert!(through >= allocated, "a prefix never shrinks");
        shares.push((uid, through.saturating_sub(allocated)));
        allocated = through;
    }
    debug_assert_eq!(allocated, pool, "the last prefix is the whole row: the whole pool is paid");
    shares
}

/// What each line was credited when `row` (as stored, burn entry included) split `pool`: the
/// share of its UID when it is payable, else nothing. A UID is credited to one line at most (the
/// first payable one), so the credits never add up to more than the pool.
pub fn credited_from_row(pool: u64, row: &[(Uid, u16)], lines: &[CreditLine]) -> Vec<u64> {
    let shares: BTreeMap<Uid, u64> = row_shares(pool, row).into_iter().collect();
    let credited = credit_once(lines, |uid| shares.get(&uid).copied().unwrap_or(0));
    debug_assert!(
        credited.iter().fold(0u128, |sum, c| sum.saturating_add(u128::from(*c)))
            <= u128::from(pool),
        "never more than the pool"
    );
    credited
}

/// What each line was credited out of a UID-indexed emission (Yuma: the epoch's miner incentive
/// per UID): its UID's amount when it is payable, else nothing; a UID to one line at most.
pub fn credited_from_emissions(emissions: &[u64], lines: &[CreditLine]) -> Vec<u64> {
    credit_once(lines, |uid| emissions.get(usize::from(uid.get())).copied().unwrap_or(0))
}

/// One credit per line from `paid`, given to the first payable line of each UID only.
fn credit_once(lines: &[CreditLine], paid: impl Fn(Uid) -> u64) -> Vec<u64> {
    let mut taken: BTreeSet<Uid> = BTreeSet::new();
    let credited: Vec<u64> = lines
        .iter()
        .map(|line| if line.payable && taken.insert(line.uid) { paid(line.uid) } else { 0 })
        .collect();
    debug_assert_eq!(credited.len(), lines.len(), "one credit per line");
    credited
}
