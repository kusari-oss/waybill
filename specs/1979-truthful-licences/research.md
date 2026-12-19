# Research: truthful licences (spec 1979)

Measurements are in `measurements/before.md`, from `fetch_trees.sh`, `real_trees.sh`, `licence_classes.py` and `own_data.py`. Every number below was measured unless marked otherwise.

## R0. The starting point, re-derived

- **Fixtures:** all four issue fixtures reproduce on main's code (spec, "Measured starting point").
- **Real trees** (`before.md`):
  - BookStack: 149 of 149 locked packages state a licence; 0 components carry one.
  - go-agent: 63 own modules, 60 with exactly one plain-named licence file; 0 licensed.
  - Kubernetes v1.37.0: 39 own modules, 34 with one plain-named file; 0 licensed.
  - rustdesk: 15 vcpkg components, 0 versioned or licensed, five of them overlay ports' host dependencies.
  - Online lookups: express has 3 doubled licences; Guice has 3 where its own licence is not SPDX and the lookup's is. vue-core, guac, ripgrep and flask only gain licences their own data lacks.

## R1. When two expressions mean the same thing (FR-001)

**Decision:** a structural key, built from the `spdx` crate's parse: postfix nodes (`expr.iter()`) folded into a tree, operands of one operator flattened and held as a set, each requirement keyed by its `Display` (identifier, `+`, and `WITH` exception together). Two expressions are equal when both parse and their keys are equal. It lives beside `SpdxExpression` in `waybill-common` (`same_meaning`), reusing the walk `dedupe_top_level_operands` already does.

**Rationale:**
- Canonical text cannot be the key: `try_canonical` keeps each spelling's brackets and order, which is why `(MPL-2.0 OR Apache-2.0)` and `Apache-2.0 OR MPL-2.0` both survive today.
- The key equates only reorderings and regroupings of one operator, which SPDX defines as equivalent. `MIT OR MIT` and `MIT` stay different, though spec 146 already folds such duplicates at parse time. So the key can never merge two different obligations.
- Parsing is the default (strict) mode `try_canonical` uses, so "parses as an SPDX expression" (FR-003) means the same thing everywhere.

**Alternatives:**
- **Lax parse with imprecise names:** would equate `Apache 2.0` and `Apache-2.0`, an identification rather than an equality. The disagreement record keeps both instead (R2).
- **Normalise to a canonical string and compare:** the same result as the key, with more code.

**Verification:** `licence_classes.py` uses the same rule. Its controls hold, and SC-003 runs the Rust comparison over the committed goldens.

## R2. The lookup's licence against the package's own (FR-003, FR-003a)

**Decision:** the rule lives in `DepsDevSource::apply_version_info`, the one place a lookup's licences reach the declared licence (its single production caller is the enrichment pass). Per lookup expression `L`:
- **The package states no licence:** push `L`, as today ("fill"). Lookup values that are equal in meaning to one another are added once.
- **`L` means the same as one of the package's licences:** drop it, keeping the package's spelling ("doubled").
- **Some licence of the package's parses, but none means the same as `L`:** keep the package's licences, and record `{source: "deps-dev", value: L}` ("differs").
- **None of the package's licences parses, and `L` does:** declare `L`, and record each of the package's own texts as `{source: "package", value: <text>}` (clarify Q2).
- **Twice over:** the pass runs at most twice (`pass:deps-dev-licences` and its post-graph rerun). A second application finds `L` already declared (equal meaning) and records nothing new; the record is a set.

**Provenance (FR-003b, analyze D2):** C3 `waybill:deps-dev-match` says the component was matched, not where its licence came from. So whenever the declared licence is the lookup's (a fill or a replacement), `apply_version_info` sets C294 `waybill:license-source` = `deps-dev`; on a replacement this overwrites a reader's value, such as Maven's `pom-xml`, which described the text now in C343. C294 is a plain string row, written today by the Maven, cargo-auditable and .NET readers, so the value needs only its catalog row updated. The value is set only online, or offline from a cached answer, so committed documents scanned offline with no cache don't change.

**Other places licences meet (FR-001, analyze C1):** the enrichment merges are the ones measured to double. Implementation lists every other push onto `licenses` or `concluded_licenses` (the deduplicator, the supplement merge, the Nix closure join, `pass:conclude-licenses`), and applies `same_meaning` wherever two sources meet on one component (T010).

**ClearlyDefined:** it writes only `concluded_licenses` (A8, a native field), never the declared licence, so FR-003 already holds for it. The one change is its de-duplication: against existing concluded licences by meaning (R1), not by string.

**Rationale:**
- **The package's own data is what it declares,** and the lookup is enrichment (Principle XII).
- **A free-text own licence names nothing a consumer can match.** Guice's `The Apache Software License, Version 2.0` is the measured case: 3 components.
- **Recording the other value** keeps both claims visible without stating an obligation no source made (Principle X).

**Alternatives:**
- **Keep both joined with `AND`:** today's false statement.
- **Drop the other value:** hides that the sources disagree.

## R3. The disagreement record (C343)

**Decision:** a component row, C343 `waybill:licence-disagreement`: a JSON array of `{"source": "deps-dev" | "package", "value": "<expression or text>"}`, sorted, absent when empty. It's written in all three formats, with extractors.

**Principle V audit (no native field):**
- **CycloneDX:** `licenses[].acknowledgement` has only `declared` and `concluded`. `evidence.licenses` means licences found in the component itself, not a third party's claim.
- **SPDX 2.3:** `licenseDeclared`, `licenseConcluded` and `licenseInfoFromFiles` each mean something else.
- **SPDX 3:** `hasDeclaredLicense` and `hasConcludedLicense`, likewise.
- **Precedent:** C306 `waybill:scanner-discovered-licenses` and C317 `waybill:supplement-licenses` record another source's licences the same way.

**Spelling:** `licence`, as the most recent licence rows (C263, C264) spell it.

## R4. One expression, one CycloneDX `expression` (FR-004, FR-005)

**Decision:** no emitter change. The CycloneDX builder already writes one compound expression as `{"expression": …}` (the offline #2044 output shows it). Two entries became two `license.name` entries only because there were two. With R2 there is one, and SPDX gets the one expression with no `AND`.

**Verification:** the #2044 fixture online and offline, compared field by field in all three formats.

## R5. Composer lock licences (FR-006, FR-007)

**Decision:** `build_entry_from_lockfile_package` resolves `LockfilePackage.license` the way the `composer.json` path does:
- a string goes through `declared_license::resolve`;
- an array goes through `declared_license::resolve_many(…, LicenseJoin::Disjunction, …)`, so a one-element array is that element;
- absent or empty gives none.

`composer.lock` `packages` and `packages-dev`, and `vendor/composer/installed.json`, share this builder, so all three are covered.

**Measured:** BookStack, 149 of 149 locked packages state a licence; 0 components carry one today.

## R6. Go module licence files (FR-008 to FR-010)

**Decision:** replace `detect_main_module_license`'s fixed candidate list and header-only read with the following:
- **Find:** list the module directory, and keep plain-named files: the name without one extension, ignoring case, is `LICENSE`, `LICENCE` or `COPYING`.
- **Classify:** exactly one such file is read, under the licence-file reader's size limit, and passed to `licence_files::text::classify` (header, Debian copyright, exact known text, then `LicenseRef`).
- **Attach:** as spec 1713 attaches to installed packages: declared licences; C263 `waybill:licence-files` with the root-relative path; and the internal `waybill:licence-sources` annotation (`{expr: {path, text?}}`). `licence_files::texts` already reads that annotation from any component, so CycloneDX gets `license.url` or `text`, and SPDX the extracted text for a `LicenseRef`.
- **None:** zero or several plain-named files, or an unreadable file, give no licence.

**Rationale:**
- Reuses spec 1713's and 1977's classifier and plumbing, with no new format code.
- Spec 1977 measured exact-text identification on 20 root licence files: 15 identified, none wrongly. Its result on the issue's Apache-2.0 text is `Apache-2.0` (verified at specify).

**To measure after:** how many of go-agent's 60 and Kubernetes' 34 single licence files are identified by exact text, and how many become a `LicenseRef`.

**Changes by design:** `golang/legacy.rs` unit tests that assert a plain-text `LICENSE` gives no licence.

## R7. vcpkg overlay ports (FR-011 to FR-014, FR-012a)

**Decisions:**
- **Configuration:** `VcpkgManifest` gains `name`, `version`, `version-semver`, `version-date`, `version-string`, `port-version`, `license`, and the inline `vcpkg-configuration` (`overlay-ports`, a list of strings). A `vcpkg-configuration.json` beside a manifest is read for `overlay-ports` too.
- **Resolution:** each overlay entry resolves from the manifest's directory, canonically, within the scan root. If the path holds a `vcpkg.json`, it is one port; otherwise each immediate subdirectory holding a `vcpkg.json` is a port. A port is keyed by its manifest's `name`.
- **Ports are not projects:** port manifests are removed from the set read as project manifests before `read_manifest` runs. The `ports` grandparent heuristic (vendored registries) stays, but never hides a port the configuration names.
- **The provided dependency:** a root dependency whose name a port provides takes the port's version (first present of `version`, `version-semver`, `version-date`, `version-string`) and its `license` through `declared_license::resolve`, declared.
- **`port-version`:** a non-zero one goes to C344 `waybill:vcpkg-port-version` (a string of the integer), never into the version, purl or CPE (clarify Q3).
- **The port's dependencies:** each of the port's `dependencies` becomes an entry sourced from the port's manifest, and the provided entry `depends` on it. `host: true` ones are build scope (`LifecycleScope::Build`). None is a direct dependency of the project.

**Principle V audit for C344 (no native field):** CycloneDX and SPDX carry one version string and no packaging revision. The purl's version is upstream by decision Q3.

**Found, not changed:** a dependency's `"version>="` floor is emitted as its version today (`read_manifest`). That is the defect class spec 1978 fixed elsewhere, but no issue in this batch names it; follow-up.

**Measured:** rustdesk, 15 vcpkg components, 0 versioned. The issue names six overlay-provided dependencies, four of them licensed.

## R8. Tests and the deps.dev cache (#2019, FR-018)

**Decisions:**
- **`conclude_licenses.rs`'s `run_scan`** sets `WAYBILL_DEPS_DEV_NO_CACHE=1`. The variable exists (`deps_dev_disk_cache.rs`), and an `--offline` scan then sees no cached answer.
- **This spec's new deps.dev tests** run in process against `wiremock` (as `depsdev_source.rs`'s tests already do), each with its own cache directory or none.
- **`.cargo/config.toml` `[env]`** gains `WAYBILL_DEPS_DEV_NO_CACHE=1`: nothing cargo runs reads or writes any deps.dev cache. A test that needs a known answer seeds its own directory and turns the cache back on for its scans.
  - *Amended at implement time.* The plan said `WAYBILL_DEPS_DEV_CACHE_DIR=target/deps-dev-cache`, as spec 1962 did for `WAYBILL_IDENTITY_CACHE_DIR`. That shared one directory across the suite, and 9 Go document tests then read the licences an online test had cached (`measurements/deps_dev_writers.md`). Before, each had a private, empty cache through its temporary `HOME`.
- **The suite writing 43 live entries** (#2019): which test does it is found during implementation, by running the suite with an empty cache directory and attributing entries by binary. A test that reaches deps.dev over the network is a separate defect: fixed here if trivial, filed otherwise.
  - *Found:* six binaries, all scanning online for `cargo metadata` or Go module steps, none testing deps.dev; each now passes `--no-deps-dev` (`measurements/deps_dev_writers.md`).

## R9. Predictions (FR-016)

- **Both corpora scan offline;** closure targets pass `--no-deps-dev`. So R2 changes no golden or band.
- **No corpus or fixture input** has a licensed `composer.lock` or vcpkg `overlay-ports`, and no test writes one in code.
- **Goldens predicted to change:** go-cobra, go-opentelemetry and pants-example-golang. Each has a root module with one plain-named licence file and no licence in its golden. That module gains a declared licence in all three formats; nothing else changes.
- **Checked before the PR** with `scripts/corpus-diff-local.sh`, then regenerated through `regen_goldens` and verified with a masked diff and controls (spec 1978's `check.py`, adapted).
- **Quality corpus:** go-cobra (band 7.09–8.09, 7.27 on 2026-12-18) and go-kubernetes (6.54–7.54, 6.73) gain module licences; sbomqs scores licence coverage. Predicted by scoring the before and after documents with the local `sbomqs` (Kubernetes at the corpus pin, cobra from the corpus), then confirmed by a `quality-corpus.yml` run on the branch.
