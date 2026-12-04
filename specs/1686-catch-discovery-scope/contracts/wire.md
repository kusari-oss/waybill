# Contract: wire changes (spec 1686)

## C62 `waybill:lifecycle-scope-derivation`

**New value:** `ctest-discovery-script`. It marks a file an installed CTest file declares through an `include()`d discovery script of the recognised shape (spec 1686 FR-002), scoped as a test.

**Carried exactly as `ctest-declaration` is:**
- CycloneDX `scope: "excluded"` plus the C62 property;
- SPDX 2.3 and SPDX 3 through the same channels as the other spec 1533 values.

## C226 `waybill:test-scope-coverage`

**`scoped` gains a key:** `"ctest-discovery-script": N`. It appears in every C226 value, with 0 when nothing was scoped this way. Keys stay sorted.

**`locations` keeps its meaning.** An `include()` is now `resolved`, `not-shipped` or `outside-root` when its script is recognised, and `unresolved` otherwise.

**The catalog text** changes from "an `include()`d discovery script, which names nothing without running CMake" to: an `include()`d script not of the recognised shape (spec 1686).

**Example** (the SDK, after):

```json
{"declarations":{…},"installed-tree":"…","locations":{"not-shipped":…,"outside-root":…,"resolved":R+54,"unresolved":U-54},"scoped":{"ctest-declaration":…,"ctest-discovery-script":54,"exported-targets-test-package":…,"test-directory":…}}
```

## Unchanged

- **Every other C62 value, and how scope is assigned.**
- **Documents without C226:** byte-identical.
- **Documents with C226:** change only by the new key and the counts the recognised includes move.
