# Research: spec 1683, CMake conditional link

Every decision below rests on code read at `bb8dc224` (the branch base; the files read are unchanged since `55a095bf`) or on the
fixture control in `measurements/control.md`. Nothing about the corpora is
predicted here; SC-001's census measures it.

## R1. Where a link's chain is evaluated

**Decision**: in the link reader (`package_db/cmake/links.rs`), at the moment
each link is read, as spec 1641 evaluates a search in `fetches.rs`
(`s.eval = defaults.chain(reach_eval, &s.branches, &[], &mut atoms)`).
`LinkDeclaration` carries the result. `cmake_link_attach::attach` only aggregates.

**Rationale**: the branches (`BlockStack::branches()`, the earlier branches'
tokens and the current one's) exist only while the file is read. C235's
strings have lost `else`/`elseif` structure and grouping; re-evaluating them
later through `condition_string` would turn every `elseif` and every compound
`else` into *unknown*, which is not spec 1641's rule (FR-002).

**Alternatives considered**:
- *Evaluate in `attach` from C235 strings.* Rejected for the reason above; it
  would also need the defaults map passed into `scan_fs/mod.rs`.
- *Evaluate in `fetches::read_declarations`, which already walks every file
  with branches.* Rejected: the link reader follows `include()` itself with its
  own seed (`CMakeLists_wsl.txt`, spec 1543 R4) and reads link directories as
  target properties at the end of a file. Moving that would be a refactor of
  spec 1543's reader, which FR-006 asks us not to disturb.

## R2. The parts of the chain

**Decision**: a link's chain is the include-site branches (outermost first)
followed by the link's own file's branches, conjoined, starting from *holds*:
`defaults.chain(Eval::Holds, &[include_branches, blocks.branches()].concat(), &[], &mut atoms)`.

It is **not** seeded with the file's own reach (`ReachMap::reach_eval`, the
`add_subdirectory()`/`include()` edges into the walked file).

**Rationale**: the spec's Key Entities define the link chain as "the enclosing
blocks and include-site conditions of one link, as C235 records them". C235 has
never recorded `add_subdirectory()` reach, and an unconditional link (empty
C235) is required today. Seeding the reach would make a link with no enclosing
block Optional when its directory is added under a default-OFF option, which is
a new exclusion FR-001 does not authorise and FR-008 forbids. Whether reach
should join the link half is a separate question; recorded as a follow-up in
the plan, not decided here.

**Include sites**: `read_file` today passes `seed_here = conditions(&blocks)`
(strings) to the included file. It will also pass the includer's
`include_branches ++ blocks.branches()`, so the included file's chain starts
with them. The string seed stays as it is, so C235 is byte-identical.

## R3. Tokens with grouping

**Decision**: the link reader tokenises `if`/`elseif` arguments with
`conditions::with_parens`, as `reach::parse_commands` does.

**Rationale**: `links.rs::commands()` drops parentheses today, so
`if((A OR B) AND C)` would evaluate with the wrong precedence. `BlockStack`
already leaves the sentinel tokens out of C232's strings (spec 1641 R3), so
C235's text does not change. SC-003's unchanged link tests are the check.

## R4. Defaults and configured values

**Decision**: per file the link reader reads, `defaults = reach.defaults_for(file)`,
then `.with_overlay(&build_tree.overlay_for(file))` when a build tree is given.
The `ReachMap` comes from `fetches::read_declarations`, which already computes it
(`fetches.rs:222`); `Declarations` gains a `reach` field so `cmake.rs` can hand
it to `read_links` along with `build_tree`.

**Rationale**: FR-002 (same reach for defaults: the file, its includers,
enclosing directories' `CMakeLists.txt` and their includes) and the spec's
build-tree edge case. Computing the map a second time would double the
pre-pass cost on TheRock (SC-006).

**Alternatives considered**: `Defaults::default()` as `searches::read_file`
does for narrow-set files. Rejected: options would all be *unknown*, so the
option-OFF row would come into scope, contradicting the Background's table.

## R5. Function and macro bodies

**Decision**: a link whose C235 strings contain a `function: ` entry (in its own
file or through the include seed) never runs by default, whatever its `if()`
evaluation (FR-003). `condition_string` maps `function: ` to *holds*, so the
check is explicit, on the strings, before evaluation is consulted.

## R6. Aggregation and what `attach` returns

**Decision**: per record, the link half's verdict is:

| links of the record | link half | C122 | C235 |
|---|---|---|---|
| any with no conditions | unconditional (as today) | no | no (as today) |
| all in blocks, at least one runs | runs | no | union of all links' conditions (FR-004) |
| all in blocks, none runs | conditional (as today) | `cmake-conditional-link` | union |

`LinkAttachment.conditional` keeps its meaning ("the link half makes this
Optional") and so loses the running records. A new `LinkAttachment.conditions_only`
holds the middle row. Because `record_scopes` computes
`unconditionally_linked = linked.contains(purl) && !link_conditional.contains_key(purl)`,
removing running records from `conditional` is exactly FR-005: a running link
counts as unconditional in the combined rule, with no change to
`cmake_search_pair.rs`.

The existing skip (`scoped || targeted`) applies to both maps, so a record
another rule scoped, or that an edge targets, gets neither C122 nor C235, as
today. `mod.rs` removes records the search half requires from both maps, so
those get nothing from the link half either, as today (FR-004).

**Alternatives considered**: a `runs` flag inside `conditional`. Rejected:
every reader of `conditional` would have to filter on it, and the one that
forgot (`record_scopes`) would silently keep the bug.

## R7. Census (SC-001)

**Decision**: a log-only commit first: evaluation is computed and carried, the
rule is unchanged, and two `tracing::debug!` events go to spec 1641's target
`waybill::cmake_conditions`:

- `kind = "link"`, one per link with conditions: subject (name), category
  (`conditions::category(atoms)`), eval, function_body, conditions.
- `kind = "link-record"`, one per record whose links are all in blocks:
  subject (PURL), versioned, category of the union, aggregated eval, whether
  any link is in a function body, and `would_change` (the record is in
  `conditional` today and would leave it).

Category vocabulary is spec 1641's (`platform`, super-build guard, option
ON/OFF, literal, unknown, compound), plus `function-body` for R5.

**Where it runs**: the TheRock SDK fixture repository's `census-conditions.yml`
(spec 1641 run 44950692611: cmake-nlohmann-json, cpp-mongo, python-pytorch,
therock) at the log-only commit, and the public corpus by regenerating goldens
at that commit and counting C122 `cmake-conditional-link`. Whether the
workflow's summariser passes the two new `kind` values through is checked
before dispatch (task), not assumed.

## R8. Performance

`defaults_for` is computed once per file the link reader reads, not per link,
and `ReachMap` is reused (R4). The per-link cost is one `chain` call over the
open branches. SC-006's 1.05× bound is measured on TheRock with the same
`measure-source` workflow spec 1641 used (run 44959627444's method).
