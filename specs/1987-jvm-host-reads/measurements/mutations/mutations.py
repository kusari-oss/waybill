# Spec 1987 (T029): plan.md's decision points.
# id | file | old | new | nextest args (after -p waybill)
P = "waybill-cli/src/scan_fs/package_db/"
CR = P + "gradle/cache_reader.rs"
LD = P + "gradle/ladder.rs"
GM = P + "gradle/mod.rs"
MV = P + "maven.rs"
SUITES = ["jvm_host_reads", "gradle_ladder", "gradle_projects_merge", "cdx_validity", "cataloger_reachability",
          "catalog_facts_byte_identity", "document_facts", "gradle_options_context", "maven_resolution_rules",
          "dependency_claims"]
UNIT = "s1987|maven|cache_reader|ladder|gradle|management"
T = ["--bins", *[a for s in SUITES for a in ("--test", s)],
     "-E", f"test(/{UNIT}/) | " + " | ".join(f"binary_id(waybill::{s})" for s in SUITES)]
M = [
 # The gate (R1)
 ("G01 the cache is read without the flag", CR,
  "    if !requested {\n        return Err(GradleCacheError::NotRequested);\n    }",
  "    if false {\n        return Err(GradleCacheError::NotRequested);\n    }", T),
 ("G02 the test override opens the gate", CR,
  "    if !requested {\n        return Err(GradleCacheError::NotRequested);\n    }",
  "    if !requested && std::env::var(\"WAYBILL_TEST_GRADLE_CACHE\").is_err() {\n        return Err(GradleCacheError::NotRequested);\n    }", T),
 # The augmentation (R2)
 ("A01 a cached declaration gains no edges", CR,
  "            if resolve_pom_path(cache_root, coord).is_none() {\n                continue;\n            }",
  "            if true {\n                continue;\n            }", T),
 ("A02 the project component is dropped under the cache tier", GM,
  "let static_ran = matches!(graph.tier, tier::GradleResolutionTier::Static | tier::GradleResolutionTier::Cache);",
  "let static_ran = matches!(graph.tier, tier::GradleResolutionTier::Static);", T),
 ("A03 a cached declaration is promoted to source tier", CR,
  "            annotate(entry, coord);\n            continue;",
  "            entry.sbom_tier = Some(waybill_common::types::vocab::SbomTier::Source);\n            annotate(entry, coord);\n            continue;", T),
 ("A04 the project depends on what the cache added", GM,
  ".filter(|e| declared(e)).map(|e| e.purl.as_str().to_string())",
  ".map(|e| e.purl.as_str().to_string())", T),
 # The record (R3)
 ("R01 the record's from is absolute", CR,
  "    let rel = pom.strip_prefix(cache_root).ok()?;", "    let rel = pom;", T),
 ("R02 a cache-added coordinate carries no record", CR,
  "            annotate(&mut entry, coord);\n            graph.components.push(entry);",
  "            graph.components.push(entry);", T),
 ("R03 a cache-added coordinate is not transitive", CR,
  "            entry.source_type = Some(\"transitive\".to_string());\n", "", T),
 ("R04 the C345 rank puts dependencies first", P + "mod.rs",
  '["version", "scope", "hashes", "dependencies"]', '["dependencies", "version", "scope", "hashes"]', T),
 # Maven (R4, R5)
 ("M01 a declared dependency takes edges only from an emitted coordinate", MV,
  "            if let Some(walk) = walked.get(&key) {",
  "            if let Some(walk) = walked.get(&key).filter(|_| bfs_entries.iter().any(|e| e.purl.as_str() == key)) {", T),
 ("M02 a host coordinate is emitted in artifact scope", MV,
  "let host_emit = matches!(source, PomSource::Host) && include_declared_deps;",
  "let host_emit = matches!(source, PomSource::Host);", T),
 ("M03 a host coordinate is not emitted in manifest scope", MV,
  "let host_emit = matches!(source, PomSource::Host) && include_declared_deps;",
  "let host_emit = false && include_declared_deps;", T),
 ("M04 an emitted host coordinate carries no record", MV,
  "                add_management_records(&mut entry.extra_annotations, walk.host_record());\n                out.push(entry);",
  "                out.push(entry);", T),
 ("M05 a declarer's host list carries no record", MV,
  "                entry.depends = walk.edges.clone();\n                add_management_records(&mut entry.extra_annotations, walk.host_record());",
  "                entry.depends = walk.edges.clone();", T),
 ("M06 a host POM is indexed as the tree's", MV,
  "                PomSource::Host => PomFrom::Host { pom: repository_pom_path(&group, &artifact, &version) },",
  "                PomSource::Host => PomFrom::Tree,", T),
 # The read rule (R6)
 ("L01 a list with a dropped target counts as read", MV,
  "        if entry.depends.iter().any(|d| !emitted.contains(d.as_str())) {", "        if false {", T),
 ("L02 a declared dependency with no POM read counts as read", MV,
  "            } else if entry.sbom_tier == Some(waybill_common::types::vocab::SbomTier::Source) {",
  "            } else if false {", T),
 # C146 / C147 (R1, T020)
 ("C01 no flag records the cache as a missing tool", LD,
  "cache_reader::GradleCacheError::NotRequested => GradleFallbackReason::OperatorOptOut,",
  "cache_reader::GradleCacheError::NotRequested => GradleFallbackReason::MissingTool,", T),
 ("C02 C146 needs a tier or a fallback", GM,
  "|| !all_fallbacks.is_empty() || saw_gradle_project {", "|| !all_fallbacks.is_empty() {", T),
]
