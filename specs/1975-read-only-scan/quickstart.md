# Quickstart: check that a scan leaves its tree alone

Needs `go` (and `cargo`) on `PATH`. Paths are examples.

## The #2035 reproduction

```sh
# kubernetes hack/tools/golangci-lint at 0a80eebe: go.mod, go.sum, go.work
cp -R golangci-lint /tmp/t && cd /tmp/t && git init -q && git add -A && git commit -qm init
waybill sbom scan --path /tmp/t --format cyclonedx-json --output /tmp/out.json
git -C /tmp/t status --porcelain        # main: "?? go.work.sum"; after the fix: nothing
```

## A single module under --offline

Remove one needed `h1:` line from that module's `go.sum` (with `go.work` deleted), then scan with `--offline`. main adds the line back to `go.sum`; after the fix `git status` is clean and the classifier's summary line is the same.

## A stale Cargo.lock

```sh
cargo new --vcs git /tmp/c && cd /tmp/c && cargo generate-lockfile && git add -A && git commit -qm init
sed -i '' 's/^version = "0.1.0"/version = "0.2.0"/' Cargo.toml && git commit -qam bump
waybill sbom scan --path /tmp/c --format cyclonedx-json --output /tmp/c.json
git -C /tmp/c status --porcelain        # main: " M Cargo.lock"; after the fix: nothing
jq '[.components[] | .properties[]? | select(.name=="waybill:cargo-activation-evidence") | .value] | unique' /tmp/c.json
# after the fix: ["absent-lockfile-stale"] when the crate declares optional dependencies
```

## The debug check

```sh
WAYBILL_CHECK_SCAN_ROOT_UNCHANGED=1 target/debug/waybill sbom scan --path <tree> ...
# exit 4 and "the scan changed files under the scan root: …" if anything under <tree> changed
```

`cargo nextest run` sets the variable for every test through `.cargo/config.toml`.

## The probes

Each is in `specs/1975-read-only-scan/measurements/`; their arguments are in each script's header:
- `scan_probe.sh`: end-to-end scans, with every file hashed before and after;
- `optin_probe.sh`: the opt-in subprocesses;
- `go_scratch_probe.sh`: the scratch mechanism.
