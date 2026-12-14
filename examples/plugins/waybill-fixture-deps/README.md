# Example plugin: `waybill-fixture-deps`

> **Read this first.** waybill's plugin system is **not stabilized**: the document format and the `--import-catalogers` option may change.
>
> A plugin is **arbitrary code**. Whatever produced a document ran with the permissions of whoever ran it, and could do anything they can.
>
> waybill **accepts the document's claims as written**, so a malicious or broken document can add, hide or misstate components.
>
> **Run only plugins you trust completely and have verified yourself.** See [Trust](../../../docs/reference/cataloger-documents.md#trust).

This example shows how a program outside waybill can add components to a scan. It reads a made-up manifest format, `waybill-fixture.deps`, that waybill has no reader for, and writes a [cataloger document](../../../docs/reference/cataloger-documents.md) that `waybill sbom scan --import-catalogers` reads. The format is contrived and the package names are synthetic; nothing here describes a real project.

## Files

| File | What it is |
|---|---|
| `project/waybill-fixture.deps` | The contrived manifest: a `project` line, then one package per line (`name version owner`). |
| `waybill_fixture_deps.py` | The plugin. Python 3, standard library only. |
| `expected/waybill-fixture-deps.json` | Its output for `project/`, committed. waybill's tests import it, and check that the script still produces it byte for byte. |

## Run it

```sh
cd examples/plugins/waybill-fixture-deps
python3 -I -B waybill_fixture_deps.py project > /tmp/waybill-fixture-deps.json
waybill sbom scan --path project --import-catalogers /tmp/waybill-fixture-deps.json \
  --format cyclonedx-json --output /tmp/example.cdx.json
```

stderr says, for each imported document, that its contents were not produced by waybill.

## Run it as a plugin

waybill can run the plugin itself, on the scan's root, and import what it writes:

```sh
waybill sbom scan --path project --plugin ./waybill_fixture_deps.py \
  --format cyclonedx-json --output /tmp/example.cdx.json
```

- **Before it runs,** waybill names the plugin and its SHA-256 on stderr.
- **Pinning:** `--plugin ./waybill_fixture_deps.py@sha256:<digest>` refuses to run any other file. Take the digest from that line, or from `shasum -a 256`, once you have read the script.
- **What it receives:** the scan root as its one argument, which is all this example reads. A small context document arrives on stdin, which it ignores.
- **Windows:** a script cannot be run by its `#!` line there, so wrap it in an executable.

The SBOM is the one the import above gives, except that `waybill:imported-documents` also names the plugin's digest.

## What it writes, and what waybill does with it

- **One document, cataloger id `waybill-fixture-deps`.** The id is also the plugin's namespace.
- **The project, as an entry with `"role": "main-module"`.** It depends on each package by name. With nothing else in the scan claiming to be a main module, it becomes the SBOM's root.
- **Each package, as `pkg:generic/<name>@<version>`.** It carries the bare key `owner`, which waybill emits as `waybill-fixture-deps:owner`.
- **Paths are relative to the scan root.** Scan `project/` itself, so `waybill-fixture.deps` names the manifest.

In the SBOM:
- every imported component carries `waybill:imported-by`, naming the cataloger and the document's SHA-256;
- the document carries `waybill:imported-documents`.

A plugin may not write `waybill:` keys, or keys under another plugin's namespace; waybill refuses the document and names the key.

## Writing your own

Start from `waybill sbom scan --path <tree> --dump-catalogers <dir>`, which writes a document for every built-in cataloger in the same format, and from the [schema](../../../docs/reference/cataloger-document.schema.json). An imported document may hold entries only, with `status` `ran`. The [reference page](../../../docs/reference/cataloger-documents.md) lists every rule an import is checked against.
