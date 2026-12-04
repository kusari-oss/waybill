# Data model: spec 1683

All state is in process per scan. Nothing is persisted beyond the emitted SBOM.

## LinkDeclaration (`package_db/cmake/links.rs`), extended

| field | type | today | after |
|---|---|---|---|
| `file` | `PathBuf` | the file holding the link | unchanged |
| `directory` | `PathBuf` | link directory | unchanged |
| `name` | `String` | plain library name | unchanged |
| `conditions` | `Vec<String>` | C235 strings, include sites first | unchanged, byte for byte |
| `runs` | `bool` | — | **new.** `conditions.is_empty()`, or no `function: ` entry and the chain's evaluation is not *does not hold* (R2, R5) |
| `eval` | `conditions::Eval` | — | **new.** The chain's evaluation; `Holds` for an empty chain. Census only. `Eval` gains `PartialOrd, Ord` (declaration order, no meaning beyond sorting) so the derived ordering below compiles |
| `category` | `&'static str` | — | **new.** `conditions::category(atoms)`, or `function-body`. Census only |

Ordering and dedup: the derived `Ord` now includes the new fields. Equal
`conditions` do **not** imply equal chains: `if(B)` and the `elseif(B)` after
`if(A)` both record `B` (C235 keeps no `elseif` structure, R1) but evaluate
differently. One file included from both sites therefore gives two
declarations where today it gives one. Scope is unaffected (a record needs
only one running link), and the census emits one `link` event per distinct
(`file`, `name`, `conditions`, `eval`) after dedup.

Validation: `runs` is true whenever `conditions` is empty (FR-008 depends on it).

## Include seed (`links.rs::read_file`), extended

`read_file` gains `seed_branches: &[conditions::Branch]` beside `seed: &[String]`.
At an `include()` the included file receives
`seed_branches ++ blocks.branches()` and `seed ++ blocks.conditions()` (as now).

## LinkAttachment (`scan_fs/cmake_link_attach.rs`), extended

| field | meaning |
|---|---|
| `attached` | edges and root anchors, unchanged (FR-006) |
| `linked` | every record some link matched, unchanged |
| `conditional` | records the link half makes Optional: links all in blocks and **none runs**. Value: union of conditions |
| `conditions_only` | **new.** Records whose links are all in blocks and at least one runs. Value: union of conditions. C235 only, no scope (FR-004). `mod.rs` removes search-required records from it, as from `conditional` |

A record is in at most one of `conditional` and `conditions_only`. Neither
holds a record with an unconditional link, a record already scoped, or one an
edge targets.

## State transitions of one installed record (link half)

```
links matched ──► any unconditional? ──yes──► required by links (unchanged)
                        │no
                        ▼
                 skip rules (scoped / targeted)? ──yes──► nothing written (unchanged)
                        │no
                        ▼
                 any link runs? ──yes──► conditions_only: C235, in scope   (new)
                        │no
                        ▼
                 conditional: Optional, C122 cmake-conditional-link, C235  (unchanged)
```

The combined rule (`cmake_search_pair::record_scopes`) is unchanged; it reads
`conditional` and so sees a running record as unconditionally linked (FR-005).
`mod.rs` then removes search-required records from `conditional` (as now) and
from `conditions_only`, and writes C235 for what remains of `conditions_only`
without touching scope. A search-required record therefore gets nothing from
the link half, as today (FR-004).

## ReachMap handoff

`fetches::Declarations` gains `reach: ReachMap`, already computed in
`read_declarations`. `cmake.rs` passes `&decls.reach` and `build_tree` to
`links::read_links`.
