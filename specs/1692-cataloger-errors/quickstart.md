# Quickstart: checking this feature by hand

```sh
T=$(mktemp -d) && mkdir -p "$T/web" "$T/ok"
printf '{"name":"waybill-fixture-a","version":"1.0.0","lockfileVersion":1,"dependencies":{}}' > "$T/web/package-lock.json"
printf '{"name":"waybill-fixture-a","version":"1.0.0"}' > "$T/web/package.json"
cargo run -q -p waybill -- --offline sbom scan --path "$T" --format cyclonedx-json --output cyclonedx-json="$T/out.cdx.json"
```

Expect: exit 0; the existing "package-lock.json v1 unsupported" warning; in `out.cdx.json` a `waybill:cataloger-failures` property naming `npm`, `unsupported-lockfile-version` and `web/package-lock.json`; no `complete` dependency record for the root.

Fatal: put a `Cargo.lock` with `version = 9` in the tree. Expect a non-zero exit, the "unsupported Cargo.lock format version" message once, and no output file.

Tests: `cargo nextest run -p waybill --test cataloger_errors --test cataloger_reachability`, then the gate.
