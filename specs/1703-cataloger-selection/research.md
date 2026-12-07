# Research: operator selection of catalogers

Read at `8c850bf8`. "Read" means read in the code; phase 1 measures each point before any change.

## R1. How a cataloger that does not run is treated today

- **`--no-binary-scan`** removes catalogers by not registering them (`build_pilot_registry`, `skip_go_binary` / `skip_binary_tier`, `package_db/mod.rs` ~2668, ~2691).
- **`finalize_all`** treats a cataloger with no registration as **lost** (`lost.insert(id)`). Its consumers are recorded in C255 as `input-unavailable` (spec 1693), which `graph_completeness::apply_cataloger_failures` turns into `ReasonCode::CatalogerInputUnavailable`, completeness **`unknown`**.
- `--no-binary-scan=all` avoids that only because, measured in spec 1699, nothing consumes go_binary or the binary tier while it is set. **It records nothing**: no C255 entry, verdict unchanged.
- **C255's classes** (`failures::Loss`, exhaustive): `KnownGap` → `cataloger-input-unsupported`, `partial`, covered ecosystems `incomplete`; `Failure` → `cataloger-failed`, `unknown`; `InputUnavailable` → `cataloger-input-unavailable`, `unknown`.
- **Root containment** (spec 1695, `mark_uncontained`) reads the same classes. A known gap with a file is at that file's directory; a known gap with no file, or any failure, is "anywhere", and withdraws every inferred root not at the scan root.

## R2. Deselection is its own class of record (FR-009, FR-009a)

**Decision**: two new C255 reasons and one new class.
- **`deselected`** on the deselected cataloger's own entry. It is a new `Loss::Chosen` that `apply_cataloger_failures` maps to a new `ReasonCode::CatalogerDeselected { catalogers, ecosystems }`:
  - wire `cataloger-deselected: <ids>`;
  - graph completeness **`partial`**;
  - each ecosystem it covers that is **present in the document** **`incomplete`**, as a known gap is (clarification Q4). An absent ecosystem gets no composition; the reason code names only catalogers in the default set (data-model) that did not run;
  - **never `unknown`**.
- **`input-deselected`** on each consumer of a deselected producer, which `finalize_all` emits instead of `input-unavailable` when the producer is in the deselected set. It lowers nothing on its own account (FR-009): the producer's own `deselected` entry already makes the document `partial`.
- **Root containment:** `mark_uncontained` treats `Loss::Chosen` as **no loss**. The operator chose not to look, so the root is inferred from what ran, not withdrawn. Without this, `--catalogers -npm` would replace every inferred root that is not at the scan root with a placeholder.

**Why not `KnownGap`:**
- Its wire reason, `cataloger-input-unsupported`, says the input was unsupported, which is false here.
- Its root-containment rule (a gap with no file is "anywhere") withdraws inferred roots, which is wrong for a choice.

**Why not a separate record only:** C255 is where a consumer reads "what is not in this document and why". Deselection belongs there with an honest reason. The `ran` / `deselected` record (R5) is the operator's view of the same choice.

## R3. Where selection is applied

**Decision**: one `Selection` value, resolved from `--catalogers` before the scan:
- it is resolved against the full registry of catalogers in all four lists;
- an unknown term, or a mix of bare and prefixed terms, is refused there (FR-007, exit 1);
- it is carried in `CatalogContext.selection` and `ScanRequest`.

Each list is filtered where it is run: `read_all_with` (tree phase), `run_unwalked` (scan-wide) and `run_resolved` (resolved phase). A deselected cataloger is **not registered**, exactly as `--no-binary-scan` does today. `finalize_all` receives the deselected set and records `deselected` / `input-deselected` (R2) instead of `lost` / `input-unavailable`.

An archive member's scan inherits the selection: `ScanRequest::for_member` keeps it.

**Pinned catalogers** (`PINNED_CATALOGERS`) are registered at fixed positions. A deselected one is not registered, and `take_entries` returns nothing, which the pinned machinery already tolerates (measured in phase 1 on one pinned reader).

## R4. Tags (FR-005)

**Decision**: `Cataloger::tags() -> &'static [Tag]`, with `Tag` one of:
- `Ecosystem(&str)`: the ecosystems the cataloger **emits**, from the measurement. This may exceed `covers()`: the binary tier, the file tier and the Nix closure read declare no `covers()` (read: no `fn covers` in their modules) but emit many ecosystems. T002 decides whether `covers()` should gain them, since FR-009a's `incomplete` marking reads `covers()`;
- `Tier(&str)`: the `waybill:sbom-tier` values the cataloger emits, as measured. The code sets at least `source`, `design`, `build`, `deployed`, `analyzed` and `image` (nuget);
- `Evidence(&str)`: `manifest`, `lockfile`, `installed-db`, `binary`, `archive` or `file`.

The values are set from phase 1's measurement table (FR-001), not chosen by hand. A test checks that each cataloger's emitted components on the measurement trees have tiers and ecosystems within its tags, so a tag cannot drift from what the cataloger emits.

Tag terms on the command line are `key:value` (`ecosystem:npm`, `tier:design`, `evidence:lockfile`). A tag that no cataloger carries is refused (spec edge case).

## R5. The document record (FR-010, clarification Q5)

**Decision**: a new row, `waybill:catalogers-selected`, document-scope JSON:

```json
{"ran": ["…"], "deselected": ["…"], "added": ["…"]}
```

- `added` lists the catalogers in `ran` that are not in the default set; it is the "marker".
- The lists are sorted, and the row is present only when `ran` differs from the default set.
- It is in all three formats, with a mapping row and extractors.

FR-004's audit comes first: if CycloneDX `metadata.tools` / `components[type=…]` or SPDX 3 `creationInfo.createdUsing` can carry the set natively, that is used and the row is only the parity bridge (Principle V).

## R6. What is split off (FR-013)

**Part 1 (this spec):**
- tags and the listing;
- selection by identifier **and by tag**: tag terms are cheap once tags exist, and the clarified syntax already includes them;
- the deselection records, the document record, and refusing a selection that contradicts an existing flag.

**Part 2 (a later spec):**
- **per-target default sets expressed as tags;**
- **folding `--no-binary-scan` into selection.** Folding changes what those documents say: today `--no-binary-scan=all` records nothing, and as a selection it would record `deselected` and make the document `partial`. That contradicts FR-011's byte-identity unless it is decided and predicted on its own. So in part 1 the flag keeps its own path, and a selection that contradicts it is refused.

Phase 1's measurement confirms or revises this split before any code.

## R7. Contradicting flags (FR-011, clarification Q3)

**The default set** (spec FR-006a) is what this invocation's other flags would run. Contradiction follows from it: only **adding** a cataloger that a flag keeps out of the default set contradicts the flag. **Removing** one narrows what the flag asked for and is recorded as a deselection, never refused.

Read; phase 1 lists them exhaustively (FR-003):

| Selection | Flag | Contradiction |
|---|---|---|
| `+binary`, or a bare list naming it | `--no-binary-scan=all` | refused |
| `+go_binary` | `--no-binary-scan=go` or `all` | refused |
| any package reader selected | `--no-package-db` | refused (the readers do not run under it) |
| `+file` | `--file-inventory=off` | refused |
| `+nix_closure` | `--nix-closure` absent | to be decided by T004: refused if a selection cannot turn the read on (it needs `--nix-closure`'s attribute and policy options) |
| `-nix_closure`, `-file`, `-binary`, … | the flag that turns it on | **not** a contradiction: recorded as a deselection |
