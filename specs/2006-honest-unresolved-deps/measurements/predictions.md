# Spec 2006: predictions, written before the full suite and the corpus runs

## What can change

The new rules apply only to a name that resolves to no component: the provides index, groups and C349 are reached only from a miss, and every such miss in pypi, deb and opkg is in C115 on the base. So a document with no pypi, deb or opkg C115 on the base does not change.

## Committed documents (not the corpus)

A census of the 406 committed CycloneDX documents under `tests/fixtures` (not `public_corpus`) finds one with pypi, deb or opkg C115: `cataloger_pass_hooks/dedup-deselect-opkg.cdx.json`. In it, `agetty` names `["libc","librt"]`. The tree has only `agetty`'s `.ipk`, with the status database deselected, so nothing provides either name.

Prediction:
- C115 is unchanged.
- C105 gains `declared-dependencies-unresolved: 2 opkg`, in all three formats.
- C104 stays `partial`.

## Tests that encode the old rule

- `generate::graph_completeness` `s1995_gem_is_counted_and_pypi_is_not`: pypi is counted now. Rewritten as `s2006_deb_gem_npm_opkg_pypi_are_counted`.
- `completeness_claims` `s1995_us1_pypi_is_not_counted`: `uv-c115` declares `waybill-fixture-missing` with no marker, and the lock lacks it. It is a real miss, so the tree is now `partial`, with `declared-dependencies-unresolved: 1 pypi`. Rewritten to assert that.
- `root_selector` `COMPONENT_KEYS`' list of added internal keys: the three new keys (already updated).

## Corpus goldens

Read from the committed goldens and the targets' inputs.

**`image-postgres16`, deb.** Read from the pinned image's `var/lib/dpkg/status` (`crane export`, digest `4c9405bd…`):

| Component | C115 today | Why each resolves now |
|---|---|---|
| `libpam-runtime`, `libpam0g`, `locales`, `postgresql-16`, `postgresql-common`, `ssl-cert`, `tzdata`, `ucf` | `debconf-2.0` (and `cdebconf`, `locales-all`, `lsb-base`) | each is a member of a group a directly installed member satisfies: `debconf (>= 0.5) \| debconf-2.0`, `debconf (>= 1.5.19) \| cdebconf`, `locales \| locales-all`, `sysvinit-utils (>= 3.05-4~) \| lsb-base` |
| `gpg-agent` | `pinentry` | `pinentry-curses \| pinentry`; `pinentry-curses` is installed |
| `libtext-charwidth-perl` | `perlapi-5.40.0` | provided by `perl-base`, which it also depends on directly |

Prediction:
- C115 leaves all 10 components.
- No edge is added: each provider edge repeats one the entry already has, and is dropped.
- C104 stays `partial` (`transitive-edges-unresolvable: generic, golang`).
- Nothing else changes, in all three formats.

**`pants-example-python`, `pants-example-django`, `pants-clojure-polyglot`, pypi.** Every C115 name is declared behind a marker the resolve excludes (the cached locks):
- `colorama; platform_system == "Windows"` / `sys_platform == "win32"`;
- `tomli; python_version < "3.11"`;
- `exceptiongroup>=1; python_version < "3.11"`;
- `importlib-metadata; python_version < "3.8"`;
- `pyyaml-ft>=8.0.0; python_version >= "3.13"`.

Prediction:
- Each C115 moves to C349 on the same component, written as the lock writes it.
- C104 stays `complete`.
- Nothing else changes.

**Every other target**: no pypi, deb or opkg C115 on the base, so unchanged.

## Quality targets (18)

The base binary's documents (`$S/m2006/qbase`) carry pypi, deb or opkg C115 only in `pants-backend-ai`, on 13 components. Every name is declared behind an environment marker in its locks:
- `backports.strenum`, `exceptiongroup`, `importlib-resources`, `backports-asyncio-runner`: `python_version <`;
- `jinxed`, `pywin32`, `pyreadline3`: Windows;
- `dataclasses`, `monotonic`, `typing`: old Pythons;
- `pyreadline`: Windows and old Python.

Prediction:
- `pants-backend-ai`: C115 leaves the 13 components and C349 takes their requirements. Its C104 stays `partial`, for its own reasons.
- The other 17 are identical.

## Bench

No measurable change *(inference, not measured)*. The added work is a lookup per name that missed, and the census above finds at most a few dozen misses per document.

## The full suite, against these predictions

`cargo nextest run --workspace --no-fail-fast` on the branch: `Summary [ 217.736s] 11710 tests run: 11709 passed, 1 failed, 63 skipped`. The one failure was `cataloger_pass_hooks::s1704_dedup_without_the_opkg_reader`, as predicted. Regenerated alone (`WAYBILL_UPDATE_CATALOGER_PASS_HOOKS=1`, that test only). In all three formats the only change is C105 gaining `declared-dependencies-unresolved: 2 opkg`. The three rewritten tests pass.

## Missed

`waybill:unresolved-declared-dep-count` (milestone 867's document-scope count of C115 names) was not named above. It changes wherever C115 does, in the corpus and in `pants-backend-ai` (`quality.md`).
