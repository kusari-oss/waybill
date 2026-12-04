# Census (spec 1687, T001–T003)

## The SDK (FR-001a, T001)

**Probe:** `nested_vendored.py`, sha256 `6e163dbd…16c0902`, byte-identical to the fixture repository's `census/nested_vendored.py` at `25446d0`. It reads files only: every ELF file, and every member of every `!<arch>` archive.

**Run:** `census-nested` 47251519529, 2026-12-04T02:30:25Z, on the ROCm SDK fixture `therock-dist-linux-gfx1150-7.14.0a20260612` (`measure-full`'s pin). CI only. Output: `nested.json`, sha256 `569d6438…3499145`.

**Read:** 1,708 ELF files and 822 archives.

| Nested chain | Embedded paths | Files |
|---|---|---|
| grpc > boringssl-with-bazel | 607 | `bin/rdcd`, `lib/librdc_client.so.1.3`, `lib/rdc/grpc/lib/libcrypto.a`, `libssl.a` |
| grpc > protobuf | 263 | `rdcd`, `librdc_client.so.1.3`, 3 archives |
| grpc > abseil-cpp | 98 | `rdcd`, `librdc_client.so.1.3`, 28 archives |
| grpc > re2 | 44 | `rdcd`, `librdc_client.so.1.3`, `libre2.a` |
| grpc > boringssl-with-bazel > fiat | 4 | `libcrypto.a` (an archive, which the scan doesn't open) |
| timemory > gotcha | 4 | `lib/rocprofiler-systems/libgotcha.so.2.4.2` |

**Identity evidence:**
- **BoringSSL names itself.** The literal string `BoringSSL` is in `bin/rdcd`, `lib/librdc_client.so.1.3` and `libcrypto.a`. The paths read `…/third-party/grpc/source/third_party/boringssl-with-bazel/src/crypto/…`.
- **No version.** No BoringSSL version or commit string was found.

## Per file, before and predicted after (FR-001b, T002)

**Method:** `join_before.py nested.json <branch.cdx.json>`, against today's document (`measure-full` run 47241934329). ELF files only, since the scan opens no archives (#1534).

| File | Chains | Bundled today | Predicted after | Added |
|---|---|---|---|---|
| `bin/rdcd` | grpc > boringssl-with-bazel; grpc > protobuf; grpc > abseil-cpp; grpc > re2 | grpc | abseil-cpp, boringssl, grpc, protobuf, re2 | abseil-cpp, boringssl, protobuf, re2 |
| `lib/librdc_client.so.1.3` | grpc > boringssl-with-bazel; grpc > protobuf; grpc > abseil-cpp; grpc > re2 | grpc | abseil-cpp, boringssl, grpc, protobuf, re2 | abseil-cpp, boringssl, protobuf, re2 |
| `lib/rocprofiler-systems/libgotcha.so.2.4.2` | timemory > gotcha | timemory | gotcha, timemory | gotcha |

Components added in total: 9

## The corpus (FR-001c, T003)

**Method:** `corpus_nested.py`, locally on 2026-12-04, running the same probe in `debian:bookworm-slim`:
- **`image-postgres16`** (harness pin `sha256:4c9405bd…`, linux/amd64, through `docker export` into a volume): 911 ELF files, 0 archives, **no nested chain**. Two files carry the string `OpenSSL 3.5.6 7 Apr 2026`, the system OpenSSL, which isn't vendored.
- **The 18 cached corpus trees:** 0 ELF files, consistent with spec 1685's control (13,947 files, none with the ELF magic).

**Goldens:** `grep -l 'embedded-source-path\|bundled-source-trees'` over the 28 `cdx.json` finds **0**.

**Prediction:** **0 golden changes.** No golden binary has a vendored path, nested or not, and the probe finds no nested chain in the image.
