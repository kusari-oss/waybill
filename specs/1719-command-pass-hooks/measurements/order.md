# Order (T012, FR-010)

Research R7's table, checked against `waybill-cli/src/cli/command_passes.rs` on the branch. By spec 1704's rule, when two passes share a resource that the earlier one writes and the later one reads or writes, the list's order holds for them. An anchor can only move a pass across passes it shares nothing with. Only `root-contents-verdict` writes nothing; every other pass reads `Components`, and 19 of the 24 write it (all but the verdict, `scope-seeds`, `propagation-seeds`, `edge-scope-types` and `absent-edge-types`).

| Constraint, and where the code stated it | Expressed by | Checked |
|---|---|---|
| The verdict first after the closure join, before any document exists (`scan_cmd.rs` 5468, base) | `after: Point(ClosureJoin)`, first in the list; the pass's doc comment | `s1719_the_anchors`, `s1719_the_built_in_list_is_admitted_in_its_order` |
| CPE fill after the closure's identity pass; the CPE map, then `--root-cpe`, last of the CPE sources (5481–5508) | `Components` data flow: `fill-missing-cpes` → `cpe-map` → `root-cpes` → `closure-cpe-sources`. The identity pass is before the point. | admitted order |
| The propagation sees the final set, with the file tier deliberately outside its view (5531–5560) | `Components` data flow, and `before: [ResolvedPhase]`. The comment block was moved verbatim above `PROPAGATE_SCOPE`. | `s1719_the_anchors` |
| `withdraw-compiler-supplied-scope` before the propagation, so the withdrawn mark seeds nothing (5636–5638) | `Components` data flow | admitted order |
| `scope-seeds` before the withdrawal (the base order) | `Components`: `scope-seeds` reads it and the withdrawal writes it | admitted order |
| The role pass and the propagation write disjoint fields, so their order is free (5756–5761) | **Not anchored.** Both read and write `Components`, so the list order holds. The comment was moved verbatim above `ROLE_SCOPE`. | no anchor (`s1719_the_anchors` counts 3) |
| `withdraw-runtime-contradicted-scope` after `role-scope`, before `--exclude-scope` (5790–5795) | `Components` data flow | admitted order |
| `retier` before the second `--tier` (5800–5803) | `Components` data flow | admitted order |
| Boot-library edges after the scope passes, before orphan classification (5812–5815) | `Components` and `Relationships` data flow | admitted order |
| Bootstrap scope before the absent-edge typing (5838–5842) | `Components` data flow (`absent-edge-types` reads it) | admitted order |
| The resolved phase after the propagation, before the CI and test scope (5985–5989) | `after: Point(ResolvedPhase)`, and `Components` data flow | `s1719_the_resolved_phase_point_binds` |
| The test scope after the file tier and the propagation, before `--exclude-scope` (6027–6032) | `Components` data flow | admitted order |
| `inherit-nested-scope` after every pass that scopes a container (6043) | `Components` data flow | admitted order |
| `--exclude-scope` after the propagation and the file tier, before orphan classification (6062–6105) | `Components` and `Relationships` data flow. The comment block was moved verbatim above `TIER_FILTER`. | admitted order |
| The two filters commute (6111–6112) | **Not anchored;** list order | no anchor |

**Found while reading, not in R7:** `scope-seeds` computes the root selection before `withdraw-compiler-supplied-scope` runs, as the base did. The withdrawal changes lifecycle scopes and edge types, not which component is the root, so swapping them would probably change nothing. But that is a claim about `select_root`'s inputs that nothing here measures, so the base order is kept, by data flow.

**Anchors: 3,** each with its reason in the pass's doc comment (`s1719_the_anchors` asserts the count):
- `root-contents-verdict` `after: ClosureJoin`;
- `propagate-scope` `before: ResolvedPhase`, which the data flow also implies. It is kept because it states the constraint the code's comment measured;
- `resolved-phase` `after: ResolvedPhase`.
