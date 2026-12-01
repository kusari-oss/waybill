# Record: overlay pins in the public Haskell corpus (US1)

- **Run:** 2026-12-01T05:27:38Z.
- **Probe:** `overlay_pins.py`, sha256 `19b6f5e405e7e15ebc828545a47d0132a9a78a4b7bfc36d50553b81384a3da9b`, run as `python3 -I -B`.
- **Raw output:** `overlay-pins.json`, sha256 `7b6286010f0c8897fc561650c394151f4ea1bf86efa13769527aeca49c49d96f`.
- **Re-run (T020+):** after `packagesFromDirectory` learned the filtered form (`directory = lib.sourceFilesBySuffices ./d [ ".nix" ]`). The output is again identical apart from the run date and probe hash; no public target uses that form.
- **Re-run (T020):** after the binding rule changed from the first to the last `name =` before a call (mutation M1 showed a binding after `let` was missed). The output is identical to the 05:00:44Z run apart from the run date and probe hash.
- **Inputs:** `inputs.md`. Per-target heads, nixpkgs revisions and the sha256s of each package set and golden are in the JSON.

## Controls (T003)

- **Positive.** The slacklinker clone at `72af26a7` yields exactly `nix/deps/slack-web.nix` (2.3.0.0, git) and `nix/deps/tmp-postgres.nix` (1.35.0.0, git). Both are reached through `packagesFromDirectory` inside `haskell.packages.${ghcVer}.override (oldArgs: { overrides = lib.foldr composeExtensions … [ … ] })`. This matches research R0.
- **Negative.** moat's `moat.nix` is cabal2nix-shaped and reached by `haskellPackages.${system}.${haskell}.callPackage ./moat.nix { }`, but outside any overlay binding, so it is not a pin. It is the project's own package. The overlay-context rule decides this; no name list is used.

**Two probe defects were found and fixed before the recorded run.** Both were found by reading the flagged files.

1. **Span ended too early.** An overlay lambda's span ended at the first `;` at its depth, so a `hfinal: hprev: let … in { … }` overlay (hs-temporal-sdk `nix/overlays/haskell/deps.nix`) ended inside its own `let` and marked its pin as outside an overlay. Now a `;` ends the span only when no `let` opened after the trigger is still open.
2. **Non-cabal2nix files matched.** `stdenvNoCC.mkDerivation` files (hs-temporal-sdk's prebuilt Go `temporal-cli` and `temporal-test-server`) were read as cabal2nix files. Now a file counts only if it is a function whose argument set names `mkDerivation` and it calls that argument bare (cabal2nix's own output signature).

Both rules carry into the reader (T009/T010). A third came from mutation testing (T020): a call's binding is the **last** `name =` before it. With the first, a binding right after `let` was missed by both the probe and the reader. The corpus has no such pin, so the counts are unchanged. A fourth rule: a `directory` value that filters one literal directory names it (research R1, "Added at implementation"). The corpus has no such use either.

## Per-pin table (T005)

The golden column is **waybill output**, read from the committed golden: the closure's built version for `nix-closure-*` targets. Every other column is read from the repository or the pinned package set.

| target | form | file | attribute | literal | src | overlay pin | package set | golden (waybill output) |
|---|---|---|---|---|---|---|---|---|
| nix-closure-slacklinker | packages-from-directory | `nix/deps/slack-web.nix` | slack-web | yes | git | **2.3.0.0** | 2.2.0.0 | `pkg:hackage/slack-web@2.3.0.0?vcs_url=…` |
| nix-closure-slacklinker | packages-from-directory | `nix/deps/tmp-postgres.nix` | tmp-postgres | yes | git | **1.35.0.0** | 1.34.1.0 | `pkg:generic/tmp-postgres@1.35.0.0`, **and** `pkg:hackage/tmp-postgres@1.34.1.0` |
| hpack-hs-temporal-sdk | call-hackage-direct | `nix/overlays/haskell/deps.nix` | thread-utils-context | yes | hackage | **0.4.1.0** | 0.3.0.4 | (no component of that name) |

The other nine repositories have no overlay pin. moat's own `moat.nix` is listed under unreached files below.

## Agreement counts

Comparable pins (a closure golden exists): **2**, both in slacklinker.

| source | agrees with the built version |
|---|---|
| overlay pin | **2 of 2** |
| package set | **0 of 2** |

For tmp-postgres the golden carries both: the built 1.35.0.0 as a closure member, and the package-set 1.34.1.0 on the declared component (`package.yaml`). That is #1763 inside a `--nix-closure` document.

## Misread counts (US1-3)

| case | count |
|---|---|
| non-literal version in a pin | 0 |
| `pname`/`pkg` differs from the attribute | 0 |
| several pins for one name | 0 |
| cabal2nix files not reached from an overlay | 1 (moat's `moat.nix`, the project itself) |

Out of scope, recorded only: 11 `callCabal2nix` calls sit inside overlays and take their version from a fetched `.cabal` that no static reader sees:

| target | `callCabal2nix` calls |
|---|---|
| hs-temporal-sdk | 8 |
| hs-opentelemetry | 2 |
| slack-web | 1 |

## Outcome (T006)

**A** (FR-004):

- Every comparable overlay pin agrees with the build (2 of 2; the deciding rows are slacklinker's two).
- Reachability was answered statically for every pin found (3 of 3 classified, 0 misread).
- No pin is a boot library (slack-web, tmp-postgres, thread-utils-context).

Under A the overlay version is used with C169 provenance (FR-005), and `confidence: static-read` (FR-005a) is not written.

**Caveat:** n = 2, both git-sourced and in one repository. No comparable public pin is Hackage-sourced, and the one Hackage-sourced pin (hs-temporal-sdk) has no closure to check against.

**Expected golden effect:** `nix-closure-slacklinker`'s declared `tmp-postgres` (1.34.1.0 → 1.35.0.0 with `vcs_url`), and `slack-web` gains overlay provenance. hs-temporal-sdk's golden holds no `thread-utils-context` component, so it should not move, unless the m985 walk reaches it once the pin is applied. T022 will show which.
