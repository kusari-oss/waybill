# Contract: what the documents say

The same package URL in CycloneDX (`components[].purl`), SPDX 2.3 (`externalRefs[]` of type `purl`) and SPDX 3 (`software_packageUrl`), FR-008.

## Wildcard pins

| `requirements.txt` line | Package URL |
|---|---|
| `waybill-fixture-a==3.13.*` | `pkg:pypi/waybill-fixture-a` |
| `waybill-fixture-d == 1.*` | `pkg:pypi/waybill-fixture-d` |
| `waybill-fixture-e==1.0.*,!=1.0.3` | `pkg:pypi/waybill-fixture-e` |
| `waybill-fixture-b===1.0` | `pkg:pypi/waybill-fixture-b` (unchanged) |
| `waybill-fixture-c==2.0` | `pkg:pypi/waybill-fixture-c@2.0` (unchanged) |

Each versionless entry keeps `waybill:requirement-ranges` holding its declaration. No annotation is added or renamed.

## Package notes

Example notes for a deb package `waybill-fixture-libc@1.0-1`, arch `amd64`:

| Note OS keys | Scan `os-release` | Package URL |
|---|---|---|
| `"os":"ubuntu","osVersion":"24.04"` | none | `pkg:deb/ubuntu/waybill-fixture-libc@1.0-1?arch=amd64&distro=ubuntu-24.04` |
| `"os":"ubuntu"` | none | `pkg:deb/ubuntu/waybill-fixture-libc@1.0-1?arch=amd64` |
| `"os":"ubuntu"` | `ID=debian`, `VERSION_ID=12` | `pkg:deb/ubuntu/waybill-fixture-libc@1.0-1?arch=amd64` |
| `"os":"ubuntu"` | `ID=ubuntu`, `VERSION_ID=24.04` | `pkg:deb/ubuntu/waybill-fixture-libc@1.0-1?arch=amd64&distro=ubuntu-24.04` |
| `"os":"ubuntu","distro":"debian"` | none | `pkg:deb/ubuntu/…` |
| `"distro":"debian"` | `ID=ubuntu`, `VERSION_ID=24.04` | `pkg:deb/debian/waybill-fixture-libc@1.0-1?arch=amd64` (was `&distro=debian-24.04`) |
| none | `ID=debian`, `VERSION_ID=12` | `pkg:deb/debian/waybill-fixture-libc@1.0-1?arch=amd64&distro=debian-12` (unchanged) |
| none | none | `pkg:deb/debian/waybill-fixture-libc@1.0-1?arch=amd64` (unchanged) |

rpm: `"os":"rhel","osVersion":"9"` gives `pkg:rpm/redhat/…&distro=redhat-9`. apk: `"os":"wolfi"` gives `pkg:apk/wolfi/…`. alpm (`"os":"arch"`) and an unknown type (`"type":"waybill-fixture-pm"`, which gives `pkg:generic/…`) are unchanged by `os` (FR-007).

Qualifier order follows the existing emitter (`arch`, then `distro`), unchanged.
