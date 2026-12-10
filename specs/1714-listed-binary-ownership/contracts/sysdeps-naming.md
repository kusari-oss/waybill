# Contract: TheRock sysdeps upstream names (US4, FR-011, FR-012)

Applies only with a TheRock manifest at the scan root, to a renamed system library: a file component with a path matching `lib/rocm_sysdeps/lib/librocm_sysdeps_<stem>…` that no record lists.

## Upstream name

1. **From the table:** `SYSDEPS_NAMES[<stem>]`, when it has a row, where `<stem>` is read from whichever of the component's paths is a `librocm_sysdeps_*` file. Under FR-012 that is not only the first path. The rows match the tree's own record names, which a build directory does not always: `dw` → `libdw`, built in `elfutils/`.
2. **Otherwise from the build path:** when the binary's finding has `sysdeps_dir = Some(name)`, exactly one `third-party/sysdeps/linux/<name>/` directory among its compiled paths, the upstream is `<name>`.
3. **Otherwise nothing.** The file is unchanged.

## Then, unchanged from spec 1705

- **Records of the upstream name in one version:** they contain the file (FR-018; spec 1705 gave the file a `dependsOn` edge to them).
- **Otherwise:** a versionless `pkg:generic/<name>` component, C55 `therock-sysdeps`, contains the file.

## Measured basis

- **Paths:** `librocm_sysdeps_nl_3.so.200`'s paths are under `output/build/third-party/sysdeps/linux/libnl/source`, and `librocm_sysdeps_asm.so.1`'s under `…/linux/elfutils/build`.
- **The table** has no row for nl, cap, psx, bz2, asm or gallium_drv_video.
- **Today:** `sysdeps_named=2`.
