# Quickstart: spec 1997

    specs/1997-beam-readers/measurements/probe.sh target/debug/waybill "$(mktemp -d)"

Expected on the head: `erl-umbrella` `apps/one`, `apps/two`; `mix-edges` edges `web` → `plug`, `json` and `lint` → `lint_core`, `lint_core` not `required`; `rebar-profile` holds `waybill_fixture_testdep`, `scope=excluded`.
