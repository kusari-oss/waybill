# Spec 1962: #1667 design question 1, measured

Which of the last 22 identity specs a data entry would have covered. Classified from each spec's functional requirements and its squash commit on main (`git show --stat`, then the diff; line counts exclude tests, fixtures and specs/). Done by a research agent and spot-checked: 1375's only source change is `generate/cpe.rs` (rows and tests); 1645 added 366 lines to `scan_fs/library_identity.rs`.

| Spec | Class | Data rows added | Why |
|---|---|---|---|
| 1643 | engine | boundary class for 15 libraries | a new preceding-byte rule (`Boundary`) |
| 1644 | engine | 3 libraries, 3 anchors, 2 CPE rows | whole-string candidates, one-or-none verdict, shared-candidate rule |
| 1645 | engine | names: ncurses +3 aliases | `library_identity.rs` +366: banner/record merge; LLVM and ncurses version forms |
| 1646 | engine | 0 | merged components keep the binary-analysis method |
| 1647 | engine | 0 | defined `.symtab` symbols |
| 1648 | engine | 0 library rows | evidence-kind → technique mapping |
| 1681 | engine | 0 | link aliasing, `resolve_in_tree` |
| 1682 | parser | AMDGPU_MACH 64, GPU_ARCHES 5 | code-object note, bitstream and offload-bundle readers |
| 1683 | parser | 0 | archive detection and extraction |
| 1684 | parser | 0 | zstd offload bundles |
| 1685 | engine | BUNDLED_LIBRARIES 15 | defined-symbol matching; rename rule (C253) |
| 1686 | parser | 0 | one Catch2 script shape |
| 1687 | engine | BUNDLED_ALIASES 1 | nested vendored trees |
| 1688 | engine | 0 | matchers read defined symbols only |
| 1705 | engine | SYSDEPS_NAMES 23 | TheRock join, file-package edges, scope inheritance |
| 1706 | engine | FRAMEWORKS 10 | runner symbols; two test-scope rules |
| 1709 | engine | 0 | static libraries, copy folding, DT_SONAME index |
| 1710 | engine | 0 | versionless CMake packages |
| 1714 | engine | COMPILED +3 extensions | containment, vendored owners |
| 1367 | engine | 0 | CPE synthesis for closure members |
| 1375 | data | 48 CPE rows | rows and their evidence tests only |
| 1491 | engine | 0 new (82 rows moved) | the TOML table and operator precedence |

**Totals:** data 1, engine 17, parser 4.

**What this says about #1667.** No spec in the list was a pure banner, name or anchor addition: each came with engine work. Data would have covered part of each:
- the boundary class (1643);
- ncurses' extra names (1645);
- the BoringSSL alias (1687);
- the 15 fingerprint rows (1685);
- the 10 frameworks (1706);
- the 23 sysdeps names (1705);
- the 64 AMDGPU rows (1682).

The pure additions are older: expat and ncurses (#1526), PHP (#1258) and Node (#1244). Each was a prefix, a slug and a version form. That is exactly what this spec makes data, *provided the version form is one of the fixed grammars*. ncurses' date form and bzip2's `X.Y.Z, DD-Mon-YYYY` were custom functions, so each new form remains an engine change: a new grammar, after which every library using it is data.

So this slice turns "another library with a known version form" into a data change. It does not remove engine work for a new kind of evidence; nothing could.
