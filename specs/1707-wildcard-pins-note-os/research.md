# Research: Wildcard pins and package-note OS

## R1. Where the pin rule lives, and who calls it

**Decision:** `requirements_txt::pinned_version_from(body)` becomes the one rule. It returns `None` when the operand after `==` contains `*` or starts with `=`. The filter at `pip/mod.rs:1382` (#1767) is removed.

**Measured on the base** (`3d943fbc`): the function has exactly two callers, `requirements_txt.rs:778` (the `requirements.txt` reader, which passes the whole line body, name included) and `pip/mod.rs:1382` (the `pyproject.toml` reader, which passes the constraint alone). No other `==` parser exists in the Python readers. `pipfile.rs:56` strips a leading `==` from a `Pipfile.lock` version, which is always exact. A bare `Pipfile` and `setup.cfg` are not read at all (measured: a tree holding only those gives 0 components).

**The function's two branches see different input:**
- `requirements.txt` passes `name===1.0`. The `find("==")` branch already skips `===`, because the text after the match starts with `=`. Measured: `waybill-fixture-b===1.0` gives no version today.
- `pyproject.toml` passes `===1.0`. The `strip_prefix("==")` branch returns `=1.0`, which only #1767's filter catches.

So the new check must cover both branches. The tests pin both inputs.

**Alternatives considered:** a filter at the `requirements.txt` caller too. Rejected by FR-003: two copies of one rule is how the readers came to disagree.

## R2. What a versionless `requirements.txt` entry looks like

**Measured on the base:** `waybill-fixture-r>=2,<3` gives `pkg:pypi/waybill-fixture-r` with an empty version. `waybill:requirement-ranges` = `["waybill-fixture-r>=2,<3"]`, and `waybill:unresolved-reason` reads "no version specifier in requirements.txt; no uv.lock / poetry.lock fallback".

**Decision:** a wildcard follows exactly that path, because the reader already treats `None` from the pin rule as a range. The reason text is inaccurate for a range, but correcting it is out of scope (spec Assumptions).

## R3. The note's OS, and normalisation

**Measured on the base:**
- `ElfNotePackage` reads `type`, `name`, `version`, `architecture`, `distro` and `osCpe`.
- `note_package_to_entry` resolves the vendor as: note `distro` (trimmed, lowercased), then `os-release` `ID`, then a per-type default (`rpm`, `debian`, `alpine`). For rpm the result goes through `rpm_vendor_from_id`.
- The `distro` qualifier is `<vendor>-<os-release VERSION_ID>` whenever `VERSION_ID` is set, whatever the vendor's source.

**Decision:**
- The vendor comes from `os`, then `distro`, then `os-release` `ID`, then the per-type default, normalised as today.
- The qualifier's version comes from the note's `osVersion` when the note named its OS (from `os` or `distro`). Without `osVersion`, it comes from the scan's `VERSION_ID` only when the scan's `ID`, normalised the same way, equals the note's vendor. Otherwise there is no qualifier.
- When the vendor came from `os-release` or the default (the note named no OS), behaviour is unchanged (FR-006).

The comparison uses the normalised forms, so for rpm `"os":"rhel"` against `ID=rhel` compares `redhat` with `redhat`.

**Alternatives considered:** comparing raw strings. Rejected, because `rhel` against `redhat` would wrongly drop the qualifier.

## R4. Who else reads notes, and what they assert

**Measured on the base:** two integration test files build notes, `binary_kind_technique.rs` and `python_owned_binaries.rs`. Both write `"distro":"fedora"` with no `os-release` in the tree, so no `VERSION_ID` is available and no qualifier is emitted, before or after. Predicted unchanged; both run in the gate.

No committed golden contains an `elf-note-package` component (0 of 237 CycloneDX documents).

## R5. Agent context

CLAUDE.md asks for the entry to be written by hand, not by `update-agent-context.sh`. It is written at close-out.
