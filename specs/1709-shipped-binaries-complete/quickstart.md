# Quickstart

```sh
cargo nextest run -p waybill --test shipped_binaries_complete
# Baselines were saved at the base commit:
WAYBILL_UPDATE_SHIPPED_BINARIES_COMPLETE=1 cargo nextest run -p waybill --test shipped_binaries_complete
```

On the ROCm SDK, measured in the fixture repository's CI. Before and after, compare:
- the number of components with `waybill:evidence-kind` `dynamic-linkage` (24 → 13 predicted);
- the number of static-library components (0 → 822);
- the number of components sharing a `file-sha256` (79 → 36).
