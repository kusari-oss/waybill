# Quickstart: spec 1672

1. Capture (CI, branch only): dispatch `public-corpus.yml` on this branch; download
   the `closure-capture-{moat,shellcheck,openai}` artifacts into a fresh directory.
2. Probe:
   `python3 -I -B specs/1672-bootstrap-edge-merge/measurements/os-string-builds.py <dir>/moat.drv.json [<dir>/moat.path-info.json]`
   Then repeat for shellcheck and openai, and write the record.
3. FR-002 trace: run the stub-nix repro (memory `reference_stub_nix_closure_repro`)
   against the moat capture, and note which producer emits each `os-string` edge.
4. Fix per research R6. Run `cargo nextest run -p waybill --test bootstrap_only_reach`
   (it must fail on main), then the gate:
   `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`
5. Goldens: dispatch the regeneration and leave out the #1738 element. Diff with
   masking against the record.
