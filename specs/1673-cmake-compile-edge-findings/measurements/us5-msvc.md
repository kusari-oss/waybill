# US5: MSVC launchers and SYSTEM includes *(measured, 2026-11-30)*

**Verdict, per spelling:**

| Spelling | Verdict |
|---|---|
| Compiler launcher (`sccache cl`, `ccache cl`) hiding `cl` | **Not reproduced.** CMake writes no launcher into `compile_commands.json` with any generator measured |
| `cl` SYSTEM include | **Reproduced**, spelled `-external:I<dir>` (the review guessed `/external:I`, which CMake did not write) |
| clang-cl SYSTEM include, `-imsvc<dir>` | **Reproduced** |
| File-API reply | **Not affected.** SYSTEM includes are structured `includes[]` with `isSystem: true`, and no fragment carries an include flag |

## Capture

- Workflow `.github/workflows/msvc-probe-1673.yml` (temporary, deleted per
  T035), **run 46471122942**, on push of `1673-cmake-compile-edge-findings`.
  Both jobs succeeded.
- **`windows-latest`:** MSVC 14.52.37025 (Visual Studio 18 Enterprise) and
  LLVM clang-cl, in a `vcvars64` environment, with CMake **4.4.5** (PyPI, in a
  venv). Matrix {cl, clang-cl} × {Ninja, NMake Makefiles} × {plain, launcher via
  `CMAKE_C_COMPILER_LAUNCHER` = a `.cmd` pass-through, SYSTEM include}.
- **`ubuntu-24.04`:** cc, CMake 4.4.5, {Ninja, Unix Makefiles} × the same three
  configurations.
- Locally (research R5): macOS, CMake 4.5.1, Unix Makefiles agrees.
- Reduced captures: `msvc-probe/captures/<config>/{compile_commands.json,target-app.json}`;
  summary by `msvc-probe/summarise.py <artifacts>`.

```text
cc-ninja-launcher | db: first=['cc', 'inc'] launcher=False incs=['-I(own)', '-I(dep)'] | api: includes=['own', 'dep'] fragment-incs=[]
cc-ninja-plain | db: first=['cc', 'inc'] launcher=False incs=['-I(own)', '-I(dep)'] | api: includes=['own', 'dep'] fragment-incs=[]
cc-ninja-system | db: first=['cc', 'inc'] launcher=False incs=['-I(own)', '-isystem(dep)'] | api: includes=['own', 'dep+sys'] fragment-incs=[]
cc-unixmakefiles-launcher | db: first=['cc', 'inc'] launcher=False incs=['-I(own)', '-I(dep)'] | api: includes=['own', 'dep'] fragment-incs=[]
cc-unixmakefiles-plain | db: first=['cc', 'inc'] launcher=False incs=['-I(own)', '-I(dep)'] | api: includes=['own', 'dep'] fragment-incs=[]
cc-unixmakefiles-system | db: first=['cc', 'inc'] launcher=False incs=['-I(own)', '-isystem(dep)'] | api: includes=['own', 'dep+sys'] fragment-incs=[]
cl-ninja-launcher | db: first=['Program', 'Microsoft'] launcher=False incs=['-I(own)', '-I(dep)'] | api: includes=['own', 'dep'] fragment-incs=[]
cl-ninja-plain | db: first=['Program', 'Microsoft'] launcher=False incs=['-I(own)', '-I(dep)'] | api: includes=['own', 'dep'] fragment-incs=[]
cl-ninja-system | db: first=['Program', 'Microsoft'] launcher=False incs=['-I(own)', '-external:I(dep)'] | api: includes=['own', 'dep+sys'] fragment-incs=[]
cl-nmakemakefiles-launcher | db: first=['Program', 'Microsoft'] launcher=False incs=['-I(own)', '-I(dep)'] | api: includes=['own', 'dep'] fragment-incs=[]
cl-nmakemakefiles-plain | db: first=['Program', 'Microsoft'] launcher=False incs=['-I(own)', '-I(dep)'] | api: includes=['own', 'dep'] fragment-incs=[]
cl-nmakemakefiles-system | db: first=['Program', 'Microsoft'] launcher=False incs=['-I(own)', '-external:I(dep)'] | api: includes=['own', 'dep+sys'] fragment-incs=[]
clang-cl-ninja-launcher | db: first=['Program', 'clang-cl.exe'] launcher=False incs=['-I(own)', '-I(dep)'] | api: includes=['own', 'dep'] fragment-incs=[]
clang-cl-ninja-plain | db: first=['Program', 'clang-cl.exe'] launcher=False incs=['-I(own)', '-I(dep)'] | api: includes=['own', 'dep'] fragment-incs=[]
clang-cl-ninja-system | db: first=['Program', 'clang-cl.exe'] launcher=False incs=['-I(own)', '-imsvc(dep)'] | api: includes=['own', 'dep+sys'] fragment-incs=[]
clang-cl-nmakemakefiles-launcher | db: first=['Program', 'clang-cl.exe'] launcher=False incs=['-I(own)', '-I(dep)'] | api: includes=['own', 'dep'] fragment-incs=[]
clang-cl-nmakemakefiles-plain | db: first=['Program', 'clang-cl.exe'] launcher=False incs=['-I(own)', '-I(dep)'] | api: includes=['own', 'dep'] fragment-incs=[]
clang-cl-nmakemakefiles-system | db: first=['Program', 'clang-cl.exe'] launcher=False incs=['-I(own)', '-imsvc(dep)'] | api: includes=['own', 'dep+sys'] fragment-incs=[]
```

(`first=['Program', …]` is the summariser splitting `"C:\Program Files\…\cl.exe"`
on spaces. The real first argument is the quoted compiler path, which the reader's
Windows splitter keeps whole.)

A raw `cl` SYSTEM command, for reference:

```text
"C:\Program Files\Microsoft Visual Studio\18\Enterprise\VC\Tools\MSVC\14.52.37025\bin\Hostx64\x64\cl.exe"  /nologo -ID:\a\…\project\inc -external:ID:\a\…\prefix\include -external:W0 /DWIN32 …
```

## Fix (T026)

`include_flags` (`build_tree/compile_db.rs`) reads `-external:I` and `-imsvc`
for MSVC-style compilers, beside `/I`. `/external:I` is not added, because no
capture shows it (contract C4). `-external:W0` matches none of the flags. The
file-API path shares `include_flags` for its fragments, but the captures show it
needs nothing.

## Deviation from T023/T024 (recorded)

The captures name `D:\a\…` runner paths, which can't be materialised as a
scannable tree on a POSIX host. As in spec 1653, the evidence is unit tests on
the captured databases (`build_tree/testdata/msvc/*.json`, `include_str!`):

- `msvc_system_includes_read_as_the_plain_capture`: every SYSTEM capture (cl and
  clang-cl × Ninja and NMake) gives the same include directories as the plain
  capture. It **failed on the unfixed code** (cl-ninja-system lost
  `prefix/include`).
- `a_launcher_does_not_appear_in_the_captured_database`: passes on the unfixed
  code (not reproduced) and is kept as a regression guard.

Side observation, out of scope: on a POSIX host, `absolute()` joins a `D:\…`
include to the unit's directory rather than taking it as absolute. A Windows
build tree's paths can't match local paths in any case, so it changes nothing
observable. Noted only because the tests compare from the repository-relative
part on.

## Mutations

| Mutation | Result |
|---|---|
| remove `-external:I` | `msvc_system_includes_read_as_the_plain_capture` fails on `cl-ninja-system` |
| remove `-imsvc` | it fails on `clang-cl-ninja-system` |

Reverted; confirmed clean.
