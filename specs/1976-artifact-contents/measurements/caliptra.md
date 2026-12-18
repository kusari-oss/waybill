# caliptra-sw, measured at plan (2026-12-18)

`chipsalliance/caliptra-sw`, `caliptra-1.x` at `8a529ebc85635c440c617d2bdcf4b31d4f5c8eb7`, cloned with submodules. Scanned with main `786364723`; cargo 1.98.1 via `RUSTUP_TOOLCHAIN=1.98.1` (the tree pins 1.95 in `rust-toolchain.toml`; 1.95 is also installed here).

## Cargo's own reach (`cargo_reach.sh`)

`--target riscv32imc-unknown-none-elf --no-default-features --features riscv,<f>`; each invocation 0.16–0.41 s.

| Crate | `normal,no-proc-macro` | `normal` | `normal,build` | `normal,build,dev` | `normal,build,dev`, `--target all` |
|---|---|---|---|---|---|
| `caliptra-rom` (`cfi`) | 29 | 39 | 67 | 220 | 230 |
| `caliptra-fmc` (`cfi`) | 28 | 38 | 40 | | |
| `caliptra-runtime` (`fips_self_test,cfi`) | 41 | 54 | 57 | | |

The counts include the crate itself.

- **Default features:** `--target all` with default features (no configuration) gives 31 / 42 / 70 / 230 for the ROM.
- **`--all-features`** could not be measured. It failed offline (`failed to download cfg-if v0.1.10 … --offline was specified`): the cache has never held a crate that only `--all-features` needs.

## `cargo metadata` is not one crate's build

`cargo metadata --format-version 1 --locked --offline --filter-platform riscv32imc-unknown-none-elf --no-default-features --features caliptra-rom/riscv,caliptra-rom/cfi`:
- Following normal `dep_kinds` from `caliptra-rom` reaches **51** crates, where `cargo tree -p caliptra-rom` reaches 39. That is 12 extra (`arrayvec`, `asn1`, `caliptra-dpe*`, `chrono`, …) and 0 missing.
- The cause is feature unification: `cargo metadata` resolves every workspace member together, so features other members turn on change what the ROM's dependencies pull in. Only `cargo tree -p` (or a build) gives one crate's resolution.
- Its `dep_kinds` give `None` 1295, `build` 44 and `dev` 67 kinds, 29 of them with a `target` cfg; 31 packages are proc-macros (`targets[].kind`).

## The ROM's `--split` document today (`classify.py`)

318 cargo components besides the ROM, classified by the first cargo edge set (ROM's configuration) that reaches them:

| Row | Crates | Today's scope |
|---|---|---|
| image (`normal,no-proc-macro`) | 28 | required |
| proc-macros and what only they use | 10 | required |
| build edges | 28 | required |
| dev edges | 153 | required |
| other targets (`--target all`, same features) | 10 | required |
| other features, or not from this crate | 73 | 70 required, 3 excluded |
| pinned only by another lockfile | 16 | required |

This reproduces #2020's table:
- normal 39, counting the crate itself and the 10 proc-macro crates;
- build 28, dev 153, other targets 10;
- 89 none of these (73 + 16 here).

A version with `+build` metadata (`openssl-src@300.6.0+3.6.2`, `wasi@0.11.0+wasi-snapshot-preview1`) is percent-encoded in the package URL (`%2B`). Matching cargo's output to components must decode it; the first run of `classify.py` did not, and counted three such crates as missing.

**Other measurements:**
- **Coordinate collisions:** none of the three lockfiles pins one `name@version` twice, so cargo tree's `name vX.Y.Z (source)` lines map to components by name and version here.
- **Source spellings** in `cargo tree --format '{p}'`: none for crates.io, `(<path>)` for path crates, `(<url>?rev=<rev>#<short>)` for git crates. A proc-macro adds `(proc-macro)`.

## rustup and the network (`rustup_probe.sh`, rustup 1.29.3)

Download server pointed at a closed port:

| `rust-toolchain.toml` pins | default | `RUSTUP_AUTO_INSTALL=0` |
|---|---|---|
| an installed toolchain | runs, no network | runs, no network |
| a toolchain not installed | network (channel sync), fails | fails at once: "toolchain … is not installed" |
| an installed toolchain, a target not installed | network, fails | runs, no network |
| an installed toolchain, a component not installed | network, fails | runs, no network |

This is #771's "rustup network dance". With `RUSTUP_AUTO_INSTALL=0`, a cargo command in a pinned tree never reaches the network. A missing pinned toolchain is a clear, recordable failure.
