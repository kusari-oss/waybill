# Spec 1716 T002 and T015: the controls

**Build:** `measurements/build-controls.sh` (containers, and one checksum-verified download; nothing installed on the host).

**Scan:** `waybill --offline sbom scan --path <tree> --format cyclonedx-json,spdx-2.3-json,spdx-3-json`.

## Base (T002), with `waybill-after-1715`

| Control | Components (CycloneDX, top level) | C226 `runner-evidence` | Runner-carrying libraries |
|---|---|---|---|
| googletest v1.14.0's own install (shared) | 8 | `googletest: {library: 5}` | 5 library components carrying evidence, of 7 library entries: `libgtest`, `libgtest_main`, `libgmock` and `libgmock_main`, some under two records |
| Fedora 41 `gtest` 1.14.0-5 | 128 | absent | none: the libraries are rpm-owned, so they are not file components; `gtest` appears as `pkg:rpm/fedora/gtest@1.14.0-5.fc41?arch=x86_64&distro=fedora-41` |
| Debian bookworm `libgtest-dev` 1.12.1-0.2 | 874 | absent | none: it ships only `libgtest.a` and `libgtest_main.a` |
| Homebrew googletest 1.18.0 bottle | 4 | absent | none: it ships only `.a` files |

**googletest's own install, per library entry:**

| Paths | Contained in (parent) | A test-scoped program in its directory |
|---|---|---|
| `lib/libgtest.so`, `lib/libgtest.so.1.14.0` | `pkg:generic/gtest@1.14.0` | no (`lib/` has none) |
| `lib/libgtest_main.so`, `lib/libgtest_main.so.1.14.0` | `pkg:generic/gtest@1.14.0`; `pkg:generic/gtest_main@1.14.0` | no |
| `lib/libgmock.so`, `lib/libgmock.so.1.14.0` | `pkg:generic/gtest@1.14.0`; `pkg:generic/gmock@1.14.0` | no |
| `lib/libgmock_main.so`, `lib/libgmock_main.so.1.14.0` | `pkg:generic/gtest@1.14.0`; `pkg:generic/gmock_main@1.14.0` | no |

**Signals that reject them:** every entry fails two of the rule's three, ownership and location. The prediction is that none is scoped.

## After (T015), with `waybill-after-1716`

Each scan ran with `RUST_LOG=waybill::test_scope::framework_library=debug`. Each document was compared with its base scan, serial numbers, timestamps and tool versions masked.

| Control | Events | Scoped | Documents against base |
|---|---|---|---|
| googletest's own install | 5, all `decision="owned"`, `beside_test=false` | 0 | identical (all three) |
| Fedora | 0 | 0 | identical |
| Debian | 0 | 0 | identical |
| Homebrew | 0 | 0 | identical |

**googletest's own install, the 5 events:**
- `lib/libgmock_main.so` (owners `gmock_main@1.14.0`, `gtest@1.14.0`);
- `lib/libgtest.so` (`gtest@1.14.0`);
- `lib/libgtest_main.so` (`gtest@1.14.0`, `gtest_main@1.14.0`).

`libgmock`'s two entries carry no googletest runner evidence, which is why C226 counts 5 of the 7 library entries. My earlier guess, before this run, named `libgmock_main` instead; the events show it was `libgmock`.

**Prediction held** (`predictions.md`): no control scopes anything.
