# Contract: `--cargo-build-args`

```
waybill sbom scan --path <DIR> --cargo-build-args '<ARGS>' [--cargo-build-args '<ARGS>' …]
```

- **Repeatable.** Each value describes one crate's own build. There is no environment variable.
- **`<ARGS>`** is cargo's build arguments for one package, split on whitespace:

| Argument | Count | Meaning |
|---|---|---|
| `-p <name>`, `--package <name>`, `--package=<name>` | exactly 1 | the crate |
| `--target <triple>`, `--target=<triple>` | 0–1 | the target; `all` is refused |
| `-F <list>`, `--features <list>`, `--features=<list>` | any | comma-separated features, unioned |
| `--no-default-features` | 0–1 | |
| `--all-features` | 0–1 | |

- **Refused at parse** (exit 2, nothing scanned, the message names the argument): any other argument, a repeat where the table allows one, an empty value, or characters outside `[A-Za-z0-9_.+/:-]` in a name, target or feature.
- **Configuring one package twice** is refused after parsing (exit 1, before anything is scanned; one configuration per crate per scan, clarification 1).

## What it does

- **The run:** for each crate named `<name>` (in every cargo workspace in the scan), waybill runs four `cargo tree` commands (R1) in that crate's workspace directory, with `--locked --offline` and `RUSTUP_AUTO_INSTALL=0`, and without the scanner's own `RUSTFLAGS`, `CARGO_ENCODED_RUSTFLAGS`, `CARGO_BUILD_RUSTFLAGS`, `CARGO_BUILD_TARGET` or `CARGO_TARGET_<triple>_RUSTFLAGS` (the project's `.cargo/config.toml` still applies). Nothing is installed, fetched or written.
- **Where it applies:** where the crate is a document's starting point. That is its own `--split` document, and the whole document's walk from that crate (R5). Elsewhere the crate is reached as a dependency, and its dependent's build decides.
- **Scopes:**

| Crate | Scope |
|---|---|
| In cargo's `normal,no-proc-macro` set | Runtime |
| In `normal` only | Build, C62 `proc-macro` |
| In `normal,build` only | Build |
| In `normal,build,dev` only | Development |
| Reached by the document's walk only because the configuration was not used | C60 `not-needed`, C61 `cargo-configuration` |

- **Not applied:** the document says so in C338, and every other field is as it would be without the option. The exit status does not change.

## Examples

```
--cargo-build-args '-p caliptra-rom --target riscv32imc-unknown-none-elf --no-default-features --features riscv,cfi'
--cargo-build-args '-p caliptra-runtime --target riscv32imc-unknown-none-elf --no-default-features -F riscv -F fips_self_test,cfi'
```
