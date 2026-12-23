# Quickstart: check spec 1993

```sh
cargo build -p waybill --bin waybill
specs/1993-component-names/measurements/probe.sh target/debug/waybill <scratch>/head
```

Read against `measurements/specify-time.md` (main):

- `helm-nover`: the chart, `waybill-fixture-withver@2.0.0`, `pkg:helm/example.invalid/waybill-fixture-nover` and the literal image; C104 `partial`, not `unknown`.
- `helm-placeholder`: no `__PLACEHOLDER_` component; C341 lists three `helm-image-templated` records; C105 holds `declarations-unread: 3 helm`.
- `gem-platform`: one `pkg:gem/waybill-fixture-native@1.17.2` with `waybill:gem-platforms` `["ruby","arm64-darwin","x86_64-linux"]`; `user -> native@1.17.2`; no `dead-lockfile-entry`; C104 as `gem-plain`.
- `pip-pyproject`, `pip-requirements`: the package URLs of `pip-plain`; no `@unresolved`; no dotted package URL.
- `archive-two`, `archive-three`: `pkg:generic/waybill-fixture-a@1.0.0` in both; no `pkg:generic/<n>@`.
- The controls (`helm-literal`, `gem-plain`, `pip-plain`, `archive-gem-meta`, `archive-requirements`, `archive-npm-noname`): equal to main after masking, apart from the helm reason strings (FR-010).

The suite form of the same checks: `cargo nextest run --workspace -E 'binary(component_names)'`.
