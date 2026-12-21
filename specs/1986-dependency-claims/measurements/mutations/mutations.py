# Spec 1986 (T035): plan.md's decision points.
# id | file | old | new | nextest args (after -p waybill)
P = "waybill-cli/src/scan_fs/package_db/"
G = "waybill-cli/src/generate/"
MV = P + "maven.rs"
U = "crate::scan_fs::package_db::DependenciesUnread"
# The spec's suites, the assertion suites it changed, and the baseline suites
# whose files it regenerated (measurements/baselines.md).
SUITES = ["dependency_claims", "maven_resolution_rules", "declared_requirements", "truthful_identities_2",
          "cataloger_selection", "cataloger_errors", "cataloger_documents", "cdx_regression", "spdx3_regression",
          "catalog_facts_byte_identity", "document_facts", "pre_join_passes", "file_tier_archive_catalogers"]
UNIT = "spec1986|compositions|deduplicator|graph_completeness|reason_codes|deps_dev_graph|identity_records|requirements_txt|maven|swift|gem|cargo|s1955"
T = ["--bins", *[a for s in SUITES for a in ("--test", s)],
     "-E", f"test(/{UNIT}/) | " + " | ".join(f"binary_id(waybill::{s})" for s in SUITES)]
M = [
 # The mark, per reader (research R2)
 ("R01 a declared Maven dependency takes no verdict from the walk", MV,
  "                && !matches!(walked, Some((_, false)))\n", "                && false\n", T),
 ("R02 a coordinate the walk did not emit counts as read", MV,
  "                && !matches!(walked, Some((_, false)))\n", "                && matches!(walked, Some((_, true)))\n", T),
 ("R03 a walk leaf with no POM is not marked", MV,
  f"                    // Spec 1986 (research R2): no POM, so no dependency list.\n                    {U}::List.mark(&mut entry.extra_annotations);\n",
  "", T),
 ("R04 a JAR with a dropped child counts as read", MV,
  "let list_read = meta.pom_xml_bytes.is_some() && depends.len() == followed;",
  "let list_read = meta.pom_xml_bytes.is_some();", T),
 ("R05 a hand-written requirements file is read", P + "pip/requirements_txt.rs",
  "        if !is_compiled(&text) {", "        if false {", T),
 ("R06 every requirements file is compiled", P + "pip/requirements_txt.rs",
  '            comment == "via" || comment.starts_with("via ")', "            true", T),
 ("R07 a pyproject.toml pin is read", P + "pip/mod.rs",
  f"            if pinned.is_some() {{\n                {U}::List.mark(&mut extra_annotations);", f"            if false {{\n                {U}::List.mark(&mut extra_annotations);", T),
 ("R08 Pipfile.lock records dependencies", P + "pip/pipfile.rs",
  f"                    {U}::List.mark(&mut a);\n", "", T),
 ("R09 an unlisted PackageReference is read", P + "nuget/mod.rs",
  "            if !acc_entry.sources.contains(&lockfile_path) {", "            if false {", T),
 ("R10 a bazel_dep is read", P + "bazel.rs",
  f"    {U}::List.mark(&mut extra_annotations);\n\n    let hashes = sha256_hex", "\n    let hashes = sha256_hex", T),
 ("R11 gradle.lockfile records dependencies", P + "gradle/lockfile.rs",
  f"        {U}::List.mark(&mut extra_annotations);\n", "", T),
 ("R12 pubspec.lock records dependencies", P + "dart.rs",
  f"        {U}::List.mark(&mut extra_annotations);\n", "", T),
 ("R13 conan.lock records dependencies", P + "conan.rs",
  f"            {U}::List.mark(&mut e.extra_annotations);\n", "", T),
 ("R14 cabal.project.freeze records dependencies", P + "haskell.rs",
  f"            // not what each package depends on.\n            {U}::List.mark(&mut extra_annotations);\n",
  "            // not what each package depends on.\n", T),
 ("R15 Package.resolved records dependencies", P + "swift/lockfile.rs",
  f"    {U}::List.mark(&mut extra_annotations);\n    let source_type", "    let source_type", T),
 # Merging and deps.dev (research R1)
 ("U01 one unread source makes a merged component unread", P + "mod.rs",
  "        match (a?, b?) {", "        match (a.or(b)?, b.or(a)?) {", T),
 ("U02 a design-tier source votes read", P + "mod.rs",
  "        (tier != Some(waybill_common::types::vocab::SbomTier::Design)).then(|| Self::of(annotations))",
  "        { let _ = tier; Some(Self::of(annotations)) }", T),
 ("U03 deps.dev's graph does not clear the mark", "waybill-cli/src/enrich/deps_dev_graph.rs",
  "            c.extra_annotations.remove(crate::scan_fs::package_db::DEPENDENCIES_UNREAD_KEY);", "            let _ = &c;", T),
 # The claim and the reason (research R3, R4)
 ("C01 unread refs stay in the complete record", G + "cyclonedx/compositions.rs",
  "        self.refs.iter().filter(|r| !self.unread.contains(r)).cloned().collect()", "        self.refs.clone()", T),
 ("C02 a declarations mark keeps the root's claim", G + "cyclonedx/compositions.rs",
  "                    == Some(crate::scan_fs::package_db::DependenciesUnread::Declarations)\n            }),",
  "                    == Some(crate::scan_fs::package_db::DependenciesUnread::Declarations)\n                    && false\n            }),", T),
 ("C03 unread_only is empty", G + "graph_completeness/mod.rs",
  "    let unread_only = sorted.iter().filter(|e| !tier_named.contains(*e)).cloned().collect();",
  "    let unread_only = Vec::new();", T),
 ("C04 an unread list names no ecosystem", G + "graph_completeness/mod.rs",
  "            == Some(crate::scan_fs::package_db::DependenciesUnread::List)\n        {\n            affected_ecosystems.insert(c.purl.ecosystem().to_string());\n        }",
  "            == Some(crate::scan_fs::package_db::DependenciesUnread::List)\n        {\n        }", T),
 # Lockless manifests (research R5)
 ("D01 a lockless Cargo.toml records nothing", P + "cargo.rs",
  "            if !governed.contains(&canon(manifest_path)) {", "            if false {", T),
 ("D02 a governed Cargo.toml is lockless", P + "cargo.rs",
  "            if !governed.contains(&canon(manifest_path)) {", "            if true {", T),
 ("D03 a lockless Gemfile records nothing", P + "gem.rs",
  "        if gemfile_path.parent().is_some_and(|d| !d.join(\"Gemfile.lock\").is_file()) {", "        if false {", T),
 ("D04 a gem a lock lists by name is lockless (the ruby-rails defect)", P + "gem.rs",
  "        let locked = out.iter().any(|e| e.purl.ecosystem() == \"gem\" && e.name == synthesized.name)",
  "        let locked = out.iter().any(|e| e.purl.as_str() == purl_key)", T),
 ("D05 a lockless Package.swift records nothing", P + "swift/mod.rs",
  "        unnamed.extend(manifest::package_declarations(&text).into_iter()", "        unnamed.extend(Vec::<String>::new().into_iter()", T),
 # #2116 (research R6)
 ("B01 an absent imported BOM is not recorded", MV,
  "                missing_boms.push(((bom_g.clone(), entry.artifact_id.clone(), bom_v.clone()), outcome));", "                let _ = outcome;", T),
 ("B02 C151 does not name the BOM", MV,
  "            (None, Some(boms)) => missing_bom_reason(boms, cache.is_some_and(|c| c.host_requested)),",
  "            (None, Some(_)) => \"no <version> in pom.xml; no dependency-reduced-pom.xml or effective-pom fallback\".to_string(),", T),
 # #2117 (research R7)
 ("H01 host hashes carry no record", MV,
  "        (self.root == Some(RootKind::Host) && !self.hashes.is_empty())", "        (false && !self.hashes.is_empty())", T),
 ("H02 a sidecar is paired with another root's JAR", MV,
  "                out.hashes.extend(read_sidecar(&jar_path));",
  "                out.hashes.extend(roots().find_map(|(r, _)| read_sidecar(&r.join(&base))));", T),
 ("H03 C345's elements are not sorted", MV,
  "    let elements: Vec<serde_json::Value> = by\n        .into_iter()\n",
  "    let elements: Vec<serde_json::Value> = by\n        .into_iter()\n        .rev()\n", T),
]
