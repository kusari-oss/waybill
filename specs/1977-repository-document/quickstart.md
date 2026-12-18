# Quickstart: checking spec 1977 by hand

## The subject and its licence (US1, US2)

Run in a clean clone of a repository with several projects, for example caliptra-sw with submodules:

```sh
waybill sbom scan --path <clone> --format cyclonedx-json,spdx-2.3-json,spdx-3-json \
  --output cyclonedx-json=r.cdx.json --output spdx-2.3-json=r.spdx.json --output spdx-3-json=r.spdx3.json
jq '.metadata.component | {name, version, purl, licenses}' r.cdx.json
jq -r '.metadata.properties[] | select(.name=="waybill:source-checkout") | .value' r.cdx.json
jq '.packages[] | select(.SPDXID == ($r)) | {downloadLocation, licenseDeclared}' --arg r "$(jq -r '.documentDescribes[0]' r.spdx.json)" r.spdx.json
```

Expect `pkg:github/chipsalliance/caliptra-sw@8a529ebc85635c440c617d2bdcf4b31d4f5c8eb7`, `Apache-2.0`, `{"commit":"8a529eb…","licence-files":[{"licence":"Apache-2.0","path":"LICENSE"}],"state":"clean"}`, and `downloadLocation` `git+https://github.com/chipsalliance/caliptra-sw.git@8a529eb…`.

Touch a tracked file and scan again. Expect `@0.0.0` and `"state":"modified","differences":{"modified":1}`. Then restore it.

## Submodule files (US3)

```sh
jq '[.. | objects | select(.properties?) | .properties[] | select(.name=="waybill:orphan-reason") | .value] | group_by(.) | map({(.[0]): length}) | add' r.cdx.json
```

Expect no `unowned-binary` or `unowned-archive`. The binaries are nested under the two `pkg:github/chipsalliance/caliptra-rtl@…` components.

## Office documents (US4)

Expect no component named `Caliptra_TestPlan.xlsx`, and no `waybill:archives-not-opened` entry for it.

## Git crates (US5)

With `~/.cargo/git/checkouts` populated (for example by building the tree once):

```sh
jq -r '.components[] | select((.purl//"")|test("vcs_url")) | [.name, ([.licenses[]?.expression // .licenses[]?.license.id]|join(" ")), ([.properties[]? | select(.name=="waybill:host-cache-facts") | .value]|join(""))] | @tsv' r.cdx.json
```

Expect 10 of the 19 rows with a licence and C340. With `CARGO_HOME` pointed at an empty directory, expect none.
