# After the change (T029, T030)

## The probe, head (`authors-probe.sh`, `WAYBILL_FIXED_TIMESTAMP=2026-01-01T00:00:00Z`)

```text
gem	pkg:gem/waybill-fixture-gem@1.0.0	cdx.supplier=RubyGems	cdx.authors=[{"name": "Waybill Fixture Author"}, {"name": "Second Author"}]	spdx2.supplier=Organization: RubyGems	spdx2.originator=Person: Waybill Fixture Author	spdx3.suppliedBy=Organization:RubyGems	spdx3.originatedBy=["Person:Waybill Fixture Author", "Person:Second Author"]
npm	pkg:npm/%40waybill-fixture/scoped@1.0.0	cdx.supplier=@waybill-fixture	cdx.authors=[{"email": "scoped@example.invalid", "name": "Scoped Author"}]	spdx2.supplier=Organization: @waybill-fixture	spdx2.originator=Person: Scoped Author (scoped@example.invalid)	spdx3.suppliedBy=Organization:@waybill-fixture	spdx3.originatedBy=["Person:Scoped Author <scoped@example.invalid>"]
npm	pkg:npm/waybill-fixture-npm@1.0.0	cdx.supplier=npmjs.com	cdx.authors=[{"email": "author@example.invalid", "name": "Waybill Fixture Author"}]	spdx2.supplier=Organization: npmjs.com	spdx2.originator=Person: Waybill Fixture Author (author@example.invalid)	spdx3.suppliedBy=Organization:npmjs.com	spdx3.originatedBy=["Person:Waybill Fixture Author <author@example.invalid>"]
npm	pkg:npm/waybill-fixture-app@1.0.0	cdx.supplier=-	cdx.authors="-"	spdx2.supplier=-	spdx2.originator=-	spdx3.suppliedBy=-	spdx3.originatedBy="-"
npm-no-node-modules	pkg:npm/%40waybill-fixture/scoped@1.0.0	cdx.supplier=@waybill-fixture	cdx.authors="-"	spdx2.supplier=Organization: @waybill-fixture	spdx2.originator=-	spdx3.suppliedBy=Organization:@waybill-fixture	spdx3.originatedBy="-"
npm-no-node-modules	pkg:npm/waybill-fixture-npm@1.0.0	cdx.supplier=npmjs.com	cdx.authors="-"	spdx2.supplier=Organization: npmjs.com	spdx2.originator=-	spdx3.suppliedBy=Organization:npmjs.com	spdx3.originatedBy="-"
npm-no-node-modules	pkg:npm/waybill-fixture-app@1.0.0	cdx.supplier=-	cdx.authors="-"	spdx2.supplier=-	spdx2.originator=-	spdx3.suppliedBy=-	spdx3.originatedBy="-"
pip	pkg:pypi/waybill-fixture-pip2@1.0.0	cdx.supplier=PyPI	cdx.authors=[{"email": "first@example.invalid", "name": "First Author"}, {"email": "second@example.invalid", "name": "Second Author"}]	spdx2.supplier=Organization: PyPI	spdx2.originator=Person: First Author (first@example.invalid)	spdx3.suppliedBy=Organization:PyPI	spdx3.originatedBy=["Person:First Author <first@example.invalid>", "Person:Second Author <second@example.invalid>"]
pip	pkg:pypi/waybill-fixture-pip@1.0.0	cdx.supplier=PyPI	cdx.authors=[{"email": "author@example.invalid", "name": "Waybill Fixture Author"}]	spdx2.supplier=Organization: PyPI	spdx2.originator=Person: Waybill Fixture Author (author@example.invalid)	spdx3.suppliedBy=Organization:PyPI	spdx3.originatedBy=["Person:Waybill Fixture Author <author@example.invalid>"]
main-npm	pkg:npm/waybill-fixture-app@1.2.0	cdx.supplier=-	cdx.authors=[{"email": "app@example.invalid", "name": "App Author"}]	spdx2.supplier=-	spdx2.originator=Person: App Author (app@example.invalid)	spdx3.suppliedBy=-	spdx3.originatedBy=["Person:App Author <app@example.invalid>"]
main-pypi	pkg:pypi/waybill-fixture-app@1.2.0	cdx.supplier=-	cdx.authors=[{"email": "app@example.invalid", "name": "App Author"}]	spdx2.supplier=-	spdx2.originator=Person: App Author (app@example.invalid)	spdx3.suppliedBy=-	spdx3.originatedBy=["Person:App Author <app@example.invalid>"]
main-gem	pkg:gem/waybill-fixture-app@1.2.0	cdx.supplier=-	cdx.authors=[{"name": "App Author"}]	spdx2.supplier=-	spdx2.originator=Person: App Author	spdx3.suppliedBy=-	spdx3.originatedBy=["Person:App Author"]
main-nuget	pkg:nuget/WaybillFixture.App@1.2.0	cdx.supplier=-	cdx.authors=[{"name": "App Author"}]	spdx2.supplier=-	spdx2.originator=Person: App Author	spdx3.suppliedBy=-	spdx3.originatedBy=["Person:App Author"]
main-cargo	pkg:cargo/waybill-fixture-app@1.2.0	cdx.supplier=-	cdx.authors=[{"email": "app@example.invalid", "name": "App Author"}]	spdx2.supplier=-	spdx2.originator=Person: App Author (app@example.invalid)	spdx3.suppliedBy=-	spdx3.originatedBy=["Person:App Author <app@example.invalid>"]
control	pkg:pypi/waybill-fixture-plain@1.0.0	cdx.supplier=PyPI	cdx.authors="-"	spdx2.supplier=Organization: PyPI	spdx2.originator=-	spdx3.suppliedBy=Organization:PyPI	spdx3.originatedBy="-"
creator	cdx.metadata.authors=[{"name": "waybill"}, {"email": "creator@example.invalid", "name": "Waybill Fixture Creator"}]
creator	cdx.metadata.manufacturer={"name": "Waybill Fixture Org", "url": ["https://example.invalid"]}
creator	spdx2.creators=["Tool: waybill-0.22.1-dev", "Organization: waybill contributors", "Person: Waybill Fixture Creator (creator@example.invalid)", "Organization: Waybill Fixture Org"]
creator	spdx3.Person={"externalIdentifier": [{"externalIdentifierType": "email", "identifier": "creator@example.invalid", "type": "ExternalIdentifier"}], "name": "Waybill Fixture Creator", "type": "Person"}
creator	spdx3.Organization={"externalIdentifier": [{"externalIdentifierType": "urlScheme", "identifier": "https://example.invalid", "type": "ExternalIdentifier"}], "name": "Waybill Fixture Org", "type": "Organization"}
```

- **Installed packages:** no supplier names a person; every declared author is an author with its email; `The Maintainer` appears nowhere; the npm rows with and without `node_modules/` give the same suppliers.
- **Own packages:** no registry supplier in any format; the manifest's authors are authors (gem and nuget without email: a gemspec's `email` is not read; the csproj declares none). The npm tree's own `waybill-fixture-app@1.0.0` loses `npmjs.com` too.
- **Creators:** the email and URL in each format's own slot; SPDX 2.3 omits the organisation's URL.
- **The control:** unchanged.

## Whole documents, base against head (`check.py --pair`, 30 documents: 10 trees × 3 formats)

Both probes run with a fixed timestamp (the first pair run, without it, differed only in SPDX `annotationDate` and `created`). As built, `check.py`'s pair mode now masks only `creationInfo.created` (it dropped the whole `creationInfo`, hiding SPDX 2.3 `creators`); controls still 15 of 15.

- **30 of 30 equal** outside the predicted kinds. The control tree's three documents are equal with **no notes**; every other document's notes are the predicted authorship and creator changes:

```text
creator.cyclonedx-json.json authorship pkg:npm/waybill-fixture-app@1.2.0: ('npmjs.com', []) -> (None, ['App Author <app@example.invalid>'])
creator.cyclonedx-json.json creators: ['cdx author Waybill Fixture Creator <creator@example.invalid>', 'cdx author waybill', 'cdx manufacturer {"name": "Waybill Fixture Org (https://example.invalid)"}'] -> ['cdx author Waybill Fixture Creator <creator@example.invalid>', 'cdx author waybill', 'cdx manufacturer {"name": "Waybill Fixture Org", "url": ["https://example.invalid"]}']
creator.spdx-2.3-json.json authorship pkg:npm/waybill-fixture-app@1.2.0: ('Organization: npmjs.com', []) -> (None, ['Person: App Author (app@example.invalid)'])
creator.spdx-3-json.json authorship pkg:npm/waybill-fixture-app@1.2.0: ('npmjs.com', []) -> (None, ['App Author <app@example.invalid>'])
creator.spdx-3-json.json creators: ['spdx3 https://waybill.kusari.dev/spdx3/doc-ROTMTZXVUDKBD5L5ML35WIAZ/agent/waybill-contributors waybill contributors', 'spdx3 https://waybill.kusari.dev/spdx3/doc-ROTMTZXVUDKBD5L5ML35WIAZ/org/Waybill-Fixture-Org--https---example.invalid--IMLM773HYMCUGL5X Waybill Fixture Org (https://example.invalid)', 'spdx3 https://waybill.kusari.dev/spdx3/doc-ROTMTZXVUDKBD5L5ML35WIAZ/person/Waybill-Fixture-Creator--creator-example.invalid--NGOH6JD5Q6A4NSV4 Waybill Fixture Creator <creator@example.invalid>'] -> ['spdx3 https://waybill.kusari.dev/spdx3/doc-ROTMTZXVUDKBD5L5ML35WIAZ/agent/waybill-contributors waybill contributors', 'spdx3 https://waybill.kusari.dev/spdx3/doc-ROTMTZXVUDKBD5L5ML35WIAZ/org/Waybill-Fixture-Org--https---example.invalid--IMLM773HYMCUGL5X Waybill Fixture Org url=https://example.invalid', 'spdx3 https://waybill.kusari.dev/spdx3/doc-ROTMTZXVUDKBD5L5ML35WIAZ/person/Waybill-Fixture-Creator--creator-example.invalid--NGOH6JD5Q6A4NSV4 Waybill Fixture Creator <creator@example.invalid>']
gem.cyclonedx-json.json authorship pkg:gem/waybill-fixture-gem@1.0.0: ('Waybill Fixture Author, Second Author', []) -> ('RubyGems', ['Waybill Fixture Author', 'Second Author'])
gem.spdx-2.3-json.json authorship pkg:gem/waybill-fixture-gem@1.0.0: ('Organization: Waybill Fixture Author, Second Author', []) -> ('Organization: RubyGems', ['Person: Waybill Fixture Author'])
gem.spdx-3-json.json authorship pkg:gem/waybill-fixture-gem@1.0.0: ('Waybill Fixture Author, Second Author', []) -> ('RubyGems', ['Second Author', 'Waybill Fixture Author'])
main-cargo.cyclonedx-json.json authorship pkg:cargo/waybill-fixture-app@1.2.0: None -> (None, ['App Author <app@example.invalid>'])
main-cargo.spdx-2.3-json.json authorship pkg:cargo/waybill-fixture-app@1.2.0: None -> (None, ['Person: App Author (app@example.invalid)'])
main-cargo.spdx-3-json.json authorship pkg:cargo/waybill-fixture-app@1.2.0: None -> (None, ['App Author <app@example.invalid>'])
main-gem.cyclonedx-json.json authorship pkg:gem/waybill-fixture-app@1.2.0: ('RubyGems', []) -> (None, ['App Author'])
main-gem.spdx-2.3-json.json authorship pkg:gem/waybill-fixture-app@1.2.0: ('Organization: RubyGems', []) -> (None, ['Person: App Author'])
main-gem.spdx-3-json.json authorship pkg:gem/waybill-fixture-app@1.2.0: ('RubyGems', []) -> (None, ['App Author'])
main-nuget.cyclonedx-json.json authorship pkg:nuget/WaybillFixture.App@1.2.0: ('nuget.org', []) -> (None, ['App Author'])
main-nuget.spdx-2.3-json.json authorship pkg:nuget/WaybillFixture.App@1.2.0: ('Organization: nuget.org', []) -> (None, ['Person: App Author'])
main-nuget.spdx-3-json.json authorship pkg:nuget/WaybillFixture.App@1.2.0: ('nuget.org', []) -> (None, ['App Author'])
main-pypi.cyclonedx-json.json authorship pkg:pypi/waybill-fixture-app@1.2.0: ('PyPI', []) -> (None, ['App Author <app@example.invalid>'])
main-pypi.spdx-2.3-json.json authorship pkg:pypi/waybill-fixture-app@1.2.0: ('Organization: PyPI', []) -> (None, ['Person: App Author (app@example.invalid)'])
main-pypi.spdx-3-json.json authorship pkg:pypi/waybill-fixture-app@1.2.0: ('PyPI', []) -> (None, ['App Author <app@example.invalid>'])
npm-no-node-modules.cyclonedx-json.json authorship pkg:npm/waybill-fixture-app@1.0.0: ('npmjs.com', []) -> None
npm-no-node-modules.spdx-2.3-json.json authorship pkg:npm/waybill-fixture-app@1.0.0: ('Organization: npmjs.com', []) -> None
npm-no-node-modules.spdx-3-json.json authorship pkg:npm/waybill-fixture-app@1.0.0: ('npmjs.com', []) -> None
npm.cyclonedx-json.json authorship pkg:npm/%40waybill-fixture/scoped@1.0.0: ('Scoped Author <scoped@example.invalid>', []) -> ('@waybill-fixture', ['Scoped Author <scoped@example.invalid>'])
npm.cyclonedx-json.json authorship pkg:npm/waybill-fixture-app@1.0.0: ('npmjs.com', []) -> None
npm.cyclonedx-json.json authorship pkg:npm/waybill-fixture-npm@1.0.0: ('Waybill Fixture Author <author@example.invalid>', []) -> ('npmjs.com', ['Waybill Fixture Author <author@example.invalid>'])
npm.spdx-2.3-json.json authorship pkg:npm/%40waybill-fixture/scoped@1.0.0: ('Organization: Scoped Author <scoped@example.invalid>', []) -> ('Organization: @waybill-fixture', ['Person: Scoped Author (scoped@example.invalid)'])
npm.spdx-2.3-json.json authorship pkg:npm/waybill-fixture-app@1.0.0: ('Organization: npmjs.com', []) -> None
npm.spdx-2.3-json.json authorship pkg:npm/waybill-fixture-npm@1.0.0: ('Organization: Waybill Fixture Author <author@example.invalid>', []) -> ('Organization: npmjs.com', ['Person: Waybill Fixture Author (author@example.invalid)'])
npm.spdx-3-json.json authorship pkg:npm/%40waybill-fixture/scoped@1.0.0: ('Scoped Author <scoped@example.invalid>', []) -> ('@waybill-fixture', ['Scoped Author <scoped@example.invalid>'])
npm.spdx-3-json.json authorship pkg:npm/waybill-fixture-app@1.0.0: ('npmjs.com', []) -> None
npm.spdx-3-json.json authorship pkg:npm/waybill-fixture-npm@1.0.0: ('Waybill Fixture Author <author@example.invalid>', []) -> ('npmjs.com', ['Waybill Fixture Author <author@example.invalid>'])
pip.cyclonedx-json.json authorship pkg:pypi/waybill-fixture-pip2@1.0.0: ('First Author <first@example.invalid>, Second Author <second@example.invalid>', []) -> ('PyPI', ['First Author <first@example.invalid>', 'Second Author <second@example.invalid>'])
pip.cyclonedx-json.json authorship pkg:pypi/waybill-fixture-pip@1.0.0: ('Waybill Fixture Author <author@example.invalid>', []) -> ('PyPI', ['Waybill Fixture Author <author@example.invalid>'])
pip.spdx-2.3-json.json authorship pkg:pypi/waybill-fixture-pip2@1.0.0: ('Organization: First Author <first@example.invalid>, Second Author <second@example.invalid>', []) -> ('Organization: PyPI', ['Person: First Author (first@example.invalid)'])
pip.spdx-2.3-json.json authorship pkg:pypi/waybill-fixture-pip@1.0.0: ('Organization: Waybill Fixture Author <author@example.invalid>', []) -> ('Organization: PyPI', ['Person: Waybill Fixture Author (author@example.invalid)'])
pip.spdx-3-json.json authorship pkg:pypi/waybill-fixture-pip2@1.0.0: ('First Author <first@example.invalid>, Second Author <second@example.invalid>', []) -> ('PyPI', ['First Author <first@example.invalid>', 'Second Author <second@example.invalid>'])
pip.spdx-3-json.json authorship pkg:pypi/waybill-fixture-pip@1.0.0: ('Waybill Fixture Author <author@example.invalid>', []) -> ('PyPI', ['Waybill Fixture Author <author@example.invalid>'])
```

## The bench fixtures (T030; fixtures pin `891f634`, `benchmark/source-tier`, `--offline`, CycloneDX, fixed timestamp)

| Fixture | Base bytes | Head bytes | `check.py --pair` | Notes |
|---|---|---|---|---|
| `bazel-monorepo-medium` | 52134 | 52134 | equal | 0 |
| `cargo-workspace-medium` | 89516 | 89516 | equal | 0 |
| `cmake-project-medium` | 136476 | 136476 | equal | 0 |
| `conan-project-medium` | 82980 | 82980 | equal | 0 |
| `gem-bundler-small` | 59682 | 59682 | equal | 0 |
| `go-module-medium` | 103023 | 103023 | equal | 0 |
| `gradle-multi-project-medium` | 134797 | 134797 | equal | 0 |
| `maven-multi-module-medium` | 127386 | 127386 | equal | 0 |
| `npm-monorepo-medium` | 102101 | 101930 | equal | 3 |
| `nuget-solution-medium` | 85671 | 85671 | equal | 0 |
| `pip-poetry-medium` | 87023 | 90436 | equal | 37 |
| `vcpkg-project-medium` | 128421 | 128421 | equal | 0 |

- **As predicted** (`plan-time.md`): `pip-poetry-medium`'s 36 installed distributions change supplier from their `Author`/`Author-email` to `PyPI`, with that author as their author, and its own `waybill-fixture-pip-root@0.1.0` loses `PyPI` and gains its manifest's author; `npm-monorepo-medium`'s 3 own packages (`waybill-fixture-npm-root`, `-a`, `-b`) lose `npmjs.com` and gain none (their `package.json`s declare no `author`).
- **`gem-bundler-small` and `nuget-solution-medium`** are byte-identical: their manifests declare no authors. The other 8 are byte-identical.
- **Size:** +3.9% and −0.2%, inside the bench's 25% threshold; the bench is dispatched on the branch before the PR (T036).

## Close-out (T038)

**A uv workspace** (no committed fixture has one): a synthetic root `pyproject.toml` with `[tool.uv.workspace] members = ["pkg"]`, a member `pkg/pyproject.toml` declaring `authors`, and a `uv.lock`. Scanned `--offline`, empty `HOME`:

| Component | Base | Head |
|---|---|---|
| `pkg:generic/waybill-fixture-root` (`workspace-root`) | no supplier | no supplier |
| `pkg:pypi/waybill-fixture-root@1.0.0` (`main-module`) | `PyPI` | none |
| `pkg:pypi/waybill-fixture-member@1.2.0` (`main-module`) | `PyPI` | none; authors `[{"name": "Member Author", "email": "m@example.invalid"}]` |

**The corpus regeneration** (`regen_goldens`, run 51100272201): it scanned commit `d290f9db7` (the branch head; workflow definition from the same commit). Every one of the artifact's 28 targets is present with its 3 files; comparing each with the committed golden, **12 differ**, in exactly the 4 targets of the corrected prediction (`corpus-local.md`): `npm-express`, `pants-example-javascript`, `python-flask`, `rust-ripgrep`. `check.py --pair` on each: 12 of 12 equal outside the predicted kinds. `npm-express` changes in `express` only on CI (no local `node_modules/`). Taken into the tree; `check.py --survey`: `130 changed files, 0 with unpredicted differences` (the 118 baselines and the 12 goldens).

**The success criteria's evidence:**
- **SC-001** (installed packages): the probe's gem, npm and pip rows (above); `authors_and_suppliers::us1_*`.
- **SC-002** (`node_modules/` makes no difference): the probe's npm rows; `us1_an_installed_npm_packages_author_is_its_author`, whose whole-document check masks only authors and `waybill:file-inventory-skipped-build-dirs`.
- **SC-003** (own packages): the probe's `main-*` rows; `us2_*`; the 6 corpus own packages lose their registry supplier, and `express` gains its author.
- **SC-004** (creators): the probe's creator rows; `us3_*`. CycloneDX 1.6 and SPDX 2.3 are schema-validated in the suite. SPDX 3 is checked structurally, as in spec 1988: the validator is an installed tool the suites skip without.
- **SC-005** (predictions): the baselines (`baselines.md`), census, bench and probe were as predicted. The corpus and quality predictions missed the cargo own crates' authors (`rust-ripgrep`, `rust-zizmor`) and `cpp-mongo`; this was found by `corpus-diff-local.sh` before CI, and the CI prediction corrected before the regeneration ran.
