# Stack's compiler-selection rules (T003)

Read 2026-12-01 from Stack's "stable" documentation. All pages returned HTTP 200. Quotes are verbatim.

| # | Rule | Quote | URL |
|---|---|---|---|
| 1 | `snapshot:` is the key; `resolver:` is its deprecated synonym. Exactly one is required. | "`resolver` (deprecated) and `snapshot` are synonyms." "One of these keys is required. More than one is prohibited." | <https://docs.haskellstack.org/en/stable/configure/yaml/project/> |
| 2 | A `compiler:` key in `stack.yaml` overrides the snapshot's compiler. | "Overrides the version of the compiler (and, implicitly, its boot packages) in the snapshot." (the `compiler` option; the same page says non-project options may be included in "a project-level configuration file (`stack.yaml`, by default)") | <https://docs.haskellstack.org/en/stable/configure/yaml/non-project/> |
| 3 | A snapshot may be a compiler only. | "Via a **compiler version**, for example: … `snapshot: ghc-9.10.3` … This snapshot specifies only a compiler version and, indirectly, its boot packages." | <https://docs.haskellstack.org/en/stable/topics/snapshot_location/> |
| 4 | A custom snapshot file may set `compiler:`, which overrides the compiler of the snapshot it extends. | "Overwrites the version of GHC (and, implicitly, its boot packages) specified in the snapshot (optional):" and "will be identical to `lts-24.43`, but instead use `ghc-9.10.2` and its boot packages instead of `ghc-9.10.3`" | <https://docs.haskellstack.org/en/stable/topics/custom_snapshot/> |
| 5 | A local custom snapshot file is used by name. | "If you put this in a `snapshot.yaml` file in the same directory as your project, you can now use the snapshot like this: … `snapshot: snapshot.yaml`" | same |
| 6 | The default project file is `stack.yaml`. Alternatives are chosen by `--stack-yaml` (or `-w`), which overrides `STACK_YAML`. | "Project-specific configuration options are valid only in a project-level configuration file (`stack.yaml`, by default)." `--stack-yaml`: "Default: `stack.yaml`", "Overrides: `STACK_YAML`" | project page; <https://docs.haskellstack.org/en/stable/configure/global_flags/>; <https://docs.haskellstack.org/en/stable/configure/environment_variables/> |
| 7 | The lock records `completed` `url`, `sha256` and `size` for every snapshot layer, including a remote layer under a local one. | "We need to encode information from *all* of these snapshot layers". `sha256` is "the file's SHA256 hash" and `size` is "the number of bytes in the file". | <https://docs.haskellstack.org/en/stable/topics/lock_files/>; snapshot_location page |
| 8 | Local snapshot files are mutable and are not pinned by the lock. | "are assumed to be mutable, so you are free to modify it." The lock is portable only "given that the used project packages and local snapshots are the same on those machines." | custom_snapshot and lock_files pages |

## Consequences for research R5

- Order 1 (`compiler:`), 2 (compiler-only `snapshot:`/`resolver:`), 3 (custom snapshot `compiler:`) and 4 (the locked remote snapshot) is confirmed by rules 2, 3, 4 and 7. FR-007 step 3 stays.
- Only `stack.yaml` governs by default (rule 6). `stack-*.yaml` files are not read.
- **The documentation is silent on two things**: whether Stack searches parent directories for `stack.yaml`, and precedence when `compiler:` and a compiler-only snapshot are both present. The second follows from rule 2 ("overrides … the snapshot"). Neither is relied on beyond that: waybill uses only the `stack.yaml` it already associates with a manifest (spec 1668's `lock_governed_dirs`).
- A local custom snapshot file is mutable (rule 8). Its `compiler:` is read from the file as it is in the scanned tree, which is the same file Stack would read; C219's `evidence` names it.

## Cross-check against a real lock (measured, research R4)

The `hpack-lootbox` corpus checkout uses `resolver: snapshot.yaml`. Its local `snapshot.yaml` has `resolver: lts-19.21` and no `compiler:`. Its `stack.yaml.lock` records the remote layer:
- `url`: `…/lts/19/21.yaml`
- `sha256`: `fe8926aa…5b92fba`
- `size`: 619391

The retrieved file matched both the digest and the size and names `ghc-9.0.2`. This is rule 7 in practice.
