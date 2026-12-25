# The probe on the head

`probe.py <waybill> <dir>`, 22 trees, `--offline`; `base.txt` is `d3e750f`, `head.txt` the head.

**Unchanged** (SC-001's controls): `pipfile-only`, `setup-literal`, `setup-computed` (spec 2012's), `pyproject-case`, `r-include-cycle` (both files are read under their own names, D1) and `uv-with-req`.

| Tree | Base | Head |
|---|---|---|
| `r-include` | nothing; `complete` | `base@1.0` runtime (D1: `unknown` takes its runtime includer's scope), `source-files` `requirements.txt`, `requirements/base.txt`, `requirements/dev.txt`; `dev@2.0` `dev` |
| `r-include-other-name` | nothing; `complete` | `pinned@1.0` runtime, `source-files` `deps/pinned.txt`, `requirements.txt` |
| `r-include-shared` | `devonly` only | `shared@1.0` runtime, with both includers among its files (D2: runtime wins) |
| `r-include-outside` | `in` only, nothing recorded | C341 `-r ../../outside.txt`, `path-outside-scan-root`; `outside.txt` not read |
| `r-include-missing` | `in` only, nothing recorded | C255 `nothere.txt`, `unreadable-entry` |
| `r-include-url` | `in` only, nothing recorded | C341 `-r https://example.invalid/reqs.txt`, `form-not-read` |
| `names` | `run`, `dev` | also `reuse`, `fixed`, `rbase`, `rprod` as C155 `unknown` with no CycloneDX `scope`, and `rdev` as `dev` |
| `names-constraints` | nothing; `complete` | `base` (`unknown`) and `rtest` (`test`); `requirements/pins.txt` (a `-c` target) and `requirements/constraints.txt` not read (D4) |
| `unknown-merge` | `both-runtime`, `both-dev` (`dev`) | `both-runtime` runtime, no label (D5); `both-dev` `unknown`, no scope; `only-unknown` `unknown` |
| `pylock-only`, `pylock-named` | nothing; `complete` | every package, C157 `pylock`, with hashes and a `distribution` reference from `sdist.url` |
| `pylock-sources` | nothing; `complete` | `idx` with its index as `pypi-source-url` and an edge to `dir`; `git` as `pkg:pypi` with a `vcs_url` and no credentials; `dir` as `pkg:generic/waybill-fixture-dir` with no version; `arch` as `pkg:generic`, `source-type` `url` |
| `pylock-bad-version` | nothing; `complete` | C255 `unsupported-lockfile-version`; `partial` |
| `pylock-unparseable` | nothing; `complete` | C255 `unreadable-entry`; `partial` |
| `pylock-with-req` | `alpha` with no version | `alpha@1.0.0`, `source-files` `pylock.toml`, `requirements.txt`, as with `uv.lock` |

## Gate

With `WAYBILL_REQUIRE_SPDX3_VALIDATOR=1`, on the head with `on_pip_dir`: `Summary [ 261.538s] 11771 tests run: 11771 passed, 63 skipped`, three doctest suites `ok`, and `>>> all pre-PR checks passed.` (`GATE_RESULT=pass`). The first gate, on the head with `**/*.txt`, failed one test (`predictions.md`, "Observed").
