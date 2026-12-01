# In-repo test goldens moved by spec 1677

The corpus goldens are regenerated through `public-corpus.yml` (T019). The in-repo goldens below are regenerated locally, each with its own update variable, and checked here.

**Check**: for each changed file, the `HEAD` version and the regenerated one are compared after removing, on both sides:
- CycloneDX `compositions`;
- the SPDX 2.3 and SPDX 3 E1 `compositions` annotation;
- SPDX 3 relationship `completeness`, on every `*Relationship` type;
- SPDX 3 `dependsOn → NoAssertionElement` relationships (milestone 1069's "unknown leaf").

Anything left over would be a change the spec does not allow (FR-008).

Regenerated with: `WAYBILL_UPDATE_{ALSO_DETECTED,CDX,BUILD_TREE,CONDITIONAL_SCOPE,CMAKE_PROJECT,CMAKE_UNRESOLVED,DECLARED_URL,INSTALLED_RECORD_SCOPE,REQUIREMENTS_OWNER,CMAKE_TREE_FINDS,SPDX,SPDX3,VERSION_BOUNDARY}_GOLDENS=1` on the matching test binaries.

```
38 changed in-repo golden files: {('cdx', True): 15, ('spdx23', True): 9, ('spdx3', True): 14}
remainder differs: none
b1-golden/cdx.json | CDX assemblies | {'pypi': ['complete']} | {'pypi': ['incomplete']}
b1-golden/cdx.json | CDX assemblies | {} | {'generic': ['incomplete']}
b1-golden/spdx-2.3.json | E1 | ['pypi'] | []
changed-golden/cdx.json | CDX assemblies | {} | {'generic': ['unknown'], 'github': ['unknown']}
ctl-golden/cdx.json | CDX assemblies | {'generic': ['incomplete_first_party_only']} | {'generic': ['incomplete', 'incomplete_first_party_only'], 'github': ['complete']}
ctl-golden/cdx.json | CDX assemblies | {'maven': ['complete'], 'pypi': ['complete']} | {'bazel': ['complete'], 'cocoapods': ['complete'], 'composer': ['complete'], 'generic': ['incomplete'], 'hex': ['complete'], 'maven': ['complete'], 'pub': ['complete'], 'pypi': ['incomplete']}
ctl-golden/cdx.json | CDX assemblies | {} | {'generic': ['complete'], 'github': ['complete']}
ctl-golden/cdx.json | CDX assemblies | {} | {'generic': ['complete']}
ctl-golden/cdx.json | CDX assemblies | {} | {'generic': ['incomplete'], 'github': ['complete']}
ctl-golden/cdx.json | CDX assemblies | {} | {'generic': ['incomplete']}
ctl-golden/cdx.json | CDX assemblies | {} | {'generic': ['unknown'], 'github': ['complete']}
ctl-golden/cdx.json | CDX assemblies | {} | {'generic': ['unknown']}
ctl-golden/spdx-2.3.json | E1 | ['pypi', 'maven'] | ['bazel', 'cocoapods', 'composer', 'hex', 'maven', 'pub']
ctl-golden/spdx-2.3.json | E1 | [] | ['generic', 'github']
ctl-golden/spdx-2.3.json | E1 | [] | ['github']
ctl-golden/spdx23.json | E1 | [] | ['generic']
ctl-golden/spdx23.json | E1 | [] | ['github']
cyclonedx/bazel.cdx.json | CDX assemblies | {} | {'bazel': ['complete']}
cyclonedx/cmake.cdx.json | CDX assemblies | {'generic': ['incomplete_first_party_only']} | {'generic': ['incomplete', 'incomplete_first_party_only'], 'github': ['complete']}
cyclonedx/npm.cdx.json | CDX assemblies | {'npm': ['complete', 'incomplete_first_party_only']} | {'generic': ['unknown'], 'npm': ['complete', 'incomplete_first_party_only']}
pkg_alias_binding/image-baz.cdx.json | CDX assemblies | {} | {'generic': ['incomplete']}
spdx-2.3/bazel.spdx.json | E1 | [] | ['bazel']
spdx-2.3/cmake.spdx.json | E1 | [] | ['github']
```

Every change is new coverage under research R2/R3, or a `complete` withdrawn over unresolved declarations (`requirements_owner`'s and the polyglot control's pypi, spec edge case 2). The `generic: ['unknown']` groups are file-tier components, whose PURLs are `pkg:generic/file-tier?…` in process.
