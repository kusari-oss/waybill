# Research: The project's GHC without the closure

Date: 2026-12-01. Code references are to branch `1678-compiler-without-closure`, based on main `d1c1380e`. User Story 1's probe (FR-001) re-measures each counted claim below before behaviour changes. Anything below that is not a measurement is labelled as a decision or an inference.

## R1. Where the project compiler enters today

**Finding (code read):** one value, `ResolveOptions::compilers: Option<ClosureCompilers>` (`haskell_packages/mod.rs:521`), set only from the closure (`scan_cmd.rs:4820-4836`). It is consumed at:

| Site | Needs | Closure-only after this feature? |
|---|---|---|
| `enrich`, `mod.rs:1117-1128`: `project_in_table` narrows `boot` and feeds `compiler_version` → `apply_compiler_version` (C218) | a release + a system | **No**: the hook for this feature |
| `scan_cmd.rs:5125`: `exact_boot` for the closure identity pass | a release | Yes (closure tier) |
| `closure_identity::reclassify` (`closure_identity.rs:984, 1118`) | per-member releases | Yes |
| `resolve::boot_library_edges::apply` (`scan_cmd.rs:5650`), gated on `nix_closure` `Some(Ok)` | releases + store paths (spec 1674) | Yes |
| `resolve::bootstrap_boot_scope::apply` (`scan_cmd.rs:5671`), same gate | bootstrap releases | Yes |
| C219/C249 rendering (`scan_cmd.rs:6197-6211`) | the whole `ClosureCompilers` | C219 gains a non-closure shape (R9); C249 stays closure-only |
| `boot_set`/`candidate_series` (`mod.rs:2129/2181`): series read textually from `flake.nix` | series names | Unchanged; still the union fallback |

**Decision:** the feature changes only the first row and C219. Spec 1653's edges and spec 1674's whole set need store paths and stay closure-only. Boot libraries versioned without the closure get no C247 and no edges. That matches today's non-closure documents and is outside FR-003/FR-004.

## R2. Precedence and closure byte-identity

**Decision:**
- When `--nix-closure` produced a closure (`nix_closure == Some(Ok(_))`), neither new source runs. `opts.compilers` is used exactly as today, and C219 is built by `ClosureCompilers::document_value` unchanged. This makes FR-010 true by construction, not by testing.
- Otherwise the Stack source runs first, and `enrich` then receives the eval release for components the Stack source did not version.

**Rationale:**
- FR-002's precedence is closure > Stack (for governed packages) > eval.
- `enrich` acts only on versionless components (`is_enrichable`, `mod.rs:889`), and its disagreement loop skips boot libraries (`mod.rs:1158`). So a Stack-versioned boot library is untouched by the later pass without any new guard.
- **Alternatives rejected:**
  - Running the Stack source under the closure and deferring to it: this would add a C219 key or a reason to closure documents.
  - A single merged pass: Stack must also work with no `flake.lock`, where `enrich` returns `NoLockfile` before reading anything.

## R3. The Nix evaluation source

**Finding (code read):** `versions_expr` (`eval/invoke.rs:335`) evaluates `pkgs = (builtins.getFlake "github:NixOS/nixpkgs/<rev>").legacyPackages.<system>; hp = pkgs.haskellPackages;`. That is nixpkgs at the pinned revision, never the scanned flake. Its result is a name → version map consumed at `mod.rs:999-1015`, before `boot_set` is computed.

**Decisions:**
1. **Which set.** `flake.nix` is read textually, as `candidate_series` already does:
   - Literal `haskell.packages.<name>` occurrences (`<name>` matching `is_safe_attribute_name`) are collected.
   - `haskell.packages.${…}` or a quoted interpolation means **not literal**.
   - Outcomes:
     - exactly one literal name gives that set;
     - more than one gives reason `several-package-sets` (spec edge case: no release, and the boot set stays the union of the named series as today);
     - non-literal gives `package-set-not-literal`;
     - none, with `haskellPackages` present in the text, gives `haskellPackages`;
     - none of either gives `package-set-not-named`.
   - Positive evidence is required for `haskellPackages`. This is a decision: a flake that builds through another framework would otherwise be assigned nixpkgs' default compiler, which is a guessed release (Principle IX).
2. **Same evaluation (FR-005).** The expression gains one attribute set beside the versions:

   ```nix
   compiler = if <set exists> then (tryEval <set>.ghc.version) else "absent";
   ```

   where `<set exists>` is `pkgs.haskell.packages ? <name>` for a named set, and `<set>` is `hp` for `haskellPackages`. The evaluation stays pure, pinned and literal in the system, and the name passes `is_safe_attribute_name` before interpolation (`argv_is_safe` unchanged). `Evaluator::evaluate_versions` returns `EvaluatedSet { versions, compiler }`; `SpyEvaluator` and the stub follow.
3. **Non-stock set (FR-006, clarified A).** A set that `pkgs.haskell.packages` lacks is defined by the repository's overlay. The outcome is reason `non-stock-package-set`, naming the set. Nothing is inferred from the name.
4. **Parsing the release.** The value must be `X.Y.Z` (`GhcRelease` rules). Anything else gives reason `release-unparseable`. Implementation finding (T008): `ghcHEAD`'s `9.13.20250101` has three numeric parts, so it parses as a release. The table has no such release, so it is reported as `absent-from-table`, which is also the more accurate statement: the compiler was identified, and the table has no data for it. A parsed release absent from the table is recorded as `absent-from-table` in `compilers`, and boot libraries stay `compiler-supplied`, as C219 already means for the closure.
5. **Degradation.** If `--nix-eval` is not passed, the reason is `not-requested`. With `--offline` it is `offline`; the tier already refuses, `mod.rs:963`. Any `DegradationReason` gives `evaluation-failed`, and C181/C174 keep the tier's own detail. A `tryEval` failure on `ghc.version` alone also gives `evaluation-failed`.

**Alternatives rejected:**
- A second `nix eval` call: FR-005 requires the same evaluation, and it would double the gate-1/gate-2 cost.
- Evaluating the scanned flake's `haskellPackages`: this breaks `scan_cmd.rs:678`'s contract and FR-006.
- Promoting a textual `ghc910` to `9.10.x`'s latest release: FR-002 forbids it.

**Addendum (measured 2026-12-01, `measurements/probe-before.md`).** The `haskellPackages` evidence can come from tooling alone. `hpack-hs-opentelemetry`'s flake names `haskellPackages` only for `fourmolu` and `proto-lens-protoc`, and builds through Stack. There, evaluation's 9.10.3 agrees with its Stack snapshot. In general, the textual rule cannot tell a project's build set from a tooling reference.

**Decision:**
- Keep the rule, because it is the evidence available without running repository code (FR-005).
- Make its basis visible: C219 records the set reference evaluated (`sets: ["haskellPackages"]` or the literal name) on the established shape as well as on the reasons.
- A Stack lock still wins for the packages it governs (FR-002), which covers this target.

Corpus census of the reference kinds (probe):
- `haskellPackages`: security-advisories, hs-opentelemetry (×2).
- `several`: haskell-language-server.
- `not-literal`: hs-temporal-sdk.
- no flake: aeson, lootbox (×2), ogmios (×2).

## R4. What a `stack.yaml.lock` sha256 covers (measured)

**Measurement (2026-12-01):** the `hpack-lootbox` corpus checkout's `stack.yaml.lock` records:
- `sha256: fe8926aaa3f05bb1a0a82551d2e221f267726fe73ac369d74f7b909d45b92fba`
- `size: 619391`
- `url: https://raw.githubusercontent.com/commercialhaskell/stackage-snapshots/master/lts/19/21.yaml`

`curl -sSL <url> | shasum -a 256` gave the same digest, and `wc -c` gave 619391. The file ends:

```yaml
resolver:
  compiler: ghc-9.0.2
```

(line 11,584 of the file).

**Conclusion:** the digest and size cover the raw bytes served, so verifying is one sha256 over the response body.
- US1 repeats this for every Stack-locked corpus target and for a `nightly-*` snapshot, and records where `compiler` sits when it is not under `resolver` (older snapshot layouts).
- The parser reads `resolver.compiler`, then a top-level `compiler`, and nothing else. A snapshot naming neither gives reason `snapshot-names-no-compiler`.

## R5. Which Stack compiler governs

**Decision (FR-007; verified against Stack's documentation in US1's `stack-rules.md` before tasks are cut):**
- **Governing file.** `stack.yaml` is the only file that governs by default, per directory. `stack-*.yaml` files are alternatives an operator selects with `--stack-yaml` or `STACK_YAML`, and are not read.
- **Order, for each `stack.yaml` that has a `stack.yaml.lock` beside it.** The first of these that applies:
  1. `compiler:` key: source `stack-compiler-key`.
  2. A compiler-only resolver, `resolver:` or its synonym `snapshot:` set to `ghc-X.Y.Z`: source `stack-compiler-resolver`. No retrieval.
  3. A **local custom snapshot file** (`resolver: snapshot.yaml`, as `hpack-lootbox` has) whose own `compiler:` key is set: source `stack-compiler-key`, with the file named. If it has no `compiler:`, the snapshot it extends is the locked remote one, which is step 4. `hpack-lootbox`'s `snapshot.yaml` has `resolver: lts-19.21` and no `compiler:` (read 2026-12-01).
  4. The locked remote snapshot's `resolver.compiler`, retrieved and verified (R4, R6): source `stack-snapshot`.
- **Without a lock.** Behaviour is unchanged (out of scope). Step 2 could apply, but the spec scopes #1790 to locked projects, and the reader's C151 text stays "no stack.yaml.lock fallback", which is then true.

**Inference to verify in US1:** that a custom snapshot file's `compiler:` overrides its parent's. This is Stack's documented semantics for snapshot `compiler:`.

## R6. Retrieval: what is fetched, and the safety bounds

**Decision:**
- The URL is the lock's `completed.url`.
- **Bounds:**
  - `https` only. Any other scheme gives reason `snapshot-unreachable`, with detail `scheme`.
  - Redirects follow `reqwest`'s default policy.
  - The body is capped at the lock's `size` (and at 16 MiB when no size is recorded). A body over the cap is aborted.
  - The sha256 must equal the lock's, or the reason is `snapshot-sha256-mismatch`. Nothing unverified is parsed.
- **Timeout:** `--nixpkgs-timeout-secs`, the Haskell retrieval budget, already the m926 one; its help text is widened. No new flag is added: `--offline` is the opt-out, and a verified digest is cached forever.
- **Cache:** `<root>/<sha256>.yaml`, where the root is `WAYBILL_STACK_SNAPSHOT_CACHE` or `~/.cache/waybill/stack-snapshots`.
  - Writes are atomic: temp file plus rename.
  - The digest is re-verified on read, so a corrupt entry is discarded, not trusted.
- **Offline:** a cache read only. A miss gives reason `offline`.

**Alternatives rejected:**
- A new `--no-stack-snapshot` flag: it adds surface for a single cached GET, and `--offline` already expresses "no network".
- Fetching from a fixed stackage host instead of the lock's URL: a URL-pinned custom snapshot would then be unservable, and the lock's URL is what Stack itself fetches.

**Security note:** the URL is repository-controlled, as `flake.lock`'s nixpkgs owner and repo are for m926. The bounds above limit what a hostile lock can do to one bounded, verified, non-executed GET.

## R7. The system for platform rows

**Decision:**
- Eval: the evaluation's own `outcome.system`, which is what the evaluated `ghc` is built for.
- Stack: the host's Nix-style double from `std::env::consts::{ARCH, OS}` (`x86_64-linux`, `aarch64-darwin`, `x86_64-windows`), which is the platform Stack would build for.
- `boot_table::is_windows` already accepts `-windows`/`-mingw32`. Only `Win32` depends on the system today (R4 of milestone 966).

## R8. Tier

**Decision (FR-004):** `apply_compiler_version` gains the source.
- Off the closure, it sets `sbom_tier = "source"`.
- On the closure, it leaves the tier alone, as today.

`resolve::closure_resolved_tier::retier` lifts only `design` → `build` for C218 (since #1791 the evaluated package is lifted from `source` too, but that branch requires C203 `exempt-evaluated-package`, which only the closure writes). So off-closure boot libraries stay `source`, with no change to `retier`.

A test asserts that a `source` C218 component without C203 is untouched by `retier`.

C218's catalog text changes from "a component carrying C218 is `build`" to "is `build` under `--nix-closure`, `source` otherwise".

## R9. Provenance: extending C219

**Decision:** C219 keeps its row and its `schema: 1`. Two optional keys are added, and both are present only on non-closure documents. Three keys that depend on the case come with them: `evidence` (the Stack file that named the compiler), `sets` (the named package sets, for the eval reasons), and `projects` (for disagreement). All are listed in `contracts/c219-project-compiler.md`. The two keys are:
- `source`: the closed enum `nix-eval`, `stack-snapshot`, `stack-compiler-key`, `stack-compiler-resolver`, or `null`.
- `reason`: the closed enum from R3, R4 and R6 when no compiler was established, otherwise absent.

The FR-008 refinement: the spec's `stack-snapshot` is split three ways so the value says what Stack evidence was read. The two extra values are decisions within FR-008's intent, not new behaviour.

**Applicability (non-closure):** C219 is emitted iff the nixpkgs-Haskell pass ran (C174) or a Stack lock governs at least one Haskell component. A cabal-only or lock-less Stack document stays byte-identical.

**Disagreement (FR-007, last paragraph):** when eval and Stack, or two Stack locks, name different releases, both are established. C219 `compilers` holds both, `project` is `null`, and `projects` lists each release with its source and evidence. There is no `reason`, because a reason means nothing was established. Per-component C218 still names each library's release.

**Why not a new row:** this is the same fact C219 records, which compiler the project's declarations take and whether the table has it. A second row would make a consumer read two places for one question, and it would be unset on closure documents in one and set in the other. C219's Principle V audit (966 R6) covers both keys: no native construct records which compiler a build used.

**Closure documents:** no `source` key. The catalog text says that an absent `source` means the closure, as in every C219 written before this spec.

## R10. Corpus impact and how each success criterion is verified

**Finding (code read):**
- Corpus scans run `--offline` with corpus-owned caches (`corpus_harness_195/harness.rs:243`, `cache.rs:140-240`).
- `--offline` refuses the eval tier, so **no corpus golden exercises the eval source**.

**Decisions:**
- **SC-001 and SC-002** are verified by a recorded local scan of the `haskell-security-advisories` checkout with `--nix-eval` and by osv-scanner 2.7.1 offline, in `measurements/after.md`, not by a golden.
- **The corpus's non-closure Nix-Haskell goldens** change only by C219 `{"reason":"not-requested",…}`. That is predictable, and the prediction is part of `probe-before.md`.
- **The Stack-locked corpus goldens** (`hpack-lootbox` ×2, `hpack-hs-opentelemetry` ×2, and any third target US1 finds) change in their boot libraries:
  - `cache.rs` gains `hydrate_stack_snapshots`: for each `stack.yaml.lock`, `curl` the URL, verify the sha256 and size, and write `<cache>/<sha256>.yaml`.
  - The harness sets `WAYBILL_STACK_SNAPSHOT_CACHE` to a corpus-owned directory.
  - The offline scan then reads a cache hit, and its result equals the online one.
  - A hydration failure is a loud infra error, as the nixpkgs package set's is.
- **Closure goldens:** byte-identical (R2).
- **SC-004:** `measurements/after.md` lists every changed component and the `probe-before.md` line that predicted it. Any mismatch blocks the PR.

## R11. Which components a Stack compiler versions, and the C151/C170 texts

**Decision:**
- **Governed components.** A component is governed by a lock when one of its `waybill:source-files` sits under a directory `lock_governed_dirs` returns for that lock (`haskell.rs:1631`, spec 1668), the rule that already decides which packages a lock pins.
- **Several locks.** A boot library declared under two locks with different releases is left versionless, with C170 `compiler-supplied`, and C219 lists both releases in `projects`. This is a decision: splitting one library into two components by compiler is what the closure does with derivation evidence (milestone 966), and here there is none.
- **Boot test without a release** (the C170/C151 correction when the snapshot is unavailable): a name in any release's table row, `boot_table::table().releases()` unioned. This mirrors the union fallback of `boot_set`, but from the committed table, because a Stack-only scan has no nixpkgs configuration to read.
- **C151 texts** (FR-009). New strings are added to the locked set in the catalog:
  - In the reader, a lock governs and the dependency is not pinned by the lock: `declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read`. The spec keeps non-boot snapshot versions out of scope, so this tells the operator exactly that.
  - A boot library the pass could not version: `supplied by the GHC the Stack snapshot names; compiler not established` (with C170 `compiler-supplied`; C219 `reason` says why).
  - `apply_compiler_version` removes C151 when it versions the library, as today.

## R12. Out-of-scope confirmations

- `with-compiler:` in `cabal.project` (cabal-only). US1 found one in the corpus, `haskell-aeson`'s `with-compiler: ghc`, which names no release. Nothing is filed.
- Non-boot Stack snapshot versions (spec Assumptions).
- GHC compiler advisories (#1707), and C249, which stays closure-only.
