# Contract: pkg-config link names (US2, FR-004 to FR-006)

## Reading a `.pc` file

1. Define `pcfiledir` as the directory holding the `.pc` file.
2. Read variable definitions in order, expanding `${name}` from earlier definitions; `$$` is `$`. An undefined variable stays as written. Any path still holding `${` afterwards attributes nothing.
3. Read the `Libs:` line, expanded. Split it as the shell would, honouring quotes and `\`-escapes, as the reader already does for other fields.
   - `-L<dir>` or `-L <dir>`: add `<dir>` to the line's directories, in order.
   - `-l<name>` or `-l <name>`: a link name, paired with every `-L` directory before it on the line.
   - Anything else is ignored.
4. `Libs.private:`, `Requires:` and `Cflags:` are not read for this.

## Matching files

For a record R with link names `{(dir, name)}`, a binary file component F is attributed to R when F's path, or one of its alias paths (spec 1681), equals one of:
- `<dir>/lib<name>.so`;
- `<dir>/lib<name>.so.<digits>(.<digits>)*`;
- `<dir>/lib<name>.a`.

`<dir>` is resolved against the scan root, and must lie inside it.

- **Binary role is not consulted.** The record names the file itself.
- **Record-name matching** (`names_library`, shared libraries only) is unchanged.
- **Several records naming one file:** each lists it. Spec 1705's file → package edge needs them all to state one version.
- **No match:** nothing is created, neither a component nor an edge.

## SDK prediction basis

Upper bound by file name: 11 files.
- six libnl libraries;
- `libcap.so`, `libcap.a`, `libpsx.so`, `libpsx.a`;
- `lib/rdc/grpc/lib/libcares.a`.

The exact list comes from this contract's resolver, run before the measuring run.
