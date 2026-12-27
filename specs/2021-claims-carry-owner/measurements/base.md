# Spec 2021 base, main 1dc3da805 (after #2212's fix), 2026-12-27
waybill sbom scan --image {ruby:3.3-slim,node:22-slim} --no-deep-hash --format cyclonedx-json [--profile bsi-tr-03183]
ruby  plain 1122 (deb 82, gem 132, generic 105, file 803)   bsi 1841 (generic 1541, file 86)
node  plain 1107 (deb 88, npm 175, generic 8, file 836)     bsi 1820 (generic 1484, file 73)
BSI nested executable children: ruby deb 75 parents / 1436 children; node deb 81 / 1476 (+1 generic parent, 1 child)
gem (132) and npm (175) components: 0 nested children under BSI (#2208).
deb/gem/npm PURL sets identical plain vs bsi, both images.
pkg:golang 0, /nix/store 0 in all four (host leak gone).
--path on the flattened rootfs: same, except npm 2 (npm self-root skipped in --path mode, feature 005).
