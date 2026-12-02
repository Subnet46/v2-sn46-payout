//! Credited is what the row paid, on ANY stored row and ANY lines: the shares equal the chain's
//! `apportion_units` computed in big integers, add up to exactly the pool when the row has weight
//! and are empty when it has none; the credits never add up to more than the pool, a line that is
//! not payable or whose UID is not in the row gets nothing, and a UID is credited to one line at
//! most. The same for the Yuma path over any emission.
#![no_main]
use libfuzzer_sys::fuzz_target;
use sn46_payout::credit::{CreditLine, credited_from_emissions, credited_from_row, row_shares};
use sn46_types::ids::Uid;

#[path = "../reference.rs"]
mod reference;

fuzz_target!(|input: (u64, Vec<(u16, u16)>, Vec<(u16, bool)>, Vec<u64>)| {
    let (pool, mut list, mut lines, mut emissions) = input;
    list.truncate(4_200);
    lines.truncate(4_200);
    emissions.truncate(4_200);
    let stored: Vec<(Uid, u16)> = list.iter().map(|(u, w)| (Uid::new(*u), *w)).collect();
    let shares = row_shares(pool, &stored);
    let want: Vec<(Uid, u64)> =
        reference::row_shares(pool, &list).into_iter().map(|(u, s)| (Uid::new(u), s)).collect();
    assert_eq!(shares, want);
    let paid: u128 = shares.iter().map(|(_, s)| u128::from(*s)).sum();
    let weight: u64 = shares.len() as u64;
    assert!(if weight == 0 { paid == 0 } else { paid == u128::from(pool) });

    let lines: Vec<CreditLine> = lines
        .iter()
        .map(|(u, payable)| CreditLine { uid: Uid::new(*u), payable: *payable })
        .collect();
    let credited = credited_from_row(pool, &stored, &lines);
    assert_eq!(credited.len(), lines.len());
    let total: u128 = credited.iter().map(|c| u128::from(*c)).sum();
    assert!(total <= u128::from(pool), "never more than the pool");
    let mut seen = std::collections::BTreeSet::new();
    for (line, credit) in lines.iter().zip(&credited) {
        let share = shares.iter().find(|(u, _)| *u == line.uid).map_or(0, |(_, s)| *s);
        let first = line.payable && seen.insert(line.uid);
        assert_eq!(*credit, if first { share } else { 0 });
    }

    let credited = credited_from_emissions(&emissions, &lines);
    let total: u128 = credited.iter().map(|c| u128::from(*c)).sum();
    let all: u128 = emissions.iter().map(|e| u128::from(*e)).sum();
    assert!(total <= all, "never more than was emitted");
    let mut seen = std::collections::BTreeSet::new();
    for (line, credit) in lines.iter().zip(&credited) {
        let emitted = emissions.get(usize::from(line.uid.get())).copied().unwrap_or(0);
        let first = line.payable && seen.insert(line.uid);
        assert_eq!(*credit, if first { emitted } else { 0 });
    }
});
