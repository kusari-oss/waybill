# Contract: what the documents say

Each statement holds identically in CycloneDX, SPDX 2.3 and SPDX 3 (FR-007).

## A library a binary's RUNPATH misses

Tree: `opt/waybill-fixture/bin/waybill-fixture-tool` needs `libwaybill-fixture.so.1`, with RUNPATH `$ORIGIN/../lib`. The library is at `opt/waybill-fixture/lib/sub/libwaybill-fixture.so.1.0`, with `DT_SONAME` `libwaybill-fixture.so.1`.

| | Before | After |
|---|---|---|
| components named `libwaybill-fixture.so.1` | the file, and a stand-in `pkg:generic/libwaybill-fixture.so.1` | the file only |
| edge from the tool | to the stand-in | to the file's component (runtime) |

Ambiguous: with two different files declaring `libwaybill-fixture.so.1`, the stand-in stays and carries `waybill:soname-resolution`.

## A static archive

`opt/waybill-fixture/lib/libwaybill-fixture.a` (`!<arch>\n`), listed by no record: before, absent from every format; after, a `library` component with SHA-256 and `static-library` role. A listed one gains an edge to its package.

## Copies

Three identical files `lib/libwaybill-fixture.so`, `.so.1`, `.so.1.0` (separate inodes): before, three components; after, one with three paths. The same bytes in `lib/a/` and `lib/b/` stay two components.

## Unchanged

A tree with no stand-in for a shipped library, no archive and no identical copies: byte-identical. An external library's stand-in (for example `libc.so.6`): byte-identical.
