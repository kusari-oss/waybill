# Quickstart: verifying spec 1684

## Synthetic fixtures (built at test time)

`waybill-cli/tests/common/installed_lib.rs` gains builders next to spec 1682's `offload_bundle` and `ccob_header`:
- `zstd_frame(data, content_size, window)`: a valid zstd frame built by hand: magic, frame header (single-segment with a content-size field, or a window descriptor), then `Raw` blocks of at most 128 KiB. Any zstd decoder reads it, and the test chooses the declared content size and window. `ruzstd`'s encoder never writes a content size, so it cannot build these.
- `ccob_zstd(entries)`: a `CCOB` v3 header followed by `zstd_frame(bundle_bytes(entries), …)`. The header's uncompressed size and total size are computed from the bundle. The hash field is filled but never checked (research R6).
- **Variants:**
  - a header whose uncompressed size disagrees with the frame's content size;
  - a truncated payload;
  - a frame declaring a window over 256 MiB;
  - a `CCOB` with an unknown method.

| Fixture | Asserts |
|---|---|
| standalone `waybill-fixture.co` with host + `gfx90a` + `gfx942` | US1: C250 has the three entries, targets `gfx90a`, `gfx942` and `compressed`, and no `entries-read` |
| the same bundle uncompressed | US1 AS2: the same entries and targets |
| host ELF with a compressed `.hip_fatbin` | US2: C251 entries and targets; the host component is otherwise identical to the same host with an uncompressed section |
| a section with 3 bundles (2 compressed, 1 plain) | R5: `bundles: 3`, `compressed-bundles: 2`, union of targets, no `compressed` |
| a section of 2 plain bundles | R5: a defect from spec 1682 is fixed; both bundles' entries appear |
| size mismatch / truncated / over the window / unknown method | US3: header-only record, `entries-read: false`, and the reason counted |
| a zstd-compressed tar holding a `.pc` file | US4: members with `<archive>!/<member>` paths; no C252 |
| a zstd-compressed single file | US4: no component, no C252 |
| a stream with the zstd magic and garbage after it | US4 AS3: C252 `unreadable` |

All of these run in the three formats through `assert_parity`.

## Commands

```sh
cargo nextest run -p waybill --test gpu_device_code --test archives --color never
./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' \
  --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' \
  prepr -- ./scripts/pre-pr.sh
```

## Mutations (SC-007)

| Mutation | Expected to fail |
|---|---|
| content-size cross-check removed | the size-mismatch fixture |
| window bound removed (`set_max_window_size(u64::MAX)`) | the over-window fixture (a test asserts the reason) |
| zstd archive peek removed | the zstd-tar fixture |
| multi-bundle walk stops after one bundle | the two-plain-bundles fixture |

## After the change (CI only)

- **`measure-full`** with `waybill_ref` set to the branch: C250/C251 against the census's 2,785 bundles and their entries; SDK scan time over three runs.
- **Corpus:** goldens are regenerated only through the `public-corpus.yml` dispatch. Predicted: 84 of 84 byte-identical.
