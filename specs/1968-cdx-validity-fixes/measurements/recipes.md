# Recipes that read `license.id` alone (T021)

A three-crate Cargo workspace licensed `SMAIL-GPL`, `Artistic-dist` and
`MIT AND SMAIL-GPL` (T013's shape), scanned at the branch as CycloneDX 1.6.

`docs/reference/monorepos.md` pattern B, after the edit (`.license | (.id // .name)`):

```
artistic	Artistic-dist
mixed	MIT
mixed	SMAIL-GPL
smail	SMAIL-GPL
```

Before the edit (`.license.id?`), the same document gives only `mixed	MIT`: the three
identifiers 1.6's list lacks are in `license.name`.

`docs/reference/reading-a-mikebom-sbom.md`'s expression, now
`.license.id // .license.name // .expression`, applied to every component (the
recipe's own filter selects only operator-asserted conclusions, which this tree has
none of):

```
{"purl":"pkg:cargo/waybill-fixture-artistic@0.1.0","license":["Artistic-dist"]}
{"purl":"pkg:cargo/waybill-fixture-mixed@0.1.0","license":["MIT","SMAIL-GPL"]}
{"purl":"pkg:cargo/waybill-fixture-smail@0.1.0","license":["SMAIL-GPL"]}
```
