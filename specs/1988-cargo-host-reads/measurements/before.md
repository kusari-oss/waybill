# Base (T001), 2026-12-21

- **Base binary:** main `32bbb97` (`cargo build -p waybill --bin waybill`), kept as `<scratch>/m1988/waybill-base`. Main's head when the branch was cut, and unchanged since (`git rev-parse origin/main` at plan time).
- **The probe's base output:** `specify-time.md` (two identical runs).
- **The census, the corpora's cargo targets, the bench fixture, and how each harness sets `HOME`:** `plan-time.md`.

## The census of committed cargo trees (T002)

`census.sh <base> <out> empty` and `census.sh <base> <out> host`, then `census-diff.py`: 32 committed fixture trees holding a `Cargo.lock` or `Cargo.toml` (`public_corpus/` excluded), scanned `--offline`, CycloneDX.

- **3 of 32 trees differ** between an empty `HOME` and this machine's:
  - `optional_dep/cargo` and `project_discovery/cargo_workspace_with_independent_neighbor`: 18 crates.io suppliers between them become the cached manifests' authors (for example `serde@1.0.229`: `crates.io` → `Erick Tryzelaar <…>, David Tolnay <…>`). Nothing else differs (`ok`, with notes only);
  - `project_discovery/polyglot_nested_independent`: Go module claims and C104's reason change, through Go's module cache (#2129, out of scope).
- **Predicted for the head:** the `host` run differs from the `empty` run only in the Go tree.
