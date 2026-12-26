# Feature Specification: pip reads setuptools metadata and a Pipfile (#2076, #2125)

**Feature Branch**: `2012-setuptools-and-pipfile`
**Created**: 2026-12-25
**Status**: Draft
**Input**: Feature work, item 3, second half (the maintainer, 2026-12-25): Pipfile (#2125) and setup.py (#2076), with setup.cfg.

## Measured on the base (`main` at `1c7c432`)

`measurements/probe.py <waybill> <dir>`: 18 synthetic trees, scanned `--offline` (`base.txt`).

- **setup.py** (6 trees): no component. The document names `python-setuptools` under `inputs-without-reader` and says `unknown`.
  - Beside a `pyproject.toml` with `[project]`, the pyproject is read and setup.py is not, even when `[project].dynamic` lists `dependencies` (`setup-dynamic-pyproject`). There the document says `partial` and the dependencies are nowhere.
- **setup.cfg**: nothing reads it, and nothing records it.
  - `setup-cfg-only`, a `setup.cfg` with `[options] install_requires` beside a `pyproject.toml` holding only `[build-system]`, gives no component and says **`complete`**.
  - So does `setup-cfg-attr`.
  - Where a setup.py sits beside it, the setup.py is what is recorded.
- **Pipfile** with no lock (3 trees): no component; `inputs-without-reader: python-pipenv`, `unknown`.
  - Beside a `Pipfile.lock`, a name the Pipfile declares and the lock does not lock (`pipfile-lock-misses`) is dropped with no record.
- A `setup.py` that imports neither setuptools nor distutils is not a packaging file (spec 1979, `passed_over.rs`). It is left alone, and the document says `complete`.

Corpora: 25 `setup.py` files across 6 quality targets (cpp-mongo 7, pants-backend-ai 2, python-ansible 2, python-pytorch 13, uv-meilisearch-python 1). One `Pipfile`, in uv-meilisearch-python. No `setup.cfg` with `install_requires`.

## Clarifications

### Session 2026-12-25 (with the maintainer)

- Q: item 3's split → A: spec 2011 for the silent gaps; this spec for Pipfile and setup.py.
- Q: setup.cfg, silent on main → A: read it too, as setuptools' declarative form of the same metadata.
- Q: a flat `Pipfile.lock` beside a project → A: its packages are direct dependencies of the project in that directory, as a requirements file's are (spec 1537). On main, with no project there, the root takes them. A project there (any `pyproject.toml` on main already; a root `setup.py` with this spec) made the lock's other entries orphans: on the base, `pyproject-pipfile-lock` orphans 2 of 3. uv-meilisearch-python, whose root `setup.py` becomes its project, would have dropped from 30 edges to 2.
- From #2076, as filed: read setup.py without executing it. Read `install_requires` and `extras_require` when each is a literal list or dict of string literals, or a module-level name bound once to such a literal, with `name` and `version` under the same rule. Anything else is recorded as not understood. The entries are design tier with their ranges, as `pyproject.toml`'s are.
- Earlier, for spec 2010: a version a manifest leaves to the build stays `0.0.0-unknown`.

### Decided by default (agent), for review in the PR

- **D1, one manifest:** a project directory's metadata is one PEP 621 `[project]` table, read by the code that reads `pyproject.toml`'s: the main module, the design-tier declarations, the name check and the optional names.
  - A `pyproject.toml` with `[project]` (or `[tool.poetry]`) is that table.
  - Without one, the table is built from `setup.cfg` and then `setup.py`, setup.py's keywords overriding setup.cfg's, as setuptools does.
  - With one, setup.cfg and setup.py fill only the fields `[project].dynamic` lists that `[tool.setuptools.dynamic]` does not give, as setuptools does.
  - A directory with no setuptools file reads exactly the bytes it reads today.
- **D2, the setup.py subset:**
  - A value is read when it is:
    - a string literal, adjacent literals included (no `f`-string);
    - a list or tuple of them;
    - a dict of string keys to such a list or string;
    - a name bound exactly once at module level to one of those.
  - The call is the first `setup(` or `setuptools.setup(`.
  - Anything else is C341 `form-not-read`, naming the keyword: a call, `+`, a comprehension, a name bound twice, `**kwargs`.
  - A `version` not read is `0.0.0-unknown`. A `name` not read gives no main module, and the declarations are still read.
- **D3, setup.cfg:**
  - `[metadata]` `name` and `version` are read, and so are `[options]` `install_requires` and `[options.extras_require]`, as multi-line values, with comments removed.
  - An `attr:` or `file:` value is C341 `form-not-read`; for `version`, the version is `0.0.0-unknown`.
  - A `setup.cfg` with neither section is not a manifest (flake8 and pytest keep their settings there).
- **D4, Pipfile:**
  - `[packages]` is runtime and `[dev-packages]` is `Development`, as `Pipfile.lock`'s sections are. Any other category is `Optional`, with C122 `waybill:optional-derivation` `pipfile-category:<name>`.
  - A `"==X"` value pins X. Another range is design tier with its range; `"*"` has none. A table's `version` key is read the same way.
  - A `git` source keeps its URL and `ref` as `waybill:source-url`; a `path` or `file` source is `source-type` `local`, by name.
  - `[requires]` is not a package.
  - Beside a `Pipfile.lock`, a name the lock locks is covered by it. A name it does not lock is emitted with `declared in Pipfile; not in Pipfile.lock`, as spec 1993 does for `pyproject.toml`.
  - A Pipfile that does not parse is C255 `unreadable-entry`.
- **D5, reason strings:** a setup.py or setup.cfg declaration's `waybill:unresolved-reason` names its own file, `declared in setup.py; …`, never `pyproject.toml`.
- **D6, `inputs-without-reader`:** `python-setuptools` and `python-pipenv` are no longer kinds no reader reads, and their tracking issues are closed by this spec. A setup.py that imports neither setuptools nor distutils is still not read.

## Requirements

- **FR-001 (#2076)**: A packaging `setup.py` MUST be read under D1 and D2, without executing it.
- **FR-002**: A `setup.cfg` with `[metadata]` or `[options]` MUST be read under D1 and D3.
- **FR-003 (#2125)**: A `Pipfile` MUST be read under D4.
- **FR-003a**: Each package of a `Pipfile.lock` MUST be a direct dependency of the project in its directory, or of the root when there is none.
- **FR-004**: A value not read MUST be recorded (C341 `form-not-read`), and the document MUST NOT say `complete` because of it.
- **FR-005**: A project directory with no setup.py, setup.cfg or Pipfile MUST be unchanged.
- **FR-006**: No other document MAY change, except as predicted before the suite and the corpus run.

## Success Criteria

- **SC-001**: Each probe tree behaves as FR-001 to FR-004 say (`measurements/after.md`). `pipfile-with-lock` and `setup-not-setuptools` are unchanged; `pyproject-pipfile-lock` has no orphans.
- **SC-002**: Every committed document, corpus golden and quality target changes only as predicted.
- **SC-003**: Each decision point fails a test when it is removed.

## Out of scope

- Running setup.py, or evaluating Python beyond D2's literals.
- `[tool.setuptools.dynamic]`, which is read as before.
- `environment.yml` (#419).
