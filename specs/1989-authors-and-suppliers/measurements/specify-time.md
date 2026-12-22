# Specify-time measurements (main `09ebaea`, 2026-12-22)

## `authors-probe.sh`

`bash authors-probe.sh <main's waybill> <out>`, run twice into different output directories; the two outputs are byte-identical (`cmp`). `--offline`, empty `HOME`. 19 rows:

```text
gem	pkg:gem/waybill-fixture-gem@1.0.0	cdx.supplier=Waybill Fixture Author, Second Author	cdx.authors="-"	spdx2.supplier=Organization: Waybill Fixture Author, Second Author	spdx2.originator=-	spdx3.suppliedBy=Organization:Waybill Fixture Author, Second Author	spdx3.originatedBy="-"
npm	pkg:npm/%40waybill-fixture/scoped@1.0.0	cdx.supplier=Scoped Author <scoped@example.invalid>	cdx.authors="-"	spdx2.supplier=Organization: Scoped Author <scoped@example.invalid>	spdx2.originator=-	spdx3.suppliedBy=Organization:Scoped Author <scoped@example.invalid>	spdx3.originatedBy="-"
npm	pkg:npm/waybill-fixture-npm@1.0.0	cdx.supplier=Waybill Fixture Author <author@example.invalid>	cdx.authors="-"	spdx2.supplier=Organization: Waybill Fixture Author <author@example.invalid>	spdx2.originator=-	spdx3.suppliedBy=Organization:Waybill Fixture Author <author@example.invalid>	spdx3.originatedBy="-"
npm	pkg:npm/waybill-fixture-app@1.0.0	cdx.supplier=npmjs.com	cdx.authors="-"	spdx2.supplier=Organization: npmjs.com	spdx2.originator=-	spdx3.suppliedBy=Organization:npmjs.com	spdx3.originatedBy="-"
npm-no-node-modules	pkg:npm/%40waybill-fixture/scoped@1.0.0	cdx.supplier=@waybill-fixture	cdx.authors="-"	spdx2.supplier=Organization: @waybill-fixture	spdx2.originator=-	spdx3.suppliedBy=Organization:@waybill-fixture	spdx3.originatedBy="-"
npm-no-node-modules	pkg:npm/waybill-fixture-npm@1.0.0	cdx.supplier=npmjs.com	cdx.authors="-"	spdx2.supplier=Organization: npmjs.com	spdx2.originator=-	spdx3.suppliedBy=Organization:npmjs.com	spdx3.originatedBy="-"
npm-no-node-modules	pkg:npm/waybill-fixture-app@1.0.0	cdx.supplier=npmjs.com	cdx.authors="-"	spdx2.supplier=Organization: npmjs.com	spdx2.originator=-	spdx3.suppliedBy=Organization:npmjs.com	spdx3.originatedBy="-"
pip	pkg:pypi/waybill-fixture-pip2@1.0.0	cdx.supplier=First Author <first@example.invalid>, Second Author <second@example.invalid>	cdx.authors="-"	spdx2.supplier=Organization: First Author <first@example.invalid>, Second Author <second@example.invalid>	spdx2.originator=-	spdx3.suppliedBy=Organization:First Author <first@example.invalid>, Second Author <second@example.invalid>	spdx3.originatedBy="-"
pip	pkg:pypi/waybill-fixture-pip@1.0.0	cdx.supplier=Waybill Fixture Author <author@example.invalid>	cdx.authors="-"	spdx2.supplier=Organization: Waybill Fixture Author <author@example.invalid>	spdx2.originator=-	spdx3.suppliedBy=Organization:Waybill Fixture Author <author@example.invalid>	spdx3.originatedBy="-"
main-npm	pkg:npm/waybill-fixture-app@1.2.0	cdx.supplier=npmjs.com	cdx.authors="-"	spdx2.supplier=Organization: npmjs.com	spdx2.originator=-	spdx3.suppliedBy=Organization:npmjs.com	spdx3.originatedBy="-"
main-pypi	pkg:pypi/waybill-fixture-app@1.2.0	cdx.supplier=PyPI	cdx.authors="-"	spdx2.supplier=Organization: PyPI	spdx2.originator=-	spdx3.suppliedBy=Organization:PyPI	spdx3.originatedBy="-"
main-gem	pkg:gem/waybill-fixture-app@1.2.0	cdx.supplier=RubyGems	cdx.authors="-"	spdx2.supplier=Organization: RubyGems	spdx2.originator=-	spdx3.suppliedBy=Organization:RubyGems	spdx3.originatedBy="-"
main-nuget	pkg:nuget/WaybillFixture.App@1.2.0	cdx.supplier=nuget.org	cdx.authors="-"	spdx2.supplier=Organization: nuget.org	spdx2.originator=-	spdx3.suppliedBy=Organization:nuget.org	spdx3.originatedBy="-"
main-cargo	pkg:cargo/waybill-fixture-app@1.2.0	cdx.supplier=-	cdx.authors="-"	spdx2.supplier=-	spdx2.originator=-	spdx3.suppliedBy=-	spdx3.originatedBy="-"
creator	cdx.metadata.authors=[{"name": "waybill"}, {"name": "Waybill Fixture Creator <creator@example.invalid>"}]
creator	cdx.metadata.manufacturer={"name": "Waybill Fixture Org (https://example.invalid)"}
creator	spdx2.creators=["Tool: waybill-0.22.1-dev", "Organization: waybill contributors", "Person: Waybill Fixture Creator <creator@example.invalid>", "Organization: Waybill Fixture Org (https://example.invalid)"]
creator	spdx3.Person={"name": "Waybill Fixture Creator <creator@example.invalid>", "type": "Person"}
creator	spdx3.Organization={"name": "Waybill Fixture Org (https://example.invalid)", "type": "Organization"}
```

## The committed public-corpus goldens

Every component of each `public_corpus/*/cdx.json`, counted recursively and deduplicated by PURL.

- **The projects' own packages** (`waybill:demoted-from-main-module`, or a `waybill:component-role` naming `main-module` or a workspace): 195 in all. Their suppliers: none for 142; a Go or Maven namespace for 47; a registry for 6:

```text
npm-express	pkg:npm/express@5.1.0	npmjs.com
pants-example-javascript	pkg:npm/demo@0.0.1	npmjs.com
python-flask	pkg:pypi/flask-example-celery@1.0.0	PyPI
python-flask	pkg:pypi/flask@3.1.2	PyPI
python-flask	pkg:pypi/flaskr@1.0.0	PyPI
python-flask	pkg:pypi/js-example@1.1.0	PyPI
```

- **Author suppliers:** of the 347 `pkg:npm` and `pkg:gem` components, none has a supplier other than `npmjs.com`, `rubygems.org` or an `@scope` (0 rows).
