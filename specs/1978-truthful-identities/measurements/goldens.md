# Committed documents (T036)

**Regenerated:** `declared_url_credentials/ctl-golden/{cdx,spdx-2.3,spdx-3}.json`, through its own switch with the branch binary:

```
WAYBILL_DECLARED_URL_BIN=target/debug/waybill WAYBILL_UPDATE_DECLARED_URL_GOLDENS=1 \
  cargo nextest run -p waybill --test declared_url_credentials -E 'test(c_ctl)'
```

No other committed document changed (`git diff --diff-filter=M b0999a0da -- waybill-cli/tests/fixtures` lists only these three).

**`check.py`** (with `--controls`): 3 changed files, 0 with unpredicted differences. Each of the 4 damage controls (another component's supplier, its purl, a removed component, a composition naming no predicted component) is reported.

**What changed, as predicted (research R9):**
- `waybill-fixture-cred @ https://dl.example/archive/waybill_fixture_cred-1.0.0.tar.gz` became `pkg:pypi/waybill-fixture-cred@1.0.0?download_url=https://dl.example/archive/waybill_fixture_cred-1.0.0.tar.gz`: version from the sdist file name, the URL its download location, no `PyPI` supplier.
- The Dart git package became `pkg:pub/waybill_fixture_lib@0.1.0?vcs_url=git+https://git.example/org/waybill-fixture-lib.git@eb39649a…#plugins/waybill_fixture_lib`. Before, it was `@eb39649a…?vcs_url=…`, the commit as the version.

**Found at regeneration, not predicted by R9:** three document rows follow from the pip component now having a version. `check.py` requires these exact values, not just "changed":
- **C209 `waybill:cpe-coverage`:** `with_candidates` 3 → 4 and `addressable_without_cpe` 1 → 0, because a versioned component gets CPE candidates.
- **C104's reason:** `transitive-edges-unresolvable: generic, pypi` → `… generic`. The only pypi component is no longer design tier.
- **Compositions:** pypi joins `complete_ecosystems`, and its CycloneDX composition goes from `incomplete` to `complete`. SPDX 3 dependency claims carry the same completeness, so they are compared without it.

The relationship order in SPDX 3 follows derived IDs. The masked packages' new IDs shift positions, so `check.py` compares relationships as a multiset, without their own IDs.
