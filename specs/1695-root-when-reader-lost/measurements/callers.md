# Where the rule ladder is consulted, and what a lost-reader record carries (FR-004, FR-005)

At `main` `b3f0b0a0`.

## The 11 places

| Place | Component list | What it does with the answer |
|---|---|---|
| `cli/scan_cmd.rs` `warn_if_root_heuristic_outranked` (called at `:4181`, or `:5461` for a Nix closure) | the scan's | logs a warning naming the pick and the projects not chosen |
| `cli/scan_cmd.rs` `apply_root_cpes` (called at `:5511`) | the scan's | puts `--root-cpe` values on the chosen main module |
| `cli/scan_cmd.rs:5603` | the scan's | seeds the reachable set used by the scope passes |
| `generate/cyclonedx/metadata.rs:866` | the artifacts' | `metadata.component` and the root-selection record |
| `generate/spdx/document.rs:500`, `annotations.rs:889` | the artifacts' | the described package and the record |
| `generate/spdx/v3_document.rs:589`, `:1027`, `v3_annotations.rs:894` | the artifacts' | the root element and the record |
| `generate/openvex/mod.rs:169` | the artifacts' | the product |
| `generate/graph_completeness/document.rs:80` | the artifacts', after an operator override drops or demotes main modules | the root the reachable set starts from |

All take the scan's one component list, or the artifacts built from it. Annotations on components survive to each: the override path clones components, and the internal scan-root flag already reaches every one of them this way. With the same list and no other input that differs between them, the 11 reach the same answer on one scan today.

The archive merge (`scan_fs::archive::descend`, `scan_cmd.rs:4096`) is the last step that adds lost-reader records; the first selection runs at `:4181`.

## `--split`

Each split document is built from the components reachable from one subproject (`generate/split.rs::project_for_root`) and emitted through the same emitters. Its root is chosen by the ladder: the subproject's main module is the only one in the projection, so the single-project rule picks it, and no record is written. Measured on the reproduction with a second cargo project (`h-split.roots.json`): two documents, each rooted at its cargo crate, record absent, C255 present.

So a mark on a subproject's main module would take the root of its own split document away. The projection must not carry the mark.

## Which records carry a file

| Reason | Kind | File |
|---|---|---|
| `unsupported-lockfile-version` (npm) | known gap | always: the lockfile, relative to the scan root; `<archive>!/<member>` inside an opened archive |
| `unsupported-lockfile-version` (cargo) | fatal | no record: the scan stops |
| `undeclared-fact` | failure | never |
| `registration-failed` | failure | never |
| `input-unavailable` | ran without an input | never |
