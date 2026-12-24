# Specify time (2026-12-23)

Main `a1e1f7d` (debug, macOS arm64). `probe.sh` output verbatim.

```text
== alias
  pkg:npm/waybill-fixture-app@1.0.0 reason= files=["."]
  pkg:npm/waybill-fixture-exact@1.4.0 reason=workspace member; no lockfile-resolved version files=["package.json"]
  pkg:npm/waybill-fixture-y reason=workspace member; no lockfile-resolved version files=["package.json"]
  pkg:npm/waybill-fixture-z reason=workspace member; no lockfile-resolved version files=["package.json"]
  C104=partial  C255=-
== standalone
  pkg:npm/waybill-fixture-app@1.0.0 reason= files=["."]
  pkg:npm/waybill-fixture-dep reason=workspace member; no lockfile-resolved version files=["package.json"]
  C104=partial  C255=-
== two-locks
  pkg:npm/waybill-fixture-app@1.0.0 reason= files=["."]
  pkg:npm/waybill-fixture-pad@1.3.0 reason= files=["package-lock.json"]
  C104=complete  C255=-
== yarn-only
  pkg:npm/waybill-fixture-app@1.0.0 reason= files=["."]
  pkg:npm/waybill-fixture-pad@1.2.0 reason= files=["yarn.lock"]
  C104=complete  C255=-
```
