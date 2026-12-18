# #2020's cases and #2052's leak on main `786364723`

Synthetic workspaces (`waybill-fixture-*` crates; lockfiles written by hand with registry sources and placeholder checksums), scanned `--offline`. CycloneDX scope, and SPDX 2.3 relationships among the fixture crates. The fixture prefix is dropped below.

| Case | Tree | Today |
|---|---|---|
| A | workspace `[fw]`; `fw`: `[dependencies] cfgif`, `[dev-dependencies] hex` | `fw DEPENDS_ON cfgif`, `hex DEV_DEPENDENCY_OF fw`; `hex` `excluded`. Correct. |
| B | A plus member `tool`: `[dependencies] hex` | `fw DEPENDS_ON hex`, `tool DEPENDS_ON hex`; every scope unset. `fw`'s split document: `cfgif`, `hex`, both unset. |
| C | `fw`: `[dependencies] cfgif`, `[dev-dependencies] helper = { path = "../helper" }`; member `helper`: `[dependencies] hex` | `fw DEPENDS_ON helper`, `helper DEPENDS_ON hex`; every scope unset. `fw`'s split document: `cfgif`, `helper`, `hex`, all unset. |
| D | workspace `[fw]`; `fw`: only `[dev-dependencies] hex` | `fw DEPENDS_ON hex`; `hex` unset. |

A one-member workspace does not split (A and D fall back to one document, as `--split` documents).

**#2052:** `app/Cargo.lock` pins `shared 1.0.0 → leaf 1.0.0`; `tools/runner/Cargo.lock` pins `shared 1.0.0 → leaf 1.1.0`.
- **Whole document:** CycloneDX `shared@1.0.0 → [leaf@1.0.0, leaf@1.1.0]`; SPDX 2.3 has both `DEPENDS_ON`.
- **Split documents:** `app`'s and `runner`'s each hold both leaves.
- **npm:** two `package-lock.json` (lockfile version 3) files with the same shape give `pkg:npm/waybill-fixture-shared@1.0.0 → [leaf@1.0.0, leaf@1.1.0]`.

These trees become the suite's fixtures (T004).
