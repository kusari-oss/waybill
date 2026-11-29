# Quickstart (spec 1671)

Re-run the measurement on any closure golden:

```sh
jq -r -f specs/1671-boot-library-scope-closure/measurements/boot-scope.jq \
  waybill-cli/tests/fixtures/public_corpus/nix-closure-moat/cdx.json | sort | uniq -c
```

After this feature, every `ghc-binary-*` row reads `excluded`, every project
compiler row reads `-`.

Run the feature's tests:

```sh
cargo nextest run -p waybill --test bootstrap_boot_scope
cargo nextest run -p waybill -E 'test(bootstrap_boot_scope)'
```
