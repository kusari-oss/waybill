# os-string builds in the corpus closures (FR-001)

Measured 2026-11-29. Captures: run 46351642592 (branch-only `closure-capture` job,
`nix derivation show -r` at the corpus pins, x86_64-linux). Probe:
`python3 -I -B os-string-builds.py <drv.json> --boot-tsv ghc_boot_libraries.tsv [--name <pname>]`.

| target | derivations | sha256 |
|---|---|---|
| moat | 1,749 | `898fcdd38aa235840cc2a76b9ee4048ef826a853ce8abe19efdfb3076c8744ab` (matches the recorded control) |
| shellcheck | 2,209 | `e2d8d769da1966075d38bd159f963887f9c417c2dcbf1916a59b2a1dcbcc38e7` |
| openai | 1,448 | `a810dc53c2d670084cdd65263222e7d890371568c99fc183771ad8259a32d01e` |

**Runtime membership: not measured.** `nix path-info -r --store https://cache.nixos.org`
failed on every target: with `--store`, nix tried to upload `.drv` files and got a 404.
Nothing below depends on it.

**Probe control (T004):** on the darwin stand-in from R1, the probe finds two
`utf8-string-1.0.2` builds, one by `ghc-9.10.3` and one by `ghc-binary-9.8.4`. That
reproduces R1.

## Builds

**moat and shellcheck**, which hold the same derivation:

```
BUILD 4p4fyvw7x8ndgsd0ywfyinbd461rdf0s-os-string-2.0.10.drv
  ghc: ghc-binary-9.8.4
  consumer: hashable@1.5.1.0  ghc: ghc-binary-9.8.4  (lgs9azv7…-hashable-1.5.1.0.drv)
compilers seen: ghc-9.10.3, ghc-binary-9.8.4
  ghc-9.10.3 ships os-string: 2.0.7
  ghc-binary-9.8.4 ships os-string: absent
hashable-1.5.1.0: lgs9azv7… (ghc-binary-9.8.4), lnjnx10b… (ghc-9.10.3)
```

**openai (control):**

```
BUILD 6khh0abx…-os-string-2.0.6.drv  ghc: ghc-binary-9.2.4  consumer: hashable@1.4.4.0 (ghc-binary-9.2.4)
BUILD y24vh9fv…-os-string-2.0.6.drv  ghc: ghc-9.6.6         consumer: hashable@1.4.4.0 (ghc-9.6.6)
  ghc-9.6.6 ships os-string: absent
```

## The goldens (waybill output, read only after the closure)

- On both moat and shellcheck, `hashable@1.5.1.0` is the only component with an
  edge to `os-string@2.0.10`.
- The project compiler's boot libraries (`filepath@1.5.4.0`, `directory`, `unix`,
  `process`) point to `os-string@2.0.7`, which is correct.
- `hashable@1.5.1.0` points to both `os-string@2.0.7` and `os-string@2.0.10`. That
  is the R1 union over its two builds.

## Verdict: none of (a), (b) as written; a fourth shape (d)

- **Not (a).** waybill attributes `os-string@2.0.10` to `ghc-binary-9.8.4`, and
  the closure agrees: it is the only build.
- **Not (b).** Every edge is a correct join for the build that contributes it. The
  project build of `hashable` reaches its own compiler's boot `os-string@2.0.7`,
  and the bootstrap build reaches `2.0.10`.
- **(d).** `os-string@2.0.10` is built only by the bootstrap compiler, which never
  links into the project. It is not a boot library, so spec 1671 doesn't mark it,
  and the bootstrap half of a twin (`hashable`) reaches it, so it reads as runtime.
- **openai is clean for the opposite reason.** GHC 9.6.6 ships no `os-string`, so
  the project compiler builds it too, and the component really is runtime.

**Proposed fix.** This is not yet applied and needs approval, because it extends
R6. A non-boot closure member whose builds were all compiled by a bootstrap
compiler (`ClosureCompilers.by_member` holds only bootstrap releases, none of them
the project's) gets `NotInArtifact` / `BootstrapCompiler`, as 1671 does for boot
libraries. The existing `type_artifact_absent_edges` then retypes
`hashable → os-string@2.0.10` as a build dependency. The decision is by compiler,
not by name (FR-003).

Not yet measured: how many other members have that shape. R3's sources without a
twin (shake, alex, filepattern, js-*, …) are mostly already `excluded`, so the
golden churn is predicted to be `os-string@2.0.10` alone. That is a prediction.

## FR-002 / T007

Not run. The proposed fix changes the scope of the target and leaves every
producer's edges as they are, so which producer emits `hashable → os-string@2.0.10`
doesn't change the fix. If (d) is rejected in favour of an edge change, T007 runs
first.
