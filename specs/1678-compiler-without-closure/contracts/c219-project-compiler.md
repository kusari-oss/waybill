# Contract: C219 `waybill:ghc-boot-libraries`, extended

Row unchanged: document-scope, a string holding a JSON object with sorted keys, `schema: 1`, `SymmetricEqual` across CycloneDX `metadata.properties[]`, SPDX 2.3 document annotation and SPDX 3 document `Annotation`.

## Closure documents: byte-identical (FR-010)

```json
{"compilers":{"ghc-9.10.3":"in-table","ghc-binary-9.8.4":"in-table"},"project":"ghc-9.10.3","schema":1,"system":"x86_64-linux","table":"2026-11-12"}
```

There is no `source` and no `reason`. **An absent `source` means the closure.**

## Non-closure documents (new)

Emitted iff the nixpkgs-Haskell pass ran (C174 present) **or** a `stack.yaml.lock` governs at least one Haskell component. Absent otherwise; cabal-only and lock-less documents are byte-identical.

Established, from evaluation:
```json
{"compilers":{"ghc-9.10.3":"in-table"},"project":"ghc-9.10.3","schema":1,"sets":["haskellPackages"],"source":"nix-eval","system":"x86_64-linux","table":"2026-11-12"}
```

Established, from Stack (`evidence` is relative to the scan root, `/`-separated):
```json
{"compilers":{"ghc-9.0.2":"in-table"},"evidence":"stack.yaml.lock","project":"ghc-9.0.2","schema":1,"source":"stack-snapshot","system":"x86_64-linux","table":"2026-11-12"}
```

Not established:
```json
{"compilers":{},"project":null,"reason":"not-requested","schema":1,"source":null,"system":null,"table":"2026-11-12"}
```
`non-stock-package-set` also carries `"sets":["<name>"]`; `several-package-sets` carries the names.

Several established (FR-007: Nix evaluation and a Stack lock, or two Stack locks, naming different releases). Both compilers are established and each versions the components it governs, so there is no `reason`. `projects` lists every established compiler, sorted by `(source, evidence)`:
```json
{"compilers":{"ghc-9.10.3":"in-table","ghc-9.6.6":"in-table"},"project":null,"projects":[{"evidence":"stack.yaml.lock","release":"ghc-9.6.6","source":"stack-snapshot"},{"release":"ghc-9.10.3","source":"nix-eval"}],"schema":1,"source":null,"system":"x86_64-linux","table":"2026-11-12"}
```

## Enums

- `source`: `nix-eval` | `stack-snapshot` | `stack-compiler-key` | `stack-compiler-resolver` | `null`.
- `reason`: see data-model `NoCompilerReason`. Present iff **no** source established a compiler.
- `projects`: present iff more than one distinct release was established; then `project` and `source` are `null`.
- Exactly one of `project`, `projects` or `reason` carries the outcome.
- `compilers` values: `in-table` | `absent-from-table` (unchanged).

## C218 and tier

C218 is unchanged in form (`ghc-X.Y.Z`). Under `--nix-closure` a C218 component is `waybill:sbom-tier = build` (spec 1650); otherwise it is `source` (FR-004).

## Tests that enforce it

- Parity: `assert_parity` on every US2/US3 fixture.
- Byte-identity: the closure fixtures and goldens.
- Mutation: dropping `source`, or emitting it on a closure document, fails a test.
