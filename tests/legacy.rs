//! Summaries signed before a summary named its work set. Their bytes are stored, hashed into the
//! chain of summaries and covered by the auditor's verdicts, so they must build, parse and audit
//! for ever exactly as on the day they were signed.
//!
//! `fixtures/legacy-summary-{1,2}.json` are the canonical bytes of two chained epochs, written by
//! the code as it stood before the work hash (sn46-types 6421844) and never to be regenerated:
//! sn46-shared's `tests/summary_legacy.rs` holds the same two files and pins their hashes.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
#![allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation)]

mod common;

use common::{epoch, hotkey, miner, model_line, owed, rate_cards, uid};
use sn46_payout::chain::realised;
use sn46_payout::summary::{
    BuiltEpoch, Context, LinkInputs, Metagraph, MinerInput, Payee, Settlement, audit, audit_link,
    build_summary, settle_epoch,
};
use sn46_types::epoch::ConsensusMode::{Null, Yuma};
use sn46_types::epoch::{
    AlphaRao, Credited, EpochSummary, ModelLine, Pool, PoolInputs, Standing, Watermarks,
};
use sn46_types::ids::{Model, RateVersion};
use sn46_types::units::{PerToken, Rate, RateCard, TokenCounts, Tokens};

const FIRST: &[u8] = include_bytes!("fixtures/legacy-summary-1.json");
const SECOND: &[u8] = include_bytes!("fixtures/legacy-summary-2.json");
/// `sha256sum tests/fixtures/legacy-summary-1.json`: what the second summary names as `previous`.
const FIRST_HASH: &str = "7210b1ebfb2d3a54c7bd01473b4a691c5f19f1fe70eac525e1a56cfad08658f1";
/// The first summary with a work hash, following the second legacy one: written by the code that
/// introduced the field, and as fixed from then on as the two before it.
const THIRD: &[u8] = include_bytes!("fixtures/work-summary-3.json");
/// `sha256sum tests/fixtures/legacy-summary-2.json`: what the third names as `previous`.
const SECOND_HASH: &str = "ce513cd49a6141b74a0ca3f25fb9791dfd3bdf464a80246199007b4260f5bf2b";
/// Stands for the SHA-256 of the third epoch's recorded work set.
const THIRD_WORK: [u8; 32] = [0x5a; 32];

fn unhex(text: &str) -> [u8; 32] {
    let digit = |c: u8| (c as char).to_digit(16).unwrap() as u8;
    let bytes: Vec<u8> =
        text.as_bytes().chunks(2).map(|p| digit(p[0]) << 4 | digit(p[1])).collect();
    bytes.try_into().unwrap()
}

/// Miners 1 to 3, the owner's burn UID 0, and hotkey 7 of the owner's coldkey. Hotkey 4 served
/// and left.
fn graph() -> Metagraph {
    let payee = |n, owner_coldkey| Payee { hotkey: hotkey(n), uid: uid(n), owner_coldkey };
    let payees =
        vec![payee(0, true), payee(1, false), payee(2, false), payee(3, false), payee(7, true)];
    Metagraph::new(payees).unwrap()
}

/// Two versions of the first model's card and one card of a second model.
fn rates() -> Vec<RateCard> {
    let payout = Rate::new(PerToken { prompt: 2_000, cached: 400, completion: 9_000 }).unwrap();
    let price = Rate::new(PerToken { prompt: 2_200, cached: 440, completion: 9_900 }).unwrap();
    let mut cards = rate_cards();
    cards.push(RateCard::new(RateVersion::new(5), Model::Glm53Flash, price, payout).unwrap());
    cards
}

/// 2 alpha at $0.4544.
fn pool() -> Pool {
    Pool::new(PoolInputs { alpha_rao: 2_000_000_000, units_per_alpha: 4_544_000_000 })
}

fn tokens(prompt: u64, cached: u64, completion: u64) -> Tokens {
    Tokens::new(TokenCounts { prompt, cached, completion, reasoning: 7 }).unwrap()
}

fn first_inputs() -> Vec<MinerInput> {
    let mut busy = miner(1, 5_000_000, 600_000_000);
    busy.models.push(ModelLine {
        rate: RateVersion::new(2),
        requests: 3,
        tokens: tokens(1_000, 400, 50),
        ..model_line(3_232_000)
    });
    busy.models.push(ModelLine {
        model: Model::Glm53Flash,
        rate: RateVersion::new(5),
        requests: 41,
        tokens: tokens(90_000, 30_000, 12_000),
        owed: owed(240_000_000),
    });
    vec![
        busy,
        miner(2, 0, 300_000_000),
        miner(3, 77_000_000, 0),
        miner(4, 1_000, 12_000),
        miner(7, 0, 24_000),
    ]
}

fn first_context<'a>(graph: &'a Metagraph, rates: &'a [RateCard]) -> Context<'a> {
    Context {
        watermarks: Watermarks::new(0, 41_907).unwrap(),
        ..common::context(1, Yuma, pool(), graph, rates)
    }
}

/// The first epoch as the chain paid it: the row's shares, but nothing to miner 2.
fn first_settled(first: &BuiltEpoch) -> Settlement {
    let paid = realised(&first.row, pool().alpha_rao());
    let per_miner = [1, 3].map(|n| (hotkey(n), AlphaRao::new(paid.paid_to(uid(n))))).to_vec();
    let credited = Credited::new(epoch(2), per_miner, AlphaRao::ZERO).unwrap();
    settle_epoch(&first.summary, &first.standings, &credited, None).unwrap()
}

/// The second epoch starts every hotkey from what the first left and names it as `previous`.
fn second_context<'a>(graph: &'a Metagraph, rates: &'a [RateCard]) -> Context<'a> {
    Context {
        watermarks: Watermarks::new(41_907, 97_310).unwrap(),
        previous: unhex(FIRST_HASH),
        ..common::context(2, Null, pool(), graph, rates)
    }
}

fn second_inputs(settled: &Settlement) -> Vec<MinerInput> {
    let left = |n| settled.balance_of(&hotkey(n)).units().get();
    assert_eq!(left(2), 300_000_000, "the fixture carries an unpaid claim");
    assert_eq!(left(4), 0, "and wrote off the dust of the hotkey that left");
    vec![
        miner(1, left(1), 150_000_000),
        miner(2, left(2), 0),
        miner(3, left(3), 9_000_000),
        miner(7, left(7), 0),
    ]
}

#[test]
fn a_legacy_summary_still_audits() {
    let (graph, rates) = (graph(), rates());
    let ctx = first_context(&graph, &rates);
    let built = build_summary(&ctx, first_inputs()).unwrap();
    let stored = EpochSummary::parse(FIRST).expect("the stored bytes are a summary");
    assert_eq!(stored.to_bytes(), FIRST, "parsed and written again: the same bytes");
    assert_eq!(built.summary.to_bytes(), FIRST, "built again from its inputs: the same bytes");
    let audited = audit(&stored, &ctx).expect("audits as on the day it was signed");
    assert_eq!((audited.row, audited.standings), (built.row.clone(), built.standings.clone()));
    assert!(built.standings.contains(&Standing::Deregistered), "the fixture has the standings");
    assert!(built.standings.contains(&Standing::OwnerColdkey));

    // The next legacy summary: chained to the first by its hash and by the balances it left.
    let settled = first_settled(&built);
    let ctx = second_context(&graph, &rates);
    let next = build_summary(&ctx, second_inputs(&settled)).unwrap();
    let stored = EpochSummary::parse(SECOND).expect("the stored bytes are a summary");
    assert_eq!(stored.to_bytes(), SECOND);
    assert_eq!(next.summary.to_bytes(), SECOND);
    assert_eq!(stored.previous, unhex(FIRST_HASH));
    assert_eq!(audit(&stored, &ctx).map(|audited| audited.row), Ok(next.row));
    assert_eq!(audit_link(&LinkInputs { settlement: &settled, next: &stored }), Ok(()));
}

/// The third epoch: the first whose work set was recorded.
fn third_context<'a>(graph: &'a Metagraph, rates: &'a [RateCard]) -> Context<'a> {
    Context {
        watermarks: Watermarks::new(97_310, 131_072).unwrap(),
        work: Some(THIRD_WORK),
        previous: unhex(SECOND_HASH),
        ..common::context(3, Null, pool(), graph, rates)
    }
}

#[test]
fn a_new_summary_follows_a_legacy_one() {
    let (graph, rates) = (graph(), rates());
    let first = build_summary(&first_context(&graph, &rates), first_inputs()).unwrap();
    let second_ctx = second_context(&graph, &rates);
    let second = build_summary(&second_ctx, second_inputs(&first_settled(&first))).unwrap();
    assert_eq!(second.summary.to_bytes(), SECOND, "the last legacy summary, as stored");
    // The second epoch paid everyone its row's share.
    let paid = realised(&second.row, pool().alpha_rao());
    let per_miner = [1, 2, 3].map(|n| (hotkey(n), AlphaRao::new(paid.paid_to(uid(n))))).to_vec();
    let credited = Credited::new(epoch(3), per_miner, AlphaRao::ZERO).unwrap();
    let settled = settle_epoch(&second.summary, &second.standings, &credited, None).unwrap();
    let left = |n| settled.balance_of(&hotkey(n)).units().get();
    let inputs = || {
        let (busy, owner) = (miner(1, left(1), 20_000_000), miner(7, left(7), 36_000));
        vec![busy, miner(2, left(2), 0), miner(3, left(3), 0), owner]
    };

    let ctx = third_context(&graph, &rates);
    let third = build_summary(&ctx, inputs()).unwrap();
    assert_eq!(third.summary.to_bytes(), THIRD);
    let stored = EpochSummary::parse(THIRD).expect("the stored bytes are a summary");
    assert_eq!(stored, third.summary);
    assert_eq!(stored.previous, unhex(SECOND_HASH), "it continues the legacy chain by hash");
    assert_eq!(stored.work, Some(THIRD_WORK));
    assert_eq!(audit(&stored, &ctx).map(|audited| audited.row), Ok(third.row));
    assert_eq!(audit_link(&LinkInputs { settlement: &settled, next: &stored }), Ok(()));
    // Spelled the old way it would be another document, and no summary of this epoch.
    let old = build_summary(&Context { work: None, ..ctx }, inputs()).unwrap().summary;
    assert!(old.to_bytes() != THIRD && audit(&old, &ctx).is_err());
}
