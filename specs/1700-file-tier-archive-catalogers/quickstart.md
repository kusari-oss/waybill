# Quickstart: adding a resolved-phase cataloger

A cataloger that reports what the rest of the scan did not account for runs in the resolved phase.

1. Implement `Cataloger` and return `Phase::Resolved` from `phase()`. Register with `ReaderRegistration::no_walk`.
2. In `finalize`, read `ctx.resolved` (the components in hand and the accounted paths) and return `CatalogOutput::default().with_components(..)`, plus any facts you have declared.
3. Add it to `builtin::RESOLVED_CATALOGERS`. It runs at both points, after the scan's passes and after each opened archive's scan, with no other edit.

Check:

```sh
cargo nextest run -p waybill --test file_tier_archive_catalogers --color never
cargo nextest run -p waybill --test cataloger_reachability --color never
```

Then run the full gate (`./scripts/gate.sh ... prepr -- ./scripts/pre-pr.sh`) with default features.
