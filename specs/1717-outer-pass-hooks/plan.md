# Implementation Plan: Cataloger pass hooks, part 2a: the outer function's component passes

**Branch**: `1717-outer-pass-hooks` | **Date**: 2026-12-10 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1717-outer-pass-hooks/spec.md`

## Summary

`scan_path_with`'s components stage becomes a list of 14 passes on spec 1704's interface, in a new place state, `ComponentPassState`, at `Place::Components` (research R1). The stage runs from the conversion's end to the result, and the list is in the base commit's order.

Two additions to the interface:
- **Passes declare cataloger inputs** (`Pass::inputs()`). Each input is resolved by one rule, factored out of `finalize_all` (`input_state`), from a per-cataloger status that `finalize_all` now returns (R4).
- **The pass runner records missing inputs.** It appends the C255 entry the rule calls for before each pass runs.

`pants-go-enrich` reads `pants_go`'s BUILD files as an `Input` and never walks the tree (#1889). A probe, run on the base commit's code first, shows whether removing that walk changes any tree (R3, FR-007).

Documents stay byte-identical, except the deselected-`pants_go` tree: 13 annotations removed, and one C255 entry added (R5).

## Technical Context

- **Language/Version:** Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` is untouched. No `+toolchain` on the gate (#1189).
- **Primary dependencies:** existing only. Spec 1704's `catalog/passes.rs`, spec 1693's `catalog/inputs.rs` (`Input`), `catalog/dispatch.rs`, `serde_json`, `tracing`. **Zero new Cargo dependencies** (FR-011).
- **Storage:** none; in process per scan.
- **Testing:**
  - `cargo nextest` (the gate);
  - a new `tests/component_passes.rs`, with baselines saved at the base commit;
  - `tests/cataloger_reachability.rs`, extended;
  - unit tests in `scan_fs/component_passes.rs` and `catalog/inputs.rs`;
  - the corpus through `public-corpus.yml`.
- **Target platform:** all hosts waybill builds on; nothing platform-specific changes.
- **Project type:** CLI (the waybill binary).
- **Performance goals:** SC-006, wall and user time on the ROCm SDK within noise of the base. Any reduction from the removed walk is predicted from the probe's `elapsed` (R3) before timing.
- **Constraints:** byte-identical documents (FR-008), and no change to `scan_cmd::execute` (FR-010).
- **Scale:** 14 list entries; 1 new state type; 1 rule factored out; 1 new `Pass` method.

## Constitution Check

| Principle | Status |
|---|---|
| III. Fail closed | Pass. Admission refuses an invalid list, as in part 1, and a refused built-in list panics, guarded by a unit test. A pass declaring an input the state does not carry is refused. |
| IV. Type-driven correctness | Pass. `CatalogerStatus` and `input_state` are exhaustive matches; a pass gets `Input<T>` and cannot read a value that is not there. New `Resource` variants for the components stage. |
| V. Specification compliance | Pass. No new row. C255 gains entries of existing reasons with a `pass:` cataloger; its mapping row gets one sentence (FR-012). |
| VIII. Completeness, IX. Accuracy | Pass. No component is lost (byte-identical gate). The deselected scan no longer carries output of a cataloger it says did not run. |
| X. Transparency | Pass. In scan mode, evidence that could not be read is reported, never filled in: a pass reading a missing input does none of the dependent work, never a guessed substitute such as #1889's walk, and it is named in C255 with that cataloger. |
| Pre-PR verification | The full gate, default features, plus the corpus dispatch. |

**After design:** no violation; no complexity entry needed.

## Project Structure

### Documentation (this feature)

```text
specs/1717-outer-pass-hooks/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/component-passes.md
├── checklists/requirements.md
└── measurements/
    ├── steps.md            # FR-001: every step of scan_path_with, classified
    ├── fallback-walk.md    # FR-007, SC-004: the probe's results, at the base
    ├── input-rule.md       # the dispatcher's input states pinned before factoring
    ├── swaps.md            # FR-004: each adjacent pair swapped, the suite's verdict
    ├── predictions.md      # every document change predicted before the run
    ├── mutations.md        # SC-005 and the guards
    └── sdk-after.md        # SC-006 timing, interleaved and alternating
```

### Source code

```text
waybill-cli/src/scan_fs/
├── catalog/
│   ├── passes.rs           # Pass::inputs(); run_passes records missing inputs;
│   │                       # new Resource variants; admission checks inputs
│   ├── inputs.rs           # CatalogerStatus, input_state (the one rule)
│   └── dispatch.rs         # finalize_all calls input_state and returns statuses
├── component_passes.rs     # new: ComponentPassState, COMPONENT_PASSES, 14 passes
│                           # (thin wrappers over the existing functions)
├── mod.rs                  # scan_path_with builds the state, runs the list
├── package_db/mod.rs       # read_all carries the statuses beside the failures
└── package_db/pants_go/mod.rs  # enrich takes Input<…>; no discover_build_files
waybill-cli/tests/
├── component_passes.rs     # US1/US2 trees, base baselines, flag variants
└── cataloger_reachability.rs  # extended: components-stage entry points
docs/reference/sbom-format-mapping.md   # C255 sentence (FR-012)
```

**Structure decision:** the passes are thin wrappers in one new module, so the existing functions stay where their logic lives, as spec 1704 did with `entry_passes.rs`.

## Order of work

**Steps 1 to 3 are measurements on the base commit's production code. None changes a document.**

1. **Inventory (FR-001).** `measurements/steps.md`: every step of `scan_path_with`, classified, with lines, reads and writes. It confirms or corrects R1's 14 and lists the entries stage's steps for part 2b.
2. **The probe (FR-007, SC-004).** A DEBUG event at `enrich`'s fallback (`source`, `found`, `elapsed`). Run it on the probe set (FR-007): fixture directories and test-built trees containing `BUILD`, the 18 cached corpus targets, the OCI image target, and the ROCm SDK. For the nine uncached git targets, list the files named `BUILD` at the pinned commit. **Stop and amend the spec if the fallback ever finds a file the cataloger did not.**
3. **Pin the input rule.** Unit tests of `finalize_all`'s input states, for the table in data-model.md. Then save `tests/component_passes.rs`'s baselines at the base commit:
   - `pants_go` default and deselected;
   - a tree with no BUILD files;
   - `--no-package-db` and `--no-binary-scan=all` variants of three trees.

   Then write the predictions.
4. **Factor the rule.** `input_state` and `CatalogerStatus`; `finalize_all` calls them and returns the statuses. The full suite must stay byte-identical.
5. **The interface.** `Pass::inputs()`, recording in `run_passes`, admission of inputs, new resources. Unit tests.
6. **The move.** `ComponentPassState`, the 14 wrappers, `scan_path_with` running the list; `enrich` taking `Input`. The full suite and the new baselines decide.
7. **Swaps (FR-004).** 13 adjacent swaps, one suite run each; `measurements/swaps.md`.
8. **Reachability, mutations and docs.** The reachability test with its base control, the mutations, and the C255 sentence.
9. **Corpus, timing and the gate.** The corpus dispatch; SDK timing in alternating rounds; the CHANGELOG entry and CLAUDE.md "Recent Changes" (hand-written); the gate. Then the PR.

## Complexity Tracking

None.
