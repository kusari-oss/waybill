# Head against base (T019, T020), 2026-12-21

**Head binary:** the branch's working tree after T015, saved as `<scratch>/m1988/waybill-head`. **Base:** `32bbb97` (`before.md`).

## `cargo-host-probe.sh` (T019)

Base, then head:

```text
empty	waybill-fixture-dep: supplier=crates.io authors=- licences=- C340=-	waybill-fixture-git: supplier=- authors=- licences=- C340=-
warm-home	waybill-fixture-dep: supplier=Waybill Fixture Author authors=- licences=- C340=-	waybill-fixture-git: supplier=- authors=- licences=MIT C340={"cache":"cargo-git-checkout","fields":["licenses"]}
warm-cargo-home	waybill-fixture-dep: supplier=crates.io authors=- licences=- C340=-	waybill-fixture-git: supplier=- authors=- licences=MIT C340={"cache":"cargo-git-checkout","fields":["licenses"]}
image-warm-home	waybill-fixture-dep: supplier=Waybill Fixture Author authors=- licences=- C340=-	waybill-fixture-git: supplier=- authors=- licences=- C340=-
flag-warm-home	scan failed (the base has no --cargo-host-cache)
flag-warm-cargo-home	scan failed (the base has no --cargo-host-cache)
flag-image-warm-home	scan failed (the base has no --cargo-host-cache)
```

```text
empty	waybill-fixture-dep: supplier=crates.io authors=- licences=- C340=-	waybill-fixture-git: supplier=- authors=- licences=- C340=-
warm-home	waybill-fixture-dep: supplier=crates.io authors=- licences=- C340=-	waybill-fixture-git: supplier=- authors=- licences=- C340=-
warm-cargo-home	waybill-fixture-dep: supplier=crates.io authors=- licences=- C340=-	waybill-fixture-git: supplier=- authors=- licences=- C340=-
image-warm-home	waybill-fixture-dep: supplier=crates.io authors=- licences=- C340=-	waybill-fixture-git: supplier=- authors=- licences=- C340=-
flag-warm-home	waybill-fixture-dep: supplier=crates.io authors=Waybill Fixture Author licences=- C340={"cache":"cargo-registry-src","fields":["authors"]}	waybill-fixture-git: supplier=- authors=- licences=MIT C340={"cache":"cargo-git-checkout","fields":["licenses"]}
flag-warm-cargo-home	waybill-fixture-dep: supplier=crates.io authors=Waybill Fixture Author licences=- C340={"cache":"cargo-registry-src","fields":["authors"]}	waybill-fixture-git: supplier=- authors=- licences=MIT C340={"cache":"cargo-git-checkout","fields":["licenses"]}
flag-image-warm-home	waybill-fixture-dep: supplier=crates.io authors=- licences=- C340=-	waybill-fixture-git: supplier=- authors=- licences=- C340=-
```

- **Without the flag:** every head row is the empty row: `dep`'s supplier `crates.io`, no authors, `git` without a licence, no C340, in the directory rows and the image row alike (SC-001).
- **With the flag:** from a warm `HOME` and from a warm `CARGO_HOME`, `dep` keeps supplier `crates.io` and gains its author and C340 `cargo-registry-src`; `git` gains `MIT` and C340 `cargo-git-checkout` (SC-002). The image row is unchanged by the flag (SC-003).

## Whole documents, three formats (`check.py --pair`)

The probe's tree scanned `--offline` in all three formats:

| Pair | CycloneDX | SPDX 2.3 | SPDX 3 |
|---|---|---|---|
| base, empty `HOME` against head, empty `HOME` | equal | equal | equal |
| head: empty against warm `HOME` | equal | equal | equal |
| head: empty against warm `CARGO_HOME` | equal | equal | equal |
| head: empty against warm `HOME` with the flag (positive control) | differs | differs | differs |

The control differs in C340 and `git`'s licence, and the checker's authorship note shows the author reaching each format's own field: `[]` → `['Waybill Fixture Author']` in CycloneDX and SPDX 3, `['Person: Waybill Fixture Author']` in SPDX 2.3, the supplier `crates.io` throughout.

## The corpora's cargo targets (T020; SC-004)

The quality corpus's clones, `--offline`, all three formats, with the head binary:

| Target | head: empty against warm `HOME` | base empty against head empty |
|---|---|---|
| `rust-ripgrep` `0e8390a66fbc` | equal, all three formats | equal, all three formats |
| `rust-zizmor` `fb814d668745` | equal, all three formats | equal, all three formats |

On the base, the warm `HOME` changed 14 and 191 suppliers (`plan-time.md`). On the head it changes nothing, and the head's document is the base's empty-`HOME` document.

## The census of committed cargo trees (T021)

`census.sh` with the head binary, `empty` and `host`, then `census-diff.py` (32 tracked trees; this spec's new fixtures are untracked until the commit):
- **Head, empty against this machine's `HOME`:** 1 of 32 trees changed, `project_discovery/polyglot_nested_independent`, through Go's module cache (#2129). No supplier changes (0 authorship notes); on the base, 18 (`before.md`).
- **Base empty against head empty:** 0 of 32 trees changed.

**T021:** no committed baseline changed (T015), so none is regenerated.
