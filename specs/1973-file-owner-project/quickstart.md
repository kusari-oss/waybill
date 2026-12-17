# Quickstart: checking spec 1973

## A crate and a Go module, each with its flake

```sh
# tree: tools/a/{Cargo.toml,Cargo.lock,flake.lock}, svc/{go.mod,flake.lock}, a root Cargo.toml workspace
waybill sbom scan --path tree --offline --format cyclonedx-json --output o.cdx.json
jq -r '.dependencies[] | select(.ref | startswith("pkg:cargo/") or startswith("pkg:golang/")) | {ref, dependsOn}' o.cdx.json
# each project names its own flake's root inputs
```

## Two locks, two revisions of one input

```sh
python3 -I -B specs/1973-file-owner-project/measurements/flake_edges.py o.cdx.json tree/a/flake.lock tree/b/flake.lock
# right N, wrong 0, missing 0
```

## caliptra-sw

```sh
specs/1973-file-owner-project/measurements/fetch_locks.sh /tmp/locks
python3 -I -B specs/1973-file-owner-project/measurements/flake_edges.py caliptra.cdx.json /tmp/locks/caliptra*.flake.lock
# right 17, wrong 0, missing 0
```

## A virtual workspace with requirements at its root

```sh
# tree: Cargo.toml [workspace], crate-a/, crate-b/, requirements.txt, dev-requirements.txt
waybill sbom scan --path ws --offline --format cyclonedx-json --output w.cdx.json
jq -c '.dependencies[] | {ref, dependsOn}' w.cdx.json
# neither crate depends on the requirements packages; the root does, and on the dev one too
```
