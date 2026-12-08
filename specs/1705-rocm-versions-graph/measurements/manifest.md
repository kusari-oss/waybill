# FR-002: TheRock's manifest

**Where it is:**
- SDK: `share/therock/therock_manifest.json`.
- Core wheel: `_rocm_sdk_core/share/therock/therock_manifest.json`.
- The libraries and devel wheels carry none.

**What it holds** (both copies):
- `the_rock_commit`, `github_job`, `github_run_id`;
- `rocm_package_version`, `rocm_version`;
- `flags`;
- `submodules[]`, each with `submodule_name`, `submodule_path`, `submodule_url`, `pin_sha` and `patches[]`.

The SDK has 10 submodules. The core wheel (10.1.0, commit `b324869f`) has 11, adding `rocm-docs`.

**How binaries match (FR-008):** an embedded compiled-source path containing `/<submodule_path>/` as whole segments. The paths are absolute build paths under `/__w/rockrel/rockrel/` (wheels) or TheRock's CI workspace (SDK). Matches in the SDK:
- `rocm-libraries` 722;
- `rocm-systems` 182;
- `llvm-project` (`compiler/amd-llvm`) 27;
- `rocgdb` 7.

Another 172 ELF files carry source paths that match no submodule. They are under `/builddir/build/BUILD/gcc-…` (the toolchain), `/home/runner/_work/TheRock` and relative `../source` paths (the sysdeps), so they are expected.

**FR-007's cases, measured (`baseline.md` h):**
- **several:** `rocm-libraries`, `rocm-systems`, `llvm-project`;
- **none:** every other submodule.

No submodule's binaries all belong to one record, so the SDK has no merge. Every record whose binaries lie under a submodule gains its repository and pin as its source; that is 35 records in the SDK.

**Predicted effect on C225 `embedded-paths` (SDK):** 223 `no-versioned-match` minus the binaries without a package that match a submodule. Those are 121 + 134 + 20 + 7 = 282 at most, of which the ones counted as `no-versioned-match` today move to the new `submodule` count. Predicted: **`no-versioned-match` falls from 223 to ≤60.**

**Build paths `/build/<domain>/<subproject>/`** name TheRock's own subprojects (`core/clr`, `math-libs/rocRAND`). They are finer than submodules, but the manifest does not list them, so mapping one to a submodule would need TheRock's build layout written into waybill. They are not used.
