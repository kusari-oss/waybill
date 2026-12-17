# Contract: what changes in a document

## A pkg-config module whose `Name:` names another library

LibreSSL's `lib/pkgconfig/openssl.pc` (`Name: LibreSSL`, `Version: 4.4.1`):

- **Before:** `pkg:generic/openssl@4.4.1`, CPE `cpe:2.3:a:openssl:openssl:4.4.1:…`.
- **After:** part of `pkg:generic/libressl@4.4.1`, CPE `cpe:2.3:a:openbsd:libressl:4.4.1:…`, one component with LibreSSL's other records and banner identification of 4.4.1.

The same for `libcrypto.pc` and `libssl.pc` of either fork: each joins its `Name:` library's component of its version.

## What records the identification

CycloneDX: the component's `manifest-analysis` identity method carries the `Name:` lines that decided it:

```json
{"technique": "manifest-analysis", "confidence": 0.85,
 "value": "Name: LibreSSL (libressl/4.4.1/lib/pkgconfig/openssl.pc); Name: LibreSSL-libcrypto (libressl/4.4.1/lib/pkgconfig/libcrypto.pc)"}
```

SPDX 2.3 and 3: an annotation `waybill:pkg-config-name` with
`[{"file": "libressl/4.4.1/lib/pkgconfig/libcrypto.pc", "name": "LibreSSL-libcrypto"}, …]`.

## Unchanged

- **No `Name:`, or a `Name:` naming no corpus library:** `glib-2.0.pc`, `Name: GLib`.
- **A `Name:` naming the library the file name already resolves to:** OpenSSL's `openssl.pc` (`OpenSSL`), LibreSSL's `libtls.pc` (`LibreSSL-libtls`), `sqlite3.pc` (`SQLite`).
- **`Requires:` edges between merged records disappear** (they become self-edges, which were always dropped). Edges from other modules to them now reach the merged component.
