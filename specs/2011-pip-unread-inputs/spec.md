# Feature Specification: pip reads the requirements files and locks it passed over in silence (#1583, #2041, #2039)

**Feature Branch**: `2011-pip-unread-inputs`
**Created**: 2026-12-25
**Status**: Draft
**Input**: Feature work, item 3, first half (the maintainer, 2026-12-25): the pip inputs that are not read and are not recorded as unread.

## Measured on the base (`main` at `d3e750f`)

`measurements/probe.py <waybill> <dir>`: 13 synthetic trees, scanned `--offline` (`base.txt`).

| Tree | What is on disk | What the document says |
|---|---|---|
| `r-include` | `requirements.txt` holding only `-r requirements/base.txt` | no pypi component; `waybill:graph-completeness` `complete` |
| `r-include-other-name` | `-r deps/pinned.txt` | no component; `complete` |
| `names` | `reuse-requirements.txt`, `fixed-requirements.txt`, `requirements/{base,dev,prod}.txt` | none of their packages; only `requirements.txt` and `requirements-dev.txt` are read |
| `pylock-only`, `pylock-named` | `pylock.toml`, `pylock.docs.toml` | no component; `complete` |
| `pylock-with-req` | `pylock.toml` and `requirements.txt` naming one locked package | the name, with no version |

None of these is recorded as unread: no C255, no C341, no `inputs-without-reader`. By contrast, a lone `Pipfile` and a `setup.py` are already listed as `inputs-without-reader`, and the graph says `unknown` (spec 2012, #2125 and #2076). #2125's second half, the raw-name match, was fixed by spec 1993 (#1781). The probe's `pyproject-case` tree shows a single component.

The causes, from reading the code:
- `requirements_txt::parse_requirements` skips every line that starts with `-`, `-r` included.
- `is_requirements_file` reads a `<prefix>-requirements*.txt` only when the prefix is a scope word. Its comment says why: "nothing would label them, and they would read as runtime". No rule matches `requirements/<name>.txt` at all.
- The word `pylock` appears nowhere in the sources.

## Clarifications

### Session 2026-12-25 (with the maintainer)

- Q: how to split item 3 → A: two specs, the silent gaps first. This spec covers #1583, #2041 and #2039; spec 2012 covers Pipfile (#2125) and setup.py (#2076).
- Q: a requirements file whose name gives no scope → A: read it. Its packages carry C155 `waybill:python-req-file-scope` `unknown`, and CycloneDX `scope` stays unset. `requirements/<name>.txt` takes its scope from the existing scope words.
- Q: leaving one file out → A: not in this spec; it is #2187. Measured on the base: given a file, `--exclude-path` still reads it, and records it as excluded.
- Q: `-c` constraint lines → A: ignored; they add no packages. Using their pins is #2188.

### Decided by default (agent), for review in the PR

- **D1, an included file that is already read:** a `-r` target the reader already reads under its own name is not read a second time. Its scope stays its own, and the including file is not added to its source files. So pytorch's `-r requirements-build.txt` and pants-backend-ai's `docs/requirements.txt` → `-r ../requirements.txt` change nothing.

  There is one exception. A file whose own scope is `unknown` (FR-003) takes its scope and source files from the files that include it, as D2 says. In #1583's layout, `requirements.txt` holds `-r requirements/base.txt`, and the base file's packages are runtime.
- **D2, a file read only because something includes it:**
  - it is read once, however many files include it;
  - its scope is runtime if any file that includes it is runtime; otherwise `unknown` if any is `unknown`; otherwise the scope of the first one, in path order;
  - its packages list the included file and the files that include it in `source-files`, back along the chain to the first file with a scope of its own, so that file's project depends on them as it does on its own lines.
- **D3, the guards on a `-r` target:**
  - outside the scan root, or a link out of it: not read, C341 `path-outside-scan-root`, the reason path lines already use;
  - a URL: C341 `form-not-read`;
  - missing or unreadable: C255 `unreadable-entry` for the target;
  - under an `--exclude-path` directory: not read;
  - in a cycle: each file is read once.
- **D4, constraints files among the newly read names:** a file read only under the new name rules (`requirements/<name>.txt`, `<other>-requirements*.txt`) is left unread when:
  - its name contains `constraint`, as ansible's `requirements/constraints.txt` does: ansible installs it with `-c` from code, and no requirements file has a `-c` line for it;
  - or another requirements file names it in a `-c` line and none names it in a `-r` line.

  A name that starts with `requirements` is read as before.
- **D5, how `unknown` moves through a merge:**
  - a package that a runtime file also declares is runtime, and its `unknown` label is removed;
  - `unknown` merged with a scoped file stays `unknown`;
  - the runtime pass's label removal (spec 1613, R8) keeps `unknown`, since `unknown` does not contradict an unset scope.

  A runtime `pyproject.toml` declaration that only an `unknown` file covers is still emitted, as one covered only by a scoped file is.
- **D6, `pylock.toml`, read the way `uv.lock` is:**
  - **Components:** one per `[[packages]]` table, at the `source` tier, with C157 `waybill:python-lockfile-format` `pylock`.
  - **What each records:** the `sdist` and `wheels` sha256 hashes; the artifact URL from `sdist.url`, or the URL of the only wheel; a non-PyPI `index` as `waybill:pypi-source-url`; and `dependencies` as edges by name.
  - **Sources:**
    - a `vcs` git source names `pkg:pypi` with a `vcs_url`, as uv's git sources do;
    - `directory` and `archive` sources are `pkg:generic`, with `source-type` `local` or `url`;
    - an entry with no `version` gets a PURL without one.
  - **A table with no `dependencies` key** is marked as having unread dependencies (spec 1986), since PEP 751 makes the key optional.
  - **Markers and dependency groups** are not evaluated: every package is emitted with no lifecycle scope, as `uv.lock`'s are.
  - **Losses:**
    - a `lock-version` whose major version is not 1 is C255 `unsupported-lockfile-version`;
    - a file that does not parse is C255 `unreadable-entry`, and so is a table with no `name`;
    - a name or version that cannot form a PURL is C341 `name-not-a-purl`.

## Requirements

- **FR-001 (#1583)**: A `-r <file>`, `--requirement <file>` or `--requirement=<file>` line MUST be followed, relative to the including file's directory, under D1 to D3.
- **FR-002**: A `-c` line MUST add no packages.
- **FR-003 (#2041)**: Any `*requirements*.txt`, and any `.txt` directly inside a directory named `requirements`, MUST be read, except as D4 says. Files read today keep their scopes.
  - A `requirements/<stem>.txt` MUST take a scope word that is the first token of its stem (split on `-`, `_` and `.`), as `requirements-<word>` does for a file name.
  - A file that no rule scopes, and whose name does not start with `requirements`, MUST carry C155 `unknown`, with no lifecycle scope (D5).
- **FR-004 (#2039)**: `pylock.toml` and `pylock.<name>.toml` MUST be read as D6 says.
- **FR-005**: No other document MAY change, except as predicted before the suite and the corpus run.

## Success Criteria

- **SC-001**: Each probe tree behaves as FR-001 to FR-004 say (`measurements/after.md`). The `pipfile-only`, `setup-*` and `pyproject-case` trees are unchanged.
- **SC-002**: Every committed document, corpus golden and quality target changes only as predicted.
- **SC-003**: Each decision point fails a test when it is removed.

## Out of scope

- Pipfile and setup.py (spec 2012).
- Leaving one file out (#2187), and constraint pins (#2188).
- A `-c` target whose name starts with `requirements`, which is read today and still is.
- Evaluating PEP 751 markers, extras or dependency groups.
