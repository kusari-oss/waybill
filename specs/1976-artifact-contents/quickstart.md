# Quickstart: check a crate's document against cargo

Needs `cargo` on `PATH` and a clone of `chipsalliance/caliptra-sw` (`caliptra-1.x`, `8a529ebc`) with submodules. Paths are examples.

## Ground truth

```sh
M=specs/1976-artifact-contents/measurements
$M/cargo_reach.sh caliptra-sw caliptra-rom /tmp/truth --target riscv32imc-unknown-none-elf \
  --no-default-features --features riscv,cfi
# caliptra-rom: 29 (normal,no-proc-macro), 39 (normal), 67 (normal,build), 220 (normal,build,dev)
```

## The ROM's document

```sh
waybill sbom scan --path caliptra-sw --split --format cyclonedx-json --output-dir /tmp/split \
  --cargo-build-args '-p caliptra-rom --target riscv32imc-unknown-none-elf --no-default-features --features riscv,cfi'
python3 -I -B $M/classify.py /tmp/split/caliptra-rom.cargo.cdx.json <whole document> /tmp/truth caliptra-rom
```

After this feature:
- the image row is `required`, and the proc-macro and build rows are `excluded` with `waybill:lifecycle-scope` `build`;
- the dev row is `excluded`/`development`;
- the other-targets and other-features rows are `excluded` with `waybill:build-inclusion` `not-needed`;
- the other-lockfile row is gone.

`waybill:cargo-build-configurations` lists the configuration as applied.

## Without a configuration

The same scan without `--cargo-build-args`:
- dev and build rows are scoped as above;
- other targets and features stay `required`, as today.

## Not applied

```sh
PATH=/usr/bin:/bin waybill sbom scan … --cargo-build-args '-p caliptra-rom'   # no cargo
```

The document lists the configuration with `"status": "not-applied", "reason": "cargo-not-found"` and is otherwise the scan without the option.

## #2052

The synthetic two-lockfile trees in `measurements/cases2020.md`: each project's split document holds only its own lockfile's `leaf`.
