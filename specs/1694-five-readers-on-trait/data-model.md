# Data model

## CatalogContext (`catalog/mod.rs`)

| Field | Type | Filled by |
|---|---|---|
| `rpm` | `&'a RpmReaderConfig` | `context::rpm_config_from_env()` where the context is built |
| `go` | `&'a GoOptions` | `context::go_options_from_env()` where the context is built |
| `distro_version` | `Option<&'a str>` | `None` from callers; `read_all` runs the catalogers with a copy holding the value it read |

## GoOptions (`golang`)

| Field | Was |
|---|---|
| `no_proxy_fetch: bool` | `WAYBILL_NO_GO_PROXY_FETCH` |
| `warm_cache_mode` | `WAYBILL_WARM_GO_CACHE_MODE` (the raw value; parsed where it is today) |
| `warm_cache_concurrency` | `WAYBILL_WARM_GO_CACHE_CONCURRENCY` (raw) |

`WAYBILL_OFFLINE` stays read in the graph resolver (`measurements/environment.md`).

## Facts (`DECLARED_FACTS` 9 → 11)

| Id | Declared in | Type | Kind |
|---|---|---|---|
| `golang-scan-signals` | `golang/legacy.rs` | `GoScanSignals` | internal |
| `pants-go-build-files` | `pants_go/mod.rs` | `Vec<PathBuf>` | internal |

## Dispatcher (`finalize_all`)

`+ walked: HashMap<CatalogerId, Vec<PackageDbEntry>>`. For each cataloger whose `finalize` succeeds and whose facts are declared: output entries = walked entries, then returned entries. The map's remaining keys are returned to the caller.

## Flow

```text
read_all: read os-release → ctx' = ctx + distro_version
  pilot(ctx'): admit → registry (5 more through `pinned`) → walk → walker.finish() = walked
    finalize_all(.., walked): per cataloger, walked entries + finalize output
  read_all: take entries at today's lines; resolve SIGNALS and BUILD_FILES where they are read today
```

## SharedPilotOutput

Removed: `ipk`, `rpm`, `pants_go_build_files`, `golang_go_mod_paths`, `yocto_bbappend_paths`, `yocto_layer_conf_paths`, `yocto_bb_paths`. 10 → 3 fields (`catalog`, `maven_paths`, `go_binary_candidate_paths`).
