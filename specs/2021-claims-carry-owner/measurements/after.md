# Spec 2021: after

The head binary, built from this branch. `waybill sbom scan --image <ref> --no-deep-hash --format cyclonedx-json [--profile bsi-tr-03183]`, same `HOME`, against `base.md` (main `1dc3da805`).

## SC-002: without the profile

| Image | Base vs head |
|---|---|
| `ruby:3.3-slim` | identical once `metadata.timestamp`, `serialNumber` and timestamps are masked (`jq -S`, `diff`) |
| `node:22-slim` | identical, same mask |

## SC-001: under the profile

| | `ruby:3.3-slim` base | head | `node:22-slim` base | head |
|---|---|---|---|---|
| Components | 1,841 | 2,304 | 1,820 | 2,903 |
| deb: parents, nested files | 75, 1,436 | 75, 1,436 | 81, 1,476 | 81, 1,476 |
| gem: parents, nested files | 0, 0 | 21, 467 | | |
| npm: parents, nested files | | | 0, 0 | 172, 1,083 |

The pass's own counts on the head (scan log, `BSI profile: package-owned executable files as components`):

| | ruby | node |
|---|---|---|
| added | 1,900 | 2,559 |
| not executable | 1,447 | 2,077 |
| not in the tree | 2,548 | 2,422 |
| not regular (symlinks) | 149 | 469 |
| already a component | 3 | 0 |
| of those, adopted into their owner (D8) | 3 | 0 |
| another path of one already added | 1 | 10 |
| too large, unreadable, outside the root | 0 | 0 |

- **Gem.** The ruby image's 21 gems that have files under `gems/<stem>/` all have nested files.
  - The other 67 gem directories are empty. A default gem's code is in Ruby's own library, which dpkg does not list here.
  - The 55 gem components read only from `Gemfile.lock` files that ship inside `rbs` and `typeprof` own nothing (D3).
  - Matching by gemspec path alone found only 15 of the 21. The other six (`minitest`, `power_assert`, `racc`, `rake`, `rbs`, `test-unit`) were folded into a cached `.gem` or `Gemfile.lock` entry of the same PURL, which is why gems are matched by PURL.
- **npm.** 172 of the node image's 175 npm components have nested files. Three do not:
  - `spdx-exceptions` and `spdx-license-ids` hold only JSON data, so they own nothing executable;
  - `yarn@1.22.22` is installed outside `node_modules`, at `/opt/yarn-v1.22.22`, so it owns nothing listed (D4). It goes in the follow-up tracking issue.

## Edges the derived claims treat as the old producers did not

These were read from the code, not measured: no measured tree has any of them.
- **apk:** an `R:` line before the stanza's first `P:` is now neither owned nor claimed. Before, it was claimed.
- **rpm:** a file path that is not UTF-8 is claimed in its lossy form. Before, it was claimed as the raw path, and spec 2019's pass already read the lossy form.
- **opkg:** a package with only `<name>:<arch>.list` under `usr/lib` and only `<name>.list` under `var/lib` now takes the `var/lib` list in the profile's pass. Before, it took the `usr/lib` one.
