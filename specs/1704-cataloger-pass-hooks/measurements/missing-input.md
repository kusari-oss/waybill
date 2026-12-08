# Missing input and failure (FR-004)

## With empty or deselected input

Measured through the baselines in `tests/cataloger_pass_hooks.rs`, at `4223f04e`:

| Pass | Its input is missing when | Behaviour measured |
|---|---|---|
| G3 | `go_binary` deselected (`go-deselect-go_binary`) | No `not-linked` tags: with no analysed Go entries it does nothing, as on a tree with no binary. |
| G4 | `golang` deselected (`go-deselect-golang`) | No test-only imports, so nothing tagged. |
| G5 | `golang` deselected | No main modules from `go.mod`; `go_binary`'s are still used. |
| Part C | `go` absent from `PATH` (every baseline) | Skipped, recorded in `diagnostics.go_mod_why`. |
| Part B | `golang` deselected | No source-tier Go entries, so nothing marked. |
| De-duplication | `opkg` or `ipk_file` deselected | One side only, so nothing to drop. |
| CMake merge, search evidence | `cmake` deselected (`cmake-deselect-cmake`) | `cmake_fetches` is empty, so nothing is merged. |

Every pass runs on empty input and adds no record. FR-009's rule is what each already does.

## Can a pass fail?

Read from each function's signature and body:
- **G3, G4, G5, Part B and the de-duplication** return `()`, a count or the list, and contain no `unwrap`, `expect` or `panic!`.
- **The CMake merge** returns `()`; its one fallible call (`canonicalize`) falls back to the given path.
- **Part C** has one `expect`, on locking its job queue's mutex. It fails only if a worker thread already panicked, which is not a failure mode of the pass. Its real failures (no `go`, a timeout, a bad module) degrade inside it, into `diagnostics.go_mod_why`.

**No built-in pass can fail.** Each declares `may_fail: false`, and none is snapshotted.

## `pants_go::enrich` under deselection (research R4)

Measured on `waybill-cli/tests/fixtures/pants_go` with the base binary:

| Scan | `waybill:pants-target` annotations |
|---|---|
| default | 13 |
| `--catalogers=-pants_go` | **13** |

Deselecting `pants_go` does not stop its enrichment: with no BUILD-file list, `enrich` discovers the files itself. The document says `pants_go` was deselected while carrying what its enrichment adds. This is a gap in spec 1703, filed as #1889 and fixed when the pass moves (part 2).

## Exhaustive matches the new reason touches (T015)

`Reason::PassFailed` was added. The compiler listed every exhaustive match on `Reason` that had to decide:
- `Reason::wire` gives `pass-failed`;
- `failures::Loss::of` gives `Loss::Failure`: what the pass would have done is unknown.

Every match on `Loss` is unchanged, because the new reason maps to an existing class:
- `root_selector::unseen_project` treats it as a failure, so anywhere;
- `compositions::root_loss` gives `unknown`;
- `scan_cmd::lost_reader_status` counts it as lost.
