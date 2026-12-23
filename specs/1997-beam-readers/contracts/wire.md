# Wire contract: spec 1997

| Where | Change |
|---|---|
| `waybill:workspaces-detected`, `waybill:workspace-member`, `--split` `source_dir` | an Erlang project is `<dir>`, not `<dir>/src` |
| dependency edges (all formats) | a `mix.lock` entry depends on the listed packages the lock holds |
| C115 | a `mix.lock` entry's non-optional dependency the lock lacks |
| components | a `rebar.config` profile dependency beside a `rebar.lock` that lacks it (design tier, the profile's scope) |

No new `waybill:*` field or value.
