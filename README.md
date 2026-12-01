# sn46-payout

DRAFT: what miners are owed -> a weight row, the carried balance and the epoch summary. Pure.

Split out of `sn46-validator` with its history (ADR 0023); the services pin it by git revision.

Separate workspaces nested here: `fuzz/`.

Checks: `../../scripts/check-rust-quality.py --root <this clone>` from the v2 workspace (fmt, house rules, clippy, tests, canary build, nested builds). House style: sn46-shared's `STYLE.md`.
