# The probe on the head

`probe.py <waybill> <dir>`, 18 trees, `--offline`; `base.txt` is `1c7c432`, `head.txt` the head.

**Unchanged** (SC-001): `pipfile-with-lock` and `setup-not-setuptools`.

| Tree | Base | Head |
|---|---|---|
| `setup-literal` | nothing; `inputs-without-reader: python-setuptools`, `unknown` | subject `pkg:pypi/waybill-fixture-setup@0.3.0`, with edges to `a@unresolved`, `b@2.0` and `t@unresolved` (optional, the `test` extra); `declared in setup.py; …` |
| `setup-inline` | nothing | `inline@1.2` → `c@unresolved` |
| `setup-computed` | nothing | `comp@0.0.0-unknown`; C341 `install_requires` `form-not-read` |
| `setup-version-computed` | nothing | `vc@0.0.0-unknown` → `d`; C341 `version` |
| `setup-splat` | nothing | `splat@1`; C341 `install_requires`, `extras_require` (`**kw` may set them) |
| `setup-rebound` | nothing | `rebound@1`; C341 `install_requires` (a name bound twice) |
| `setup-with-pyproject` | `pp@1.0` → `f`; `inputs-without-reader` | the same, with setup.py's `install_requires` not used (a static `[project]` list) and no `inputs-without-reader` |
| `setup-dynamic-pyproject` | `dyn@2.0`, no dependency; `partial` | `dyn@2.0` → `dyndep@3.0`, from setup.py (`dynamic = ["dependencies"]`) |
| `setup-cfg` | nothing | `cfg@0.9` → `g`, `h`, `ct` (optional); `declared in setup.cfg; …` |
| `setup-cfg-only` | nothing; **`complete`** | `cfgonly@1.0` → `x@unresolved`; `partial` |
| `setup-cfg-attr` | nothing; **`complete`** | `attr@0.0.0-unknown`; C341 `version`, `install_requires` (`attr:`, `file:`) |
| `pipfile-only` | nothing; `inputs-without-reader: python-pipenv` | six packages: `pf@1.0` pinned, the rest `@unresolved` with `declared in Pipfile; no Pipfile.lock`, `pfdev` development; `[requires]` and `[[source]]` give nothing |
| `pipfile-bad` | nothing | C255 `Pipfile` `unreadable-entry` |
| `pipfile-category` | nothing | `sphinxish` optional, C122 `pipfile-category:docs` |
| `pipfile-lock-misses` | `locked@1.0` only; `notlocked` dropped unrecorded | also `notlocked@unresolved`, `declared in Pipfile; not in Pipfile.lock` |
| `pyproject-pipfile-lock` | `proj` → `direct` only; 2 orphans | `proj` → `direct`, `transitive` and `devtool` (FR-003a); no orphans |

## Gate

With `WAYBILL_REQUIRE_SPDX3_VALIDATOR=1`: `Summary [ 247.057s] 11783 tests run: 11783 passed, 63 skipped`, the doctest suites `ok`, and `>>> all pre-PR checks passed.` (`GATE_RESULT=pass`).
