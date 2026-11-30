# Quickstart: spec 1673

## Reproduce the measurements

```sh
# R5 (local): launcher and SYSTEM includes, Unix Makefiles
specs/1673-cmake-compile-edge-findings/measurements/launcher-probe.sh "$TMPDIR/lp"

# US1–US3 fixtures (Docker; pinned debian image, local-only sources)
specs/1673-cmake-compile-edge-findings/measurements/probe/run.sh "$TMPDIR/probe-1673"
python3 -I -B specs/1673-cmake-compile-edge-findings/measurements/probe/analyze.py "$TMPDIR/probe-1673"

# US5 (CI): pushing this branch triggers the temporary probe workflow
git push origin 1673-cmake-compile-edge-findings
gh run list --workflow msvc-probe-1673.yml --branch 1673-cmake-compile-edge-findings
```

## Check a story's verdict on main

```sh
cargo build --release
target/release/waybill sbom scan --path <materialised-source> \
  --cmake-build-tree <materialised-build> --format cyclonedx-json --output out.cdx.json
# US1: any dependsOn target that is not a component?
jq -r '[.components[]."bom-ref"] as $c | .dependencies[] | .dependsOn[]? | select(. as $t | $c | index($t) | not)' out.cdx.json
# C246 counts
jq -r '.metadata.properties[] | select(.name=="waybill:cmake-build-tree-coverage") | .value | fromjson' out.cdx.json
```

## Tests

```sh
cargo nextest run -p waybill --test cmake_compile_edges --color never
```

## Pre-PR gate

```sh
./scripts/gate.sh \
  --expect '>>> all pre-PR checks passed\.' \
  --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' \
  prepr -- ./scripts/pre-pr.sh
```

Before the PR leaves draft: delete `.github/workflows/msvc-probe-1673.yml`, and
record its run IDs in `measurements/us5-msvc.md`.
