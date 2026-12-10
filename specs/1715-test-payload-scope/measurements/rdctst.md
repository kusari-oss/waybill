# Spec 1715 T018: why `rdctst` has no edge to its gtest pair

Read with the committed probe (`s1715_probe`), which calls the reader's `scan_binary`, `file_names::named` and `extract_with`. Paths are under the SDK root.

| File | Needed libraries (`DT_NEEDED`, as `BinaryScan::imports`) | Names of tree files (W/P) | Compiled-source segments |
|---|---|---|---|
| `share/rdc/rdctst_tests/rdctst` | `libc.so.6`, `libgcc_s.so.1`, `libstdc++.so.6` | `count` (W), `rdcd` (W) | `TheRock`, `__w`, `functional`, `projects`, `rdc`, `rdc_tests`, `rocm-systems`, `tests` |
| `share/rdc/rdctst_tests/libgtest.so` | `libgcc_s.so.1`, `libc.so.6`, `libstdc++.so.6`, `libpthread.so.0`, `libm.so.6` | none | `TheRock`, `_deps`, `_work`, `build`, `dctools`, `googletest`, `googletest-src`, `home`, `output`, `rdc`, `runner`, `src` |
| `share/rdc/rdctst_tests/libgtest_main.so` | `libgcc_s.so.1`, `libc.so.6` | none | as `libgtest.so` |

## Research R4's claims

| Claim | Held |
|---|---|
| `rdctst` does not link `libgtest.so` or `libgtest_main.so` | yes: neither is among its needed libraries |
| `rdctst` does not name them | yes: it names `count` and `rdcd`, neither of them |
| The document's lack of an edge is correct | yes: there is no link to record |
| Neither fix in FR-009 applies | yes: no edge to add, no name to follow |

Neither of `rdctst`'s two names reaches anything under FR-003:
- `rdcd` is `bin/rdcd`, in another directory. The only segment `bin/` has is an install-layout name.
- `count` is `lib/llvm/bin/count`, whose segments `lib`, `llvm` and `bin` are not among `rdctst`'s source segments.

Its `RUNPATH` (research R4) resolves nothing here, because it needs nothing beyond the C and C++ runtimes. `rdctst` was most likely linked against gtest statically. That is inference: it is consistent with spec 1706 finding googletest's runner in it, and the shared pair beside it then goes unused.
