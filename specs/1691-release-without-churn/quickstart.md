# Quickstart: verifying spec 1691

1. **Records:** `measurements/version-sites.md` (FR-001, FR-003), `measurements/release-inputs.md` (FR-002), `measurements/experiment.md` (FR-004).
2. **Bump experiment:** `cargo nextest run -p waybill --test version_placeholder` (goldens identical at two versions).
3. **One version per build, real version in real output:** the same test file.
4. **Development version and ordering:** `cargo nextest run -p waybill --test version_development`.
5. **Hand check:** `cargo build -p waybill && target/debug/waybill --version` on this branch prints `0.20.1-dev`; in a `git worktree` at `v0.20.0` built with this feature's `build.rs` it prints `0.20.0`; in `git archive HEAD | tar -x -C <dir>` it prints `0.20.0`, also when `<dir>` is inside another git repository.
6. **Changelog check and release gates:** `cargo nextest run -p waybill --test release_gates`.
7. **Bump touches three files:** `./scripts/release-bump.sh 0.99.0 && git status --short` lists `Cargo.toml` and two lockfiles; then `git checkout` them.
8. **Gate**, default features (run clippy first).
9. **Corpus goldens:** dispatch `public-corpus.yml` on the branch; 87 of 87 identical.
10. **Mutations:** `python3 -I -B specs/1691-release-without-churn/measurements/mutate.py <out>`.
