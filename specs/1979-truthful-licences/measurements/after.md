# After (this branch, 2026-12-18)

The branch's debug binary, the same trees and the same commands as `before.md`:

```
real_trees.sh <after> <out> offline go-agent=… kubernetes=… rustdesk=… bookstack=…
real_trees.sh <after> <out> pair vue-core=… guac=… express=… ripgrep=… flask=… guice=…
```

## Own data (`own_data.py`, offline) — SC-002

| Tree | Before | After |
|---|---|---|
| BookStack (#2043) | 149 of 149 locked packages state a licence; 0 composer components licensed | 149 licensed, each with its lock entry's licence |
| go-agent (#2056) | 63 own modules, 60 with one plain-named licence file; 0 licensed | 60 licensed: exactly the 60 with one file |
| kubernetes v1.37.0 (#2056) | 39 own modules, 34 with one plain-named file; 0 licensed | 34 licensed: exactly the 34 with one file |
| rustdesk (#2046) | 15 vcpkg components, 0 versioned, 0 licensed | 6 versioned, 4 licensed |

- **Go licence files (R6):** all 94 module licences (60 + 34) were identified as `Apache-2.0` by exact text, none became a `LicenseRef`, and each CycloneDX licence carries its file as `url`.
- **rustdesk:** the six overlay-provided dependencies the issue names are versioned from their ports (`aom@3.12.1`, `ffmpeg@7.1`, `libvpx@1.15.2`, `libyuv@1857`, `mfx-dispatch@1.35.1`, `opus@1.5.2`).
  - **Licences:** four have one (`aom` `BSD-2-Clause`, `libvpx`, `mfx-dispatch` and `opus` `BSD-3-Clause`). `ffmpeg`'s and `libyuv`'s port manifests state no licence, so none is right.
  - **C344:** `ffmpeg` (`port-version` 1) and `mfx-dispatch` (5).
  - **The five `vcpkg-*` host dependencies** are now build scope (`scope: excluded`), each a dependency of the ports that name it and no longer of the project. `libjpeg-turbo` is `libyuv`'s port dependency.

## What an online lookup adds (`licence_classes.py`, offline against online, empty cache)

| Tree | Before: doubled / differs / fill | After: doubled / differs / fill |
|---|---|---|
| express | 3 / 0 / 1 | **0** / 0 / 1 |
| vue-core | 0 / 0 / 631 | 0 / 0 / 631 |
| guac-visualizer | 0 / 0 / 905 | 0 / 0 / 905 |
| ripgrep | 0 / 0 / 51 | 0 / 0 / 51 |
| flask | 0 / 0 / 81 | 0 / 0 / 81 |
| guice | 0 / 3 / 64 | 0 / 3 / 64 |

Counts are licences.

- **express:** the 3 doubled (`type-fest` twice and `walk`) are one licence each, in the lockfile's spelling.
- **guice:** "differs" still counts 3, because the script compares the online document with the offline one, and the declared licence changed. Each of the 3 (`guice-parent`, `guice-bom`, `extensions-parent`) declares `Apache-2.0` alone in all formats, with C294 `deps-dev` and C343 `[{"source":"package","value":"The Apache Software License, Version 2.0"}]`, as clarify Q2 decided. Before, both were declared.
- **fill:** unchanged everywhere. A package with no licence of its own takes the lookup's.

## Quality bands (T020)

The quality harness's own invocation: `--offline`, CycloneDX, `--root-name`/`--root-version`, and an isolated `HOME`/`GOMODCACHE`/`GOPATH`. Scored with sbomqs v2.0.6, the corpus's pin (installed to scratch; the host has v2.1.1).

| Target | Band | Before | After |
|---|---|---|---|
| go-cobra (`a655097`) | 7.09–8.09 | 7.274 | 7.304 |
| go-kubernetes (`157e582`) | 6.54–7.54 | 6.729 | 6.741 |

The before scores equal the corpus's recorded 7.27 and 6.73 (2026-12-18), so the invocation matches the harness. Both after scores are in band, so no band is re-authored. No other quality target reads composer locks or vcpkg overlay ports, and every target scans offline (no #2044 change).
