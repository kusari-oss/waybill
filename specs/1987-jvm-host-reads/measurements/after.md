# Head against base (T022), 2026-12-21

**Head binary:** the branch's working tree, built after T020's C146 fix, saved as `<scratch>/m1987/waybill-head`. **Base:** `07be8bf` (`before.md`).

## `gradle-cache-probe.sh`

| Row | Base | Head |
|---|---|---|
| empty | project, `dep` (design); C104 `partial` | unchanged |
| warm | `dep`, `leaf`; no project; `fresh`; C104 `complete` | **equals empty** |
| warm + `--gradle-host-cache` | (no such flag) | project → `dep` → `leaf`; `fresh`; C104 `partial` (the declaration stays design tier, research R2) |

```text
empty	components=[pkg:generic/waybill-fixture-app pkg:maven/org.waybill.fixture.ext/waybill-fixture-dep@1.0.0]	cache-freshness=[]	C104=partial | transitive-edges-unresolvable: maven
warm	components=[pkg:generic/waybill-fixture-app pkg:maven/org.waybill.fixture.ext/waybill-fixture-dep@1.0.0]	cache-freshness=[]	C104=partial | transitive-edges-unresolvable: maven
optin	components=[pkg:generic/waybill-fixture-app pkg:maven/org.waybill.fixture.ext/waybill-fixture-dep@1.0.0 pkg:maven/org.waybill.fixture.ext/waybill-fixture-leaf@1.0.0]	cache-freshness=[fresh]	C104=partial | transitive-edges-unresolvable: maven
```

**SC-001:** `jvm_host_reads::us1_default_gradle_scan_reads_no_host_cache` compares the three formats, normalized, for an empty `HOME`, a warm one, `GRADLE_USER_HOME`, and the test override alone. All four are equal.

Against main (T030): the probe tree scanned in all three formats by the base binary with an empty `HOME`, and by the head's with an empty `HOME`, a warm one and `GRADLE_USER_HOME`. `check.py --pair` finds each of the nine head documents equal to the base's of its format, except for the predicted C147 drop (`cache:missing-tool` → absent). Its positive control, the head's empty against its opt-in document, is reported as differing.

**SC-002:** `us2_the_opt_in_adds_and_records` checks:
- the project → `dep` → `leaf` edges;
- the `gradle-cache` elements, with `files-2.1`-relative paths;
- `leaf`'s `waybill:source-type` `transitive`;
- the subset rule;
- no `.gradle/caches` text in any format.

`us2_the_opt_in_keeps_unread_declarations` checks that C341 survives the opt-in.

## `edges-probe.sh`

| Case | Base | Head |
|---|---|---|
| tree-with-jar (control) | → child, `complete` | unchanged |
| tree-pom-no-jar (#2122) | no edges, `unknown` | → child, `complete` |
| host-no-flag | `dep` only, `unknown` | unchanged |
| host-flag (#2121) | `dep` only, `unknown` | `dep`, `child`; → child; `complete` |

```text
tree-with-jar	components=[waybill-fixture-child@1.0.0 waybill-fixture-dep@1.0.0]	dep-edges=[waybill-fixture-child@1.0.0]	dep-claim=complete
tree-pom-no-jar	components=[waybill-fixture-child@1.0.0 waybill-fixture-dep@1.0.0]	dep-edges=[waybill-fixture-child@1.0.0]	dep-claim=complete
host-no-flag	components=[waybill-fixture-dep@1.0.0]	dep-edges=[]	dep-claim=unknown
host-flag	components=[waybill-fixture-child@1.0.0 waybill-fixture-dep@1.0.0]	dep-edges=[waybill-fixture-child@1.0.0]	dep-claim=complete
```

**SC-003:** `us3_a_pom_in_the_tree_gives_edges_without_its_jar`, `us3_a_host_pom_gives_edges_under_the_flag` (the `host-repository` / `dependencies` elements, repository-relative) and `us3_without_the_flag_a_host_pom_gives_nothing` (whole documents equal to an empty `HOME`'s).

## Real trees with a synthetic cache (`synthetic-cache.sh`; SC-004)

| Tree | Head: empty against warm, no flag | Base empty against head empty | Head: flag's document against empty |
|---|---|---|---|
| solr `28c1bc1f9394` | **equal** | equal but C147: `cache:missing-tool,static:no-source-files` → `static:no-source-files` | 0 missing, 0 added |
| bitwarden `d817f6b4bf7c` | **equal** | the same C147 change | 0 missing, 0 added |

- **No-flag scans:** without the flag, neither tree's document depends on the cache (SC-004). Against the base, the only change is the predicted C147 drop.
- **What the opt-in adds on these trees: nothing.** Their Gradle components come from `gradle.lockfile` (tier `lockfile-only`, C146 `lockfile-only`), and the ladder's static tier finds no Groovy build file (`static:no-source-files`). So the cache has no seeds, on the base as on the head. C147 then says `cache:cache-miss`, which is accurate. The augmentation itself is shown on the fixtures (SC-002), not on these trees.
