# Data Model: truthful identities II (spec 1981)

No new stored data; this changes what readers put on the components they emit, and one document-level count.

## Coordinate (per reader)

| Reader | Input | Emitted identity | Tier | `requirement-ranges` | Source files |
|---|---|---|---|---|---|
| Maven | `<dependency>` with `${…}` in group/artifact | expanded `pkg:maven/<group>/<artifact>@<version>` | as today | as today | as today |
| Maven | still holds `${` after expansion | none (C341 record, unread count) | — | — | — |
| vcpkg | `version>=` only | `pkg:vcpkg/<name>` | design | `>=<floor>` | `vcpkg.json` |
| vcpkg | `overrides` pin, or overlay port | `pkg:vcpkg/<name>@<version>` | source | — | as today |
| conan | lock entry `name/ver[@u/c]#rrev[%ts]` | `pkg:conan/<name>@<ver>?rrev=<rrev>[&user=u&channel=c]` | source | — | `conan.lock` (+ recipe when it names it) |
| conan | recipe entry, no lock | `pkg:conan/<name>[@<ver>]` | design | the range token, when ranged | recipe |
| conan | recipe entry absent from a present lock | as the recipe gives it | design | the range token, when ranged | recipe |
| Gradle | `config boot.k` (map ref), `config("g:a:v")`, comma lists | `pkg:maven/<g>/<a>[@<v>]` | as today (design) | as today | the build file's project |
| Gradle | any other external-looking argument | none (C341 record, unread count) | — | — | — |
| pip | `name @ git+URL@ref`, unlocked | `pkg:pypi/<name>?vcs_url=git+URL@ref` | design | — | `requirements.txt` |
| Pants, uv | locked git source | `pkg:pypi/<norm>@<ver>?vcs_url=<git source>` | source | — | the lock |
| pip + Pants/uv | requirement reconciled with its lock entry | the lock entry's identity | source | the requirement's range | both files |

## Reconciliation match (Python)

- **Merged when** the ecosystem is `pypi`, the normalised name matches, the namespace matches (none for pypi), and either:
  - **same directory:** the design entry and a source entry share a directory (today's rule), or
  - **one resolve:** the source entry is a direct requirement of exactly one Pants resolve.
- **Not merged when** the name is direct in two or more resolves, or the two entries share no directory and no resolve.
- **The survivor** is the source-tier entry, with the design entry's source files and ranges added.

## Dedup and reconciler keys

| Key | Today | After |
|---|---|---|
| deduplicator | (ecosystem, name, version, parent_purl, pants-namespace, content hash, cargo qualifiers) | the same, plus the purl namespace |
| reconciler `MatchKey` | (ecosystem, raw name, manifest dir) | (ecosystem, namespace, name normalised for pypi, manifest dir or resolve) |

## Unread declaration (C341 record)

The spec's "unread declaration" is stored in the existing C341 field, `waybill:unnamed-declarations`; the field's name predates this spec.

`{file, declaration, reason}` (existing shape, `identity_records.rs`). New `reason` values:

| Reason | Ecosystem | When |
|---|---|---|
| `maven-placeholder-unresolved` | maven | A dependency's group or artifact holds `${` after expansion. |
| `gradle-notation-unread` | gradle | An argument after a configuration name that is not a quoted coordinate, a map reference or a known non-external call. |
| `conan-lock-unsupported` | conan | A `conan.lock` whose `version` is not `0.5`. |
| `gradle-variable-unresolved` (existing) | gradle | Already recorded today; now counted too. |

## Graph-completeness reason (C105)

`declarations-unread: <n> <ecosystem>[, <n> <ecosystem>]`. The ecosystems are sorted, and `n` is the count of the records above for each. It sits beside other reasons, joined with `; `. With any count, C104 is `partial`, or `unknown` when the component set is empty.
