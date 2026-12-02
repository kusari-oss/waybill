# Quickstart: verifying spec 1678

All fixtures are synthetic (`waybill-fixture-*`). Run from the repository root.

## 1. Measurement first (US1, FR-001)

```sh
python3 -I -B specs/1678-compiler-without-closure/measurements/probe.py \
  > specs/1678-compiler-without-closure/measurements/probe-before.md
```

For each public-corpus Haskell golden, the output records:
- versionless `compiler-supplied` components;
- how many are in the table for the project's compiler;
- how many are in the union only because of another series;
- the compiler each source names.

It also records the date and the sha256 of every input. Commit it before any behaviour change.

## 2. Nix evaluation (US2)

```sh
waybill sbom scan --root tests/fixtures/…/waybill-fixture-flake-hp --nix-eval \
  --format cyclonedx-json,spdx-2.3-json,spdx-3-json --output out/
```

Expect:
- `base` and `process` at the evaluated release's table versions, with C218 `ghc-X.Y.Z` and `waybill:sbom-tier = source`;
- `file-io` at the package set's version;
- C219 `{"source":"nix-eval",…}`.

The integration tests use a stub `nix` on `PATH`, so no real evaluation runs.

Variants:
- `haskell.packages.ghc<NNN>` gives that set's release.
- An overlay-only set name gives C219 `reason: non-stock-package-set`.
- With `--offline`, or without `--nix-eval`, boot libraries are versionless with C170 `compiler-supplied`, and C219 has `reason: offline` or `not-requested`.

## 3. Stack (US3)

```sh
WAYBILL_STACK_SNAPSHOT_CACHE=<seeded dir> waybill sbom scan --root …/waybill-fixture-stack-locked   # snapshot seeded by sha256; its URL is https://waybill-fixture.invalid/…
```

Expect `base@4.20.2.0` and `process@1.6.26.1` (lts-24.35, ghc-9.10.3), with C219 `{"source":"stack-snapshot",…}`.

Variants:
- `compiler: ghc-9.6.6` in `stack.yaml` gives that release, with no retrieval (a cache left empty is never read).
- `resolver: ghc-9.8.4` gives that release, with no request.
- A wrong-digest body gives `snapshot-sha256-mismatch`.
- `--offline` with an empty cache gives `offline`. With a seeded `WAYBILL_STACK_SNAPSHOT_CACHE` the versions are the same as online.

In every variant with a lock, no component's C151 contains `no stack.yaml.lock fallback`.

## 4. Closure unchanged (FR-010)

The existing `--nix-closure` fixtures and the five `nix-closure-*` goldens are byte-identical.

## 5. Gate and goldens

```sh
./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' \
  --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' \
  prepr -- ./scripts/pre-pr.sh
gh workflow run public-corpus.yml -f branch=1678-compiler-without-closure -f regen_goldens=true
```

Every changed golden component must match a line of `probe-before.md`, recorded in `measurements/after.md` (SC-004).

SC-001 and SC-002 are checked by a recorded local `--nix-eval` scan of the `haskell-security-advisories` checkout and an offline osv-scanner 2.7.1 run (research R10). The corpus runs `--offline`, so no golden exercises evaluation.
