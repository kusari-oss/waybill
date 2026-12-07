# Predictions (written before any change under `waybill-cli/src`)

**Byte-identical:**
- every baseline in `tests/fixtures/nix_closure_cataloger/`, including its `nix` call log;
- every closure suite's expectations;
- the format goldens;
- the corpus goldens, the five `nix-closure-*` targets included.

The read runs the same code on the same inputs, and everything after it is unchanged.

**Changed, outside documents:**
1. **When the read runs.** The closure read's INFO and WARN lines ("nix-closure: skipped before any nix process started", "nix-closure: classified", the licence lines) are now logged from inside the scan, before the scan command's enrichment. The set of warnings is unchanged; only their position in the log moves.
2. **When the `nix` subprocess runs.** It runs earlier in the scan, with the same calls (the timing tree's call log, and each baseline's).

**`flake-in-tar`:** the same 8 calls as at the base, none from inside the archive.

**No loss gains a record** (`losses.md`).
