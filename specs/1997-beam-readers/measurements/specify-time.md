# Specify time (2026-12-23)

Main `9eac1c5` (debug, macOS arm64). `probe.sh` output verbatim.

```text
== erl-umbrella
  pkg:hex/waybill_fixture_one@1.0.0 scope=required member=["apps/one/src"]
  pkg:hex/waybill_fixture_two@1.0.0 scope=required member=["apps/two/src"]
  edge pkg:hex/waybill_fixture_one@1.0.0 -> pkg:generic/kernel, pkg:generic/stdlib
  edge pkg:hex/waybill_fixture_two@1.0.0 -> pkg:generic/kernel, pkg:generic/stdlib
  C104=partial  workspaces-detected=["apps/one/src","apps/two/src"]
== mix-edges
  pkg:hex/waybill_fixture_app@1.0.0 scope=required member=["."]
  pkg:hex/waybill_fixture_json@1.4.0 scope=required member=["."]
  pkg:hex/waybill_fixture_lint_core@3.0.0 scope=required member=["."]
  pkg:hex/waybill_fixture_lint@2.0.0 scope=excluded member=["."]
  pkg:hex/waybill_fixture_plug@1.2.0 scope=required member=["."]
  pkg:hex/waybill_fixture_web@1.0.0 scope=required member=["."]
  edge pkg:hex/waybill_fixture_app@1.0.0 -> pkg:hex/waybill_fixture_lint@2.0.0, pkg:hex/waybill_fixture_web@1.0.0
  C104=partial  workspaces-detected=["."]
== rebar-nolock
  pkg:hex/waybill_fixture_app@1.0.0 scope=required member=["src"]
  pkg:hex/waybill_fixture_runtime@1.5.0 scope=required member=["."]
  pkg:hex/waybill_fixture_testdep@0.9.2 scope=excluded member=["."]
  edge pkg:hex/waybill_fixture_app@1.0.0 -> pkg:generic/kernel, pkg:generic/stdlib, pkg:hex/waybill_fixture_runtime@1.5.0, pkg:hex/waybill_fixture_testdep@0.9.2
  C104=partial  workspaces-detected=[".","src"]
== rebar-profile
  pkg:hex/waybill_fixture_app@1.0.0 scope=required member=["src"]
  pkg:hex/waybill_fixture_runtime@1.5.0 scope=required member=
  edge pkg:hex/waybill_fixture_app@1.0.0 -> pkg:generic/kernel, pkg:generic/stdlib, pkg:hex/waybill_fixture_runtime@1.5.0
  C104=complete  workspaces-detected=["src"]
```

## The tools' lockfiles, measured

- **rebar3 3.27.1 on Erlang/OTP 29**, a scratch project with `{deps, [{jsx, "3.1.0"}]}` and `{profiles, [{test, [{deps, [{meck, "0.9.2"}]}]}]}`. `rebar3 lock` and `rebar3 as test lock` both write `rebar.lock` with `jsx` only: the test-profile `meck` is never locked. A second project depending on `cowboy` 2.12.0 gives `cowboy` at level 0 and `cowlib`, `ranch` at level 1: the lock records a package's depth, not its parent.
- **mix.lock**, read from Phoenix's committed lock (`phoenixframework/phoenix` `mix.lock`): each `:hex` entry's sixth element lists that package's dependencies by name, with `optional: true|false`; 23 of its 40 entries list one or more (e.g. `plug` → `mime`, `plug_crypto`, `telemetry`; `jason` → `decimal`, optional).
