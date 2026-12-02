# sn46-payout

From what miners are owed to a weight row, and back to their carried balances. Pure functions over
the `sn46-types` vocabulary: no I/O, no clock, no floats. Shared by the validator's signer and its
independent auditor.

- `row`: claims to a weight row (`row_from_claims`). Each claim gets its exact share of the pool;
  no rounding pays past a claim; the rest is the burn weight; nothing payable gives the burn row.
  Rows are built max-upscaled (largest entry 65,535).
- `chain`: what the chain makes of a row (`apportion`, `realised`), for Yuma and null consensus.
- `carry`: the carried balance after an epoch (`carry`), dust write-offs, and the top-up split.
- `summary`: the epoch summary (`build_summary`), its `audit`, and `settle_epoch`.
- `submit`: the checks before a row is sent (`check_before_submit`) and its `read_back`.
- `wide`: `mul_div_floor`, the wide arithmetic behind all of the above.

## Build and test

```sh
cargo test
cargo +nightly fuzz run row   # also chain, epochs, summary, wide
```

Full house checks: `scripts/check-rust-quality.py --root <this clone>` from the v2 workspace.

Used by `sn46-validator` (signer and auditor) and `v2-sn46-epoch`. Decisions: ADR 0003 (posted
rate, emission first), 0009 (payout schedule), 0018 (canonical summary and separate auditor).
