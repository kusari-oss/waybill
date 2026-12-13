# Implementation Plan: Cataloger pass hooks, part 3b-2: the closure join

**Branch**: `1721-closure-join-passes` | **Date**: 2026-12-12 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1721-closure-join-passes/spec.md`

## Summary

Three changes, in this order.

1. **The closure read's status leaves the scan** (R2). This needs a dispatcher fix first: a deselected scan-wide cataloger today gets a C255 entry but no status. `finalize_unwalked` records `Deselected` for it, and `scan_path_with` carries `nix_closure`'s status on `ScanResult`. Nothing reads it yet, so no document changes.
2. **The join becomes 8 passes** appended to the pre-join list, before `Point(ClosureJoin)` (clarification 1, R1, R3):
   - `closure-merge`, which also logs a degraded closure's WARN;
   - `closure-identity`, a blocking network pass (Hackage);
   - `closure-twin-merge`;
   - `closure-ecosystem-identity` and `closure-contents`, async deps.dev passes;
   - `closure-backport-identities`, `closure-graph-edges`;
   - `closure-root-heuristic-warning`, log only.

   Spec 1720's four `before: [ClosureJoin]` anchors give way to data flow and one `after` anchor on `closure-merge` *(amended at T007; `measurements/order.md`)*. `Network` gains a blocking runner (R5). This step changes no document.
3. **`nix_closure` is declared at `pass:closure-compilers`** (clarification 2, R4). `PreJoinState::INPUTS` names it, and `status()` returns the carried status. On a deselected closure, C255 gains one `input-deselected` entry, and C105 does not change. This is the one document change, in a commit of its own.

**Documents:** byte-identical everywhere, except scans with `--nix-closure --catalogers=-nix_closure` (R7).

## Technical Context

- **Language/Version:** Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
- **Primary dependencies:** existing only.
  - spec 1720's `cli/pre_join_passes.rs` and `run_passes_async`;
  - spec 1717's input rule (`inputs::input_state`);
  - `catalog/dispatch.rs`;
  - the join's helpers, unchanged where they live (`merge_closure_components`, `run_closure_ecosystem_identity`, `run_closure_contents` in `scan_cmd.rs`, made `pub(super)`);
  - dev: `wiremock`.

  **Zero new Cargo dependencies** (FR-012).
- **Storage:** none; in process per scan.
- **Testing:**
  - `cargo nextest` (the gate);
  - `tests/pre_join_passes.rs` with three new cases, whose baselines are saved at `7aa8cc3` (R8);
  - `tests/cataloger_reachability.rs`, extended;
  - unit tests in `cli/pre_join_passes.rs` (including deps.dev mock-server tests) and `catalog/dispatch.rs`;
  - the corpus through `public-corpus.yml`.
- **Target platform:** every host waybill builds on. The new baselines mask the temp dir and byte counts as spec 1720's do after its fix.
- **Project type:** CLI.
- **Performance goals:** SC-006, within noise. The change adds 8 passes and nothing per component.
- **Constraints:**
  - byte-identical documents apart from R7's entry;
  - the same stub `nix` call logs;
  - the same Hackage requests at the binary level, and the same deps.dev confirmations in process.
- **Scale:**
  - 8 passes, 1 declared input, 3 new `Resource` variants;
  - 1 dispatcher method, 1 `ScanResult` field;
  - 4 anchors removed, 1 runner enum.

## Constitution Check

Constitution 4.2.0.

| Principle | Status |
|---|---|
| IV. Type-driven correctness | Pass. The input is declared and recorded by the one rule; the runner is an enum, not a flag. |
| V. Specification compliance | Pass. No new row. C255 gains an entry of an existing shape (spec 1717), on deselected-closure scans only. |
| VII. Test isolation | Pass. Hackage is tested against local mocks; deps.dev confirmation is tested in process with mocks; no live service is reached. |
| VIII. Completeness, IX. Accuracy | Pass. No component, edge or annotation changes (SC-002). |
| X. Transparency | Pass. A pass that ran without the deselected closure now says so in C255 (US2), the purpose of the declaration. Log text and targets are unchanged. |
| Pre-PR verification | The full gate with default features, plus the corpus dispatch. |

**After design:** no violation; no complexity entry needed.

## Project Structure

### Documentation (this feature)

```text
specs/1721-closure-join-passes/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/closure-join-passes.md
├── checklists/requirements.md
└── measurements/
    ├── steps.md          # the join at the base: lines, reads, writes, suites that pin each pass
    ├── predictions.md    # every expected change before the code changes
    ├── order.md          # FR-008
    ├── moves.py/.txt/.md # the async passes' bodies against their base lines (spec 1720's script, extended)
    ├── mutate.py, mutations.md
    └── timing.sh, sdk-after.md
```

### Source code

```text
waybill-cli/src/
├── cli/
│   ├── scan_cmd.rs           # the join replaced by the take-back; three helpers pub(super)
│   └── pre_join_passes.rs    # 8 passes appended; INPUTS, status(); Runner; anchors removed; tests
└── scan_fs/
    ├── mod.rs                # ScanResult.nix_closure_status, from the scan-wide outputs; archive merge keeps the parent's
    └── catalog/
        ├── dispatch.rs       # CatalogOutputs::set_status; finalize_unwalked records Deselected
        └── passes.rs         # 3 Resource variants
waybill-cli/tests/
├── pre_join_passes.rs        # 3 new cases (base baselines); closure-deselected baseline updated as predicted
└── cataloger_reachability.rs # join calls, base control; two tests follow the join
```

**Structure decision:** the passes join spec 1720's module (clarification 1); the helpers stay in `scan_cmd.rs`.

## Order of work

**Steps 1 to 3 are on the base commit's production code. None changes a document.**

1. **Inventory (FR-011).** Write `measurements/steps.md` from `7aa8cc3`: each join step with its lines, reads and writes (confirming R1), and the committed suites that pin it. Confirm:
   - no join step can fail (FR-009);
   - R5's switches, read from the code;
   - R2's dispatcher gap, with a probe of `take_statuses()` on a deselected scan-wide cataloger.
2. **Baselines.** Add R8's three cases to `tests/pre_join_passes.rs`, dropping any a committed suite already pins, and save them at the base.
3. **Predictions.** Write `measurements/predictions.md`, covering R7's documents and test changes.
4. **The status.**
   - `set_status`, and `finalize_unwalked` recording `Deselected`, with a unit test: a deselected unwalked cataloger has a status, and its C255 entry is unchanged.
   - `ScanResult.nix_closure_status`, and the merge rule.

   **The full gate must be byte-identical.** Commit.
5. **The move.**
   - The `Resource` variants, `Runner`, the 8 passes, the anchors removed, and `execute`'s take-back.

   **Every baseline must be identical,** `closure-deselected` included, since nothing declares the input yet. Commit.
6. **The declaration** on `closure-compilers`, `INPUTS` and `status()`. Only `closure-deselected`'s documents change, by the predicted entry in C255. Commit.
7. **Network tests.**
   - deps.dev mock-server unit tests for passes 28 and 29: enabled and online they confirm; under each switch, or offline, nothing.
   - The Hackage baselines from step 2.
   - `moves.md`.
8. **Order (FR-008), reachability (FR-007), mutations (SC-005).**
   - Write `order.md`.
   - Extend the reachability test with its base control, and update spec 1720's and 1701's tests as predicted.
   - Run `mutate.py`: 8 no-ops, the declaration removed, the status not carried, `set_status` not called, each runner switched.
9. **Corpus, timing, gate.**
   - Corpus dispatch; on a `corpus-infra` failure, dispatch again.
   - Timing: two sets if the first differs.
   - The CHANGELOG entry and the CLAUDE.md "Recent Changes" entry, by hand; `update-agent-context.sh` is not run.
   - The gate, then the PR.

## Complexity Tracking

None.
