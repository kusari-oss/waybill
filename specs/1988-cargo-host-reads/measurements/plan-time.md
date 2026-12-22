# Plan-time measurements (main `32bbb97`, 2026-12-21)

Main's binary (`cargo build -p waybill --bin waybill` at `32bbb97`). Main has not moved since specify time, so `specify-time.md`'s probe output stands.

## Committed documents with a host-sourced cargo value

Every committed JSON fixture, CycloneDX and SPDX 2.3, for `pkg:cargo` components whose supplier is neither `crates.io` nor absent (`Organization: crates.io`, `NOASSERTION` or absent in SPDX):

| File | Count | What |
|---|---|---|
| `public_corpus/rust-ripgrep/cdx.json` | 1 | `shlex@1.3.0`, six authors' names |
| `public_corpus/rust-ripgrep/spdx-2.3.json` | 1 | the same, `Organization: comex <…>, …` |
| `subject_and_reach/projects/root-purl/o.spdx.json` | 1 | `waybill-fixture-app`, the scanned root crate: `Organization: waybill contributors`, from its own manifest in the tree. Not a host read |

`public_corpus/rust-ripgrep/spdx-3.json` carries the same string (an `Organization` element). `git grep -l host-cache-facts -- waybill-cli/tests/fixtures` gives 0.

## The corpora's cargo targets, empty against warm `HOME`

The quality corpus's clones (`~/.cache/waybill/quality-corpus/<target>/<pin>`), scanned `--offline --no-deep-hash` in all three formats, once with an empty `HOME` and once with this machine's `HOME` (`CARGO_HOME`, `XDG_CACHE_HOME` unset):

| Target | `pkg:cargo` components | Supplier not `crates.io` (empty `HOME`) | (warm `HOME`) | C340 |
|---|---|---|---|---|
| `rust-ripgrep` `0e8390a66fbc` | 60 | 0 | 14 | none |
| `rust-zizmor` `fb814d668745` | 450 | 0 | 191 | none |

With suppliers removed (`strip-supplier.py`: also serial numbers, timestamps, SPDX ids and SPDX 3 `Organization` elements), the empty and warm documents are equal in all three formats for both targets. The raw files differ (control).

**Not predictable crate by crate for CI:** of `rust-ripgrep`'s crates, 12 are pinned by waybill's own `Cargo.lock` at the same version, and all 12 take authors from this machine's cache, but the committed golden shows one (`shlex`). The runner's `registry/src` holds what its build compiled, which this machine does not reproduce.

## The bench's cargo fixture

`benchmark/source-tier/cargo-workspace-medium` (fixtures pin `891f634`), CycloneDX, deep hash on: 89,516 bytes with an empty `HOME` and with the warm one, no supplier other than `crates.io`. Its crates are synthetic.

## How each harness sets `HOME`

- `tests/public_corpus.rs`: inherits it. The workflow builds waybill first (`public-corpus.yml`, `cargo build --release -p waybill --bin waybill`).
- `xtask/src/quality/measure.rs` line 73: an isolated `HOME`.
- `xtask/src/bench/mod.rs`: inherits it.
- `tests/common/normalize.rs::apply_fake_home_env`: a fake `HOME` and an absent `CARGO_HOME`.
