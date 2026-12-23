# Quickstart: JavaScript lockfile truth

Run from the repository root. `$S` is a scratch directory.

```sh
cargo build -p waybill-cli
M=specs/1992-js-lock-truth/measurements
$M/js-probe.sh target/debug/waybill $M/trees $S/head      # one row per tree
```

## What each row must show (SC-001–SC-004)

| Tree | After |
|---|---|
| `exact` | `waybill-fixture-exact@1.4.0` and the `=2.0.1` dependency at `2.0.1`; `^3.0.0`, `latest` and `4.x` versionless |
| `order-a`, `order-b` | the same components and edges; C104 `partial`; no `package.json` file component |
| `workspace` | as today, without the `package.json` file component |
| `two-yarn1`, `two-berry` | `waybill-fixture-a@1.0.0 -> waybill-fixture-shared@1.0.0`; no `dead-lockfile-entry` on `shared@1.0.0` |
| `two-pnpm` | the root `-> waybill-fixture-shared@1.0.0`; `a -> shared@2.0.0` |
| `member-pnpm` | the member `-> waybill-fixture-shared@1.0.0` |
| `member-npm` | the root `-> waybill-fixture-shared@2.0.0` only; the member `-> shared@1.0.0` |
| `exact-pip`, `two-npm`, `two-pnpm-swap` | byte-identical to base after masking |

## Read order, whole documents

Scan `order-a` and `order-b` in all three formats. Mask serial numbers, timestamps, content-addressed IDs and the two directory names, then sort with `LC_ALL=C` and diff. The diff must be empty.

## FR-004

Add a dependency to the `workspace` member that the root's lock does not hold. The document must have C104 `partial`, C105 `declared-dependencies-unresolved: 1 npm`, C115 naming the dependency, and npm's composition `incomplete`.

## Tests

```sh
cargo nextest run -p waybill-cli --test js_lock_truth --color never
cargo nextest run -p waybill-cli --lib version_requirement npm:: graph_completeness --color never
```
