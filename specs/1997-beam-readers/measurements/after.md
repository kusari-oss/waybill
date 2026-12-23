# The probe on the head (T011)

`probe.sh` with the head binary (debug, macOS arm64, 2026-12-23), row by row against `specify-time.md`:

```diff
2,3c2,3
< erl-umbrella	  pkg:hex/waybill_fixture_one@1.0.0 scope=required member=["apps/one/src"]
< erl-umbrella	  pkg:hex/waybill_fixture_two@1.0.0 scope=required member=["apps/two/src"]
---
> erl-umbrella	  pkg:hex/waybill_fixture_one@1.0.0 scope=required member=["apps/one"]
> erl-umbrella	  pkg:hex/waybill_fixture_two@1.0.0 scope=required member=["apps/two"]
6c6
< erl-umbrella	  C104=partial  workspaces-detected=["apps/one/src","apps/two/src"]
---
> erl-umbrella	  C104=partial  workspaces-detected=["apps/one","apps/two"]
10c10
< mix-edges	  pkg:hex/waybill_fixture_lint_core@3.0.0 scope=required member=["."]
---
> mix-edges	  pkg:hex/waybill_fixture_lint_core@3.0.0 scope=excluded member=["."]
15c15,17
< mix-edges	  C104=partial  workspaces-detected=["."]
---
> mix-edges	  edge pkg:hex/waybill_fixture_lint@2.0.0 -> pkg:hex/waybill_fixture_lint_core@3.0.0
> mix-edges	  edge pkg:hex/waybill_fixture_web@1.0.0 -> pkg:hex/waybill_fixture_json@1.4.0, pkg:hex/waybill_fixture_plug@1.2.0
> mix-edges	  C104=complete  workspaces-detected=["."]
17c19
< rebar-nolock	  pkg:hex/waybill_fixture_app@1.0.0 scope=required member=["src"]
---
> rebar-nolock	  pkg:hex/waybill_fixture_app@1.0.0 scope=required member=["."]
21c23
< rebar-nolock	  C104=partial  workspaces-detected=[".","src"]
---
> rebar-nolock	  C104=partial  workspaces-detected=["."]
23c25
< rebar-profile	  pkg:hex/waybill_fixture_app@1.0.0 scope=required member=["src"]
---
> rebar-profile	  pkg:hex/waybill_fixture_app@1.0.0 scope=required member=["."]
25,26c27,29
< rebar-profile	  edge pkg:hex/waybill_fixture_app@1.0.0 -> pkg:generic/kernel, pkg:generic/stdlib, pkg:hex/waybill_fixture_runtime@1.5.0
< rebar-profile	  C104=complete  workspaces-detected=["src"]
---
> rebar-profile	  pkg:hex/waybill_fixture_testdep@0.9.2 scope=excluded member=["."]
> rebar-profile	  edge pkg:hex/waybill_fixture_app@1.0.0 -> pkg:generic/kernel, pkg:generic/stdlib, pkg:hex/waybill_fixture_runtime@1.5.0, pkg:hex/waybill_fixture_testdep@0.9.2
> rebar-profile	  C104=partial  workspaces-detected=["."]
```

Every change is a decision: the `/src` directories go (D1); `mix-edges` gains its three edges and `lint_core` becomes `excluded` (`development`, `transitive`) (D2, R5); `rebar-profile` gains `waybill_fixture_testdep` with `rebar-nolock`'s scope and edge, and its C104 is no longer `complete` (D3). `mix-edges`' C104 becomes `complete`: its lock entries were unreachable before.
