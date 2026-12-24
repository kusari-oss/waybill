# Specify time (2026-12-24)

Base: spec 2000's head `ac836de`, debug, macOS arm64. `probe.sh` output verbatim (the warning lines carry ANSI codes, so read them in `after.md`).

```text
error: remote origin already exists.
== cmake-zlib (exit 0)
  cdx=pkg:generic/cmake-zlib@0.0.0
  spdx2.3 describes=pkg:generic/cmake-zlib@0.0.0 name=Waybill source scan (identity unavailable)
  spdx3 root=pkg:generic/cmake-zlib@0.0.0 name=Waybill source scan (identity unavailable)
  heuristic=-
== dpkg (exit 0)
  cdx=pkg:generic/dpkg@0.0.0
  spdx2.3 describes=pkg:generic/dpkg@0.0.0 name=Waybill source scan (identity unavailable)
  spdx3 root=pkg:generic/dpkg@0.0.0 name=Waybill source scan (identity unavailable)
  heuristic=-
== repo (exit 0)
  cdx=pkg:github/example/waybill-fixture-repo@0f1aee69fb5e877d3275ec2d9ad0fdda79bc2e9d
  spdx2.3 describes=pkg:github/example/waybill-fixture-repo@0f1aee69fb5e877d3275ec2d9ad0fdda79bc2e9d name=example/waybill-fixture-repo
  spdx3 root=pkg:github/example/waybill-fixture-repo@0f1aee69fb5e877d3275ec2d9ad0fdda79bc2e9d name=example/waybill-fixture-repo
  heuristic={"confidence":0.9,"heuristic":"repository-checkout"}
== image (exit 0)
  cdx=pkg:generic/image@sha256:088a69c39be47237955f04a2d375d0911ea03f9a8f344487d620673a5be62138@0.0.0
  spdx2.3 describes=pkg:generic/image@sha256:088a69c39be47237955f04a2d375d0911ea03f9a8f344487d620673a5be62138@0.0.0 name=image@sha256:088a69c39be47237955f04a2d375d0911ea03f9a8f344487d620673a5be62138
  spdx3 root=pkg:generic/image@sha256:088a69c39be47237955f04a2d375d0911ea03f9a8f344487d620673a5be62138@0.0.0 name=image@sha256:088a69c39be47237955f04a2d375d0911ea03f9a8f344487d620673a5be62138
  heuristic=-
```
