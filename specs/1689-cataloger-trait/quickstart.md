# Quickstart: verifying spec 1689

1. **Slice record (FR-001).** `specs/1689-cataloger-trait/measurements/slice.md` lists every one of the 24 pilot-finalized readers as in or out, with the facts FR-001 names.
2. **Baseline (FR-002).** `measurements/baseline.md`: base commit, golden identity, bench medians.
3. **Unit tests.** `cargo nextest run -p waybill catalog` — the synthetic cataloger (entries, a component with a relationship, a claim, an error), stamping, duplicate identifiers, dispatch order.
4. **Reachability (FR-014).** `cargo nextest run -p waybill --test cataloger_reachability`.
5. **Format goldens.** `./scripts/regen-goldens.sh` then `git status --short waybill-cli/tests/fixtures` prints nothing.
6. **Gate.** The `scripts/gate.sh … prepr -- ./scripts/pre-pr.sh` command from CLAUDE.md, default features.
7. **Corpus goldens.** `gh workflow run public-corpus.yml -f branch=1689-cataloger-trait -f regen_goldens=true`; check `scanned commit:` is the branch head; download and `cmp` all 87.
8. **Bench.** `cargo run -p xtask -- bench` at base and head; medians within the harness's noise budget.
9. **Mutations** (`measurements/mutations.md`): swap two catalogers in the list; make a cataloger error fatal; keep a failed cataloger's output; drop `include_dev` from the context. Each must fail a named test. Revert with `cp`, confirm with `cmp`.
