# Quickstart: authors and suppliers

Every tree here is the probe's (`measurements/authors-probe.sh`), synthetic `waybill-fixture-*` names, scanned `--offline` with an empty `HOME`.

```sh
S=<scratch dir>
bash specs/1989-authors-and-suppliers/measurements/authors-probe.sh target/debug/waybill "$S/head"
```

## US1: installed packages' authors

Check the `gem`, `npm`, `npm-no-node-modules` and `pip` rows:
- no `cdx.supplier` names a person: gem `RubyGems`, npm `npmjs.com` / `@waybill-fixture`, pip `PyPI`;
- `cdx.authors` lists each declared author with its email:
  - gem: `Waybill Fixture Author` and `Second Author`;
  - pip2: `First Author <first@…>` and `Second Author <second@…>`, without `The Maintainer`;
- `spdx2.originator` is `Person: <first author> (<email>)`;
- `spdx3.originatedBy` lists one `Person` per author.

The `npm` and `npm-no-node-modules` rows give the same supplier for each package. Their whole documents differ only by the authors and by `waybill:file-inventory-skipped-build-dirs`, which `node_modules/` sets to `1` (`plan-time.md`).

## US2: the project's own package

Check the `main-npm`, `main-pypi`, `main-gem`, `main-nuget` and `main-cargo` rows. No supplier appears in any format, and `cdx.authors` is `[{"name": "App Author", "email": "app@example.invalid"}]`. For `main-gem` and `main-nuget` it is `[{"name": "App Author"}]`, since a gemspec's `email` is not read and a csproj declares no author email.

## US3: creators

Check the `creator` rows:
- `cdx.metadata.authors` includes `{"name": "Waybill Fixture Creator", "email": "creator@example.invalid"}`;
- `cdx.metadata.manufacturer` is `{"name": "Waybill Fixture Org", "url": ["https://example.invalid"]}`;
- `spdx2.creators` includes `Person: Waybill Fixture Creator (creator@example.invalid)` and `Organization: Waybill Fixture Org`;
- the SPDX 3 `Person` carries an `email` identifier, and the `Organization` a `urlScheme` identifier.

## Whole documents

`check.py --pair` (copied from spec 1988, taught this spec's change kinds) compares base and head documents, masked, in all three formats. Controls:
- **unchanged rows:** a tree with no authors and no own package is identical base against head;
- **a positive control:** the `pip` row differs.
