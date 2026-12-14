# Cataloger documents (unstable)

A cataloger document holds one cataloger's output from one scan. waybill writes them (`--dump-catalogers`) and reads them (`--import-catalogers`, a plugin's way into a scan). Before importing anything, read [Trust](#trust).

## Writing documents: `--dump-catalogers`

`sbom scan --dump-catalogers <DIR>` writes one JSON document per cataloger into `<DIR>`, named `<cataloger>.json`. Each holds what that cataloger returned in this scan, **before** any cross-reader pass, de-duplication, resolution or emission. Use it to see which cataloger produced a component and what it said before waybill combined everything. The SBOMs the scan writes are the same with and without the option.

A path that exists and is not a directory is refused before the scan. A missing `<DIR>` is created when the documents are written, after the scan succeeds, so a scan that fails leaves no directory behind.

**Unstable.** The format (`"schema": "waybill-cataloger-document/v1"`) may change until an external consumer needs it to be stable (#453). Each change bumps the version: v1 (spec 1958) added an entry's `role`. The schema is [`cataloger-document.schema.json`](cataloger-document.schema.json).

### Which catalogers get one

Every cataloger `waybill catalogers list` names gets a document, so a missing file can only mean a defect. Each document states the cataloger's `status`:

| Status | Meaning |
|---|---|
| `ran` | It ran; `entries` may still be empty |
| `degraded` | It ran without the results of a cataloger that was lost |
| `input-deselected` | It ran without the results of a cataloger the operator deselected |
| `lost` | Its results are not in the scan (see `records`) |
| `deselected` | The operator deselected it (`--catalogers`, `--no-binary-scan`) |
| `kept-out` | An operator flag kept it from running (for example `--no-package-db`) |

`records` holds the cataloger's entries in `waybill:cataloger-failures` (catalog row C255): why it lost results, what it ran without, and its known gaps with their files.

A scan re-runs the catalogers on each archive member it opens; those member runs are not dumped.

### What a document holds

| Field | What it is |
|---|---|
| `entries` | What the cataloger found, before resolution: identity, version, the dependency names it declared (unresolved, sorted, once each), source paths, scope, licences, hashes, tier, evidence. Binary-only fields are grouped under `binary`, and single-ecosystem fields (`npm_role`, `co_owned_by`, `shade_relocation`) under `ecosystem`. |
| `entries[].role` | `main-module` for a project's main module. It stands for the annotation `waybill:component-role` = `main-module`; other roles stay annotations. |
| `entries[].annotations` | The entry's annotations: catalogued `waybill:` keys and keys outside the namespace. |
| `entries[].process_state` | Markers waybill's own passes read, which no SBOM carries (the internal keys in `waybill-common/src/types/annotation_keys.rs`). |
| `components`, `relationships` | Resolved components and edges, for a cataloger that returns them (no built-in does yet). |
| `claims` | The paths the cataloger claims, so other catalogers do not report them again. `os` holds an OS package database's claims, `other` everything else. |
| `facts` | Document facts it reported, by id. Facts waybill keeps internal are not written. |

### Paths

Every path is relative to the scan root, with `/` separators:
- the root itself is `.`;
- a main module's directory is `path+file://<relative>`;
- an absolute path outside the root is `outside-scan-root:<file name>`.

No document holds a host path, an inode number or a timestamp. Two scans of the same tree give identical documents.

### Example

```sh
waybill sbom scan --path . --dump-catalogers /tmp/catalogers
jq '{cataloger, status, found: (.entries // [] | length)}' /tmp/catalogers/*.json
```

## Importing a document: `--import-catalogers`

> **Read [Trust](#trust) first.** A plugin is arbitrary code, and waybill accepts its document as written.

`sbom scan --import-catalogers <FILE>` (repeatable, unstable) adds a document's entries to the scan, as a cataloger of its own. Any program, in any language, can contribute to a scan this way by writing a document first; waybill itself runs nothing. A worked example is in [`examples/plugins/waybill-fixture-deps/`](../../examples/plugins/waybill-fixture-deps/README.md).

**How an import joins the scan.** Its entries join where a built-in cataloger's do, before any cross-reader pass:
- de-duplication, scope assignment, graph completeness and root selection all apply to them;
- a main module (`"role": "main-module"`) is chosen as the root by the same rules as a built-in one;
- built-in findings come first, so a plugin contributes but does not get the last word.

An import applies to the scan's own run, not to the scans of archive members it opens. It cannot be combined with `--no-package-db`, which skips the readers' pass it joins.

**What an imported document may hold.** It is checked in full before the scan starts. A mistake ends the scan (exit 1) with a message naming the file and the entry, and nothing is written, not even the dump directory.

| Rule | |
|---|---|
| `schema` | exactly `waybill-cataloger-document/v1` |
| `status` | `ran` |
| content | `entries` only: `records`, `components`, `relationships`, `claims`, `facts` and `process_state` must be absent or empty |
| `cataloger` | matches `^[a-z0-9_-]+$`; not a built-in cataloger's id; not another import's; not `waybill`, `cdx` or `spdx` |
| annotation keys | a bare key (emitted as `<cataloger>:<key>`) or `<cataloger>:<key>`; a `waybill:` key or another prefix is refused |
| paths | relative to the scan root, `/`-separated, inside it: not absolute, no `..`, not `outside-scan-root:…` |
| values | known fields only; closed values, package URLs, licences and hashes valid |
| size | at most 64 MiB |

**What the SBOM says about it.**
- every component an import contributed carries `waybill:imported-by` (C325), naming each document by cataloger and SHA-256;
- the document carries `waybill:imported-documents` (C326);
- `waybill:catalogers-selected` (C256) lists the imported catalogers in `added`;
- stderr says, for every imported document, that its contents were not produced by waybill.

**`--import-catalogers` or `--supplement-cdx`?**
- `--supplement-cdx` merges a CycloneDX document's components into the scan on exact package URL. It cannot set a component's tier, scope, evidence or custom keys.
- An import contributes entries as a cataloger does, so they go through every pass, and carry the plugin's own keys and its provenance.

Use the supplement to add or correct a few components by hand. Use an import when a program reads something waybill has no reader for.

## Running a plugin: `--plugin`

> **Read [Trust](#trust) first.** waybill runs the plugin's code with your permissions.

`sbom scan --plugin <PATH>[@sha256:<HEX>]` (repeatable, unstable) runs a program and imports the cataloger document it writes to stdout. That document is handled exactly as an imported file: the same checks, the same joining, the same provenance. A worked example is [`examples/plugins/waybill-fixture-deps/`](../../examples/plugins/waybill-fixture-deps/README.md).

**Naming and pinning:**
- **Resolving.** `PATH` is the program itself, resolved against the working directory, never looked up on `PATH`. A symlink is followed, and the file it points to is what runs.
- **No discovery.** waybill finds no plugin on its own: no plugin directory, and nothing in the scanned tree can name or supply one.
- **The digest.** waybill digests the file on every run and names it on stderr before running it. `@sha256:<HEX>` refuses to run a file with any other digest. A path that itself contains `@sha256:` cannot be named.

**What it receives:**
- the scan root as its one argument (for `--image`, the extracted root);
- on stdin, one line of JSON: `{"schema":"waybill-plugin-context/v1","root":…,"scan_mode":"path"|"image","offline":…}`. A plugin may ignore it;
- waybill's environment, working directory and stderr.

**When it runs.** Each plugin runs once per scan, in the order named, after the scan root exists and before any cataloger, and not for archive members.

**The budget.** A run is bounded by `--plugin-timeout-secs` (default 300), which covers its output as well: a plugin that exits but leaves a process holding its stdout is past the budget at the deadline. waybill stops the plugin it started; processes the plugin started itself are not stopped.

**Failures.** Any failure ends the scan with exit 1, naming the plugin and the reason, and writes nothing:
- missing or not executable;
- a pin mismatch;
- a non-zero exit;
- past the budget;
- more than 64 MiB on stdout;
- a document the import checks refuse.

`--no-package-db` with a plugin is refused.

**What the SBOM says.** C326 (`waybill:imported-documents`) records a plugin's document with `"plugin": {"sha256": <the plugin file's digest>}`, beside the document's own digest. C325 and C256 are as for an import.

**On Windows** a script cannot be run by its `#!` line. Name an executable.

## Trust

- **The plugin system is not stabilized.** The document format and the `--import-catalogers` and `--plugin` options may change.
- **A plugin is arbitrary code.** Whatever produced a document ran with the permissions of whoever ran it, and could do anything they can. With `--plugin`, that is waybill running it, with your permissions: it can read, write and send anything you can.
- **`--offline` is a request to a plugin, not a guarantee.** waybill passes it on, and cannot stop a plugin using the network.
- **waybill accepts the document's claims as written.** A malicious or broken document can add, hide or misstate components; the checks above catch mistakes, not intent.
- **Run only plugins you trust completely and have verified yourself.**

Sandboxing waybill or its plugins is not offered yet.
