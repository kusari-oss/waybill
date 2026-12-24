# Probe on the head

```
== excl (exit 0)
  waybill-fixture-kept files=["waybill-fixture-bundle.tar!/waybill-fixture-kept"]
== skip (exit 0)
  waybill-fixture-member-run
  C168 skipped-build-dirs=2
== twin-canonical (exit 0)
  pkg:cargo/waybill-fixture-twin@0.1.0 member=["waybill-fixture-member.tar!/crates/waybill-fixture-twin"]
  pkg:cargo/waybill-fixture-twin@0.2.0 member=["waybill-fixture-member.tar!/mirrors/waybill-fixture-twin"]
== twin-link (exit 0)
  pkg:cargo/waybill-fixture-twin@0.1.0 member=["waybill-fixture-member.tar!/crates/waybill-fixture-twin"]
  pkg:cargo/waybill-fixture-twin@0.2.0 member=["waybill-fixture-member.tar!/mirrors/waybill-fixture-twin"]
== yocto (exit 0)
  bbappend-applied=["meta-waybill-fixture/recipes-x/waybill-fixture-recipe/waybill-fixture-recipe_%.bbappend"]
== finds (exit 0)
  C237={"components":2,"conditional":0,"in-tree":[],"in-tree-declarations":0,"paired":{"fetch":0,"installed":0,"submodule":0},"read":2,"test":0,"tools":0,"unresolved":0}
  summaries_not_merged=0
```
