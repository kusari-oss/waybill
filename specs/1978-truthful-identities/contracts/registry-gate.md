# Contract: the registry gate (R5)

`scan_fs::registry::from_public_registry(purl: &Purl, source_type: Option<&str>) -> bool`

True only when all hold:
1. `purl.ecosystem()` ∈ {`cargo`, `npm`, `pypi`, `pub`};
2. the purl has no `vcs_url`, `download_url` or `repository_url` qualifier;
3. `source_type` is not one of `git`, `url`, `local`, `path`, `workspace`, `file`, `link`, `portal`.

**Asked by:**

| Site | When false |
|---|---|
| `scan_fs::supplier_from_purl` | no registry supplier (`crates.io`, `npmjs.com`, `PyPI`) |
| `scan_fs::external_refs_from_purl` | no registry `website` or `distribution` |
| `enrich::depsdev_source` key planning | not queried; C191 `not-queried:source-not-indexed` when online |
| `enrich::clearly_defined_coord` | no coordinate |

`cargo::from_crates_io(purl, st)` = `purl.ecosystem() == "cargo" && from_public_registry(purl, st)`. Its spec-1971 behaviour is unchanged (its tests stay).

Other ecosystems (maven, golang, nuget, gem, …) do not consult the gate; their behaviour is unchanged.
