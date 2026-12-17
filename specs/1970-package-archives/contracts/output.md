# Contract: what changes in a document

## A cached package beside its installed copy

`lib/ruby/gems/3.4.0/cache/debug-1.11.0.gem` and `…/specifications/debug-1.11.0.gemspec`.

**Before:**
- `pkg:gem/debug@1.11.0`, from the specification, with no licences;
- `pkg:generic/debug-1.11.0.gem?file-sha256=…` and `pkg:generic/data.tar.gz?file-sha256=…`;
- `pkg:gem/debug@0.0.0-unknown`, a main module declaring `Ruby` and `BSD-2-Clause`, which could become the document's root.

**After:**
- one `pkg:gem/debug@1.11.0`, its other fields as before;
- `waybill:source-files` lists the specification and the `.gem`, and `evidence.occurrences` both;
- `hashes`: SHA-256 `1425db64…` (rubygems.org's `sha`) and SHA-512;
- `licenses`: `Ruby`, `BSD-2-Clause` (declared);
- nothing else from inside the archive.

## A cached package alone

`cache/anyhow-1.0.102.crate`, with no lockfile naming it.

**Before:** `pkg:cargo/anyhow@1.0.102` as a main module, plus the components of the crate's own `Cargo.lock` (about 110 across the three measured crates).

**After:** `pkg:cargo/anyhow@1.0.102`, a library and not a main module:
- `licenses`: `MIT OR Apache-2.0` (declared);
- `hashes`: SHA-256 (= `Cargo.lock`'s checksum) and SHA-512;
- `waybill:evidence-kind` `crate-file`, `waybill:sbom-tier` `analyzed`;
- no dependencies;
- in a tree with no project, reachable from the synthetic placeholder root, which depends on every top-level component (measured on main's probe document; checked by T003);
- beside a project root that does not reach it, unreachable, with orphan reason `unowned-archive`.
- No file-tier component names the archive.

## A package archive whose metadata cannot be read

Unchanged: a `file` component, opened, its contents scanned.

## Every scan that records C256

`waybill:catalogers-selected` `ran` gains `crate_file` and `gem_file`.
