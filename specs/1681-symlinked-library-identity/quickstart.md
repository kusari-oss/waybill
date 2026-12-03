# Quickstart: checking spec 1681

## Synthetic tree, locally

The fixture is built by the test, using `waybill-fixture-*` names:

```text
tree/
  lib/libwaybill-fixture-x.so.1.2.3      shared library, SONAME libwaybill-fixture-x.so.1
  lib/libwaybill-fixture-x.so.1  -> libwaybill-fixture-x.so.1.2.3
  lib/libwaybill-fixture-x.so    -> libwaybill-fixture-x.so.1
  lib/out.so     -> ../../elsewhere/f     (outside the root)
  lib/gone.so    -> nowhere                (dangling)
  opt/app/lib/libwaybill-fixture-y.so.2    reached only through RUNPATH $ORIGIN/../lib
  opt/app/bin/tool                         NEEDED libwaybill-fixture-x.so.1, libwaybill-fixture-y.so.2, libc.so.6
```

```sh
waybill sbom scan --path tree --format cyclonedx-json,spdx-2.3-json,spdx-3-json \
  --output cyclonedx-json=t.cdx.json --output spdx-2.3-json=t.spdx23.json --output spdx-3-json=t.spdx3.json
```

Expect:
- **`libwaybill-fixture-x.so.1.2.3`:** one component, whose occurrences are its own path and both links.
- **`tool`:** depends on that component and, if research R2 put `RUNPATH` in scope, on `libwaybill-fixture-y.so.2`'s.
- **`libc.so.6`:** stays a soname component, because it resolves nowhere in the tree.
- **`out.so`:** as today.
- **`gone.so`:** no component.

## SDK fixture, CI only

Dispatch `measure-full` in `kusari-sandbox/waybill-fixture-therock-sdk` with `waybill_ref=<this branch>` and `base_ref=main`. Then run:

```sh
python3 -I -B specs/1681-symlinked-library-identity/measurements/analyze.py \
  <census-linkage artifact>/linkage.json <measure-full artifact>/branch.cdx.json
```

Expect:
- **(a):** no file component that exists only through links (SC-001), and no file hash on more than one component because of links (SC-002).
- **(b):** linkage-named components that resolve in the tree are gone (SC-003).

Never download or scan the SDK tarball locally.
