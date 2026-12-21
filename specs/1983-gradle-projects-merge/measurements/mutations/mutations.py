# Spec 1983 (T027): the plan's decision points.
# id | file | old | new | nextest args (after -p waybill)
SP = "waybill-cli/src/scan_fs/package_db/gradle/static_parser.rs"
GM = "waybill-cli/src/scan_fs/package_db/gradle/mod.rs"
SUB = "waybill-cli/src/scan_fs/package_db/gradle/subprocess.rs"
BS = "waybill-cli/src/scan_fs/package_db/kotlin_dsl/build_script.rs"
KM = "waybill-cli/src/scan_fs/package_db/kotlin_dsl/mod.rs"
DD = "waybill-cli/src/resolve/deduplicator.rs"
MV = "waybill-cli/src/scan_fs/package_db/maven.rs"
# The spec's unit tests, its suite, and the suites its baselines and rules
# reach. An `-E` filterset, never a positional filter, which also drops every
# integration test whose name lacks the string.
T = ["--bins", "--test", "gradle_projects_merge", "--test", "gradle_options_context", "--test", "truthful_identities",
     "--test", "maven_effective_pom", "--test", "catalog_facts_byte_identity", "--test", "document_facts",
     "-E", "test(/spec1983/) | test(/spec1982/) | test(/config_to_scope/) | test(/config_to_lifecycle_scope/)"
           " | binary_id(waybill::gradle_projects_merge) | binary_id(waybill::gradle_options_context)"
           " | binary_id(waybill::maven_effective_pom) | binary_id(waybill::catalog_facts_byte_identity)"
           " | binary_id(waybill::document_facts) | (binary_id(waybill::truthful_identities) & test(/vcs/))"]
M = [
 # A1: a project's identity
 ("P01 a project with a group and version is pkg:generic", SP,
  "        (Some(g), Some(v)) => (", "        (Some(g), Some(v)) if false => (", T),
 ("P02 gradle.properties' `unspecified` is a version", SP,
  "            .or_else(|| properties.iter().find_map(|p| p.get(key).cloned()))\n            .filter(|v| !v.is_empty() && v != \"unspecified\")",
  "            .or_else(|| properties.iter().find_map(|p| p.get(key).cloned()))\n            .filter(|v| !v.is_empty())", T),
 ("P03 the root takes the subprojects block", SP,
  "    if !is_root {\n        blocks.extend(block_bodies(&root_build, \"subprojects\"));",
  "    if true {\n        blocks.extend(block_bodies(&root_build, \"subprojects\"));", T),
 ("P04 the root's blocks beat the project's own assignment", SP,
  "        assigned(&own, key, &scope)\n            .or_else(|| blocks.iter().rev().find_map(|b| assigned(b, key, &scope)))",
  "        blocks.iter().rev().find_map(|b| assigned(b, key, &scope))\n            .or_else(|| assigned(&own, key, &scope))", T),
 ("P05 the project component is a main-module", SP,
  "        extra_annotations: Default::default(),",
  "        extra_annotations: [(\"waybill:component-role\".to_string(), serde_json::Value::String(\"main-module\".to_string()))].into_iter().collect(),", T),
 # R2 / FR-002 / FR-003: edges
 ("P06 an include path hangs off the root, not its parent", GM,
  "                    owner = key(&at);", "                    let _ = key(&at);", T),
 ("P07 project(':x') is no edge", GM,
  "        for path in static_parser::project_references(dir) {",
  "        for path in static_parser::project_references(dir).into_iter().filter(|_| false) {", T),
 ("P08 declarations named by group:artifact", GM,
  "                let depends: Vec<String> = graph.components.iter().map(|e| e.purl.as_str().to_string()).collect();",
  "                let depends: Vec<String> = graph.components.iter().map(|e| format!(\"{}:{}\", e.purl.namespace().unwrap_or_default(), e.name)).collect();", T),
 ("P09 project components for every tier", GM,
  "            if graph.tier == tier::GradleResolutionTier::Static && project_dir.join(\"build.gradle\").is_file() {",
  "            if project_dir.join(\"build.gradle\").is_file() {", T),
 # R5 / #1843: paths
 ("P10 a declaration cites its directory", GM,
  "        .find(|p| p.is_file())", "        .find(|_| false)", T),
 ("P11 the subprocess tier cites the subproject directory", SUB,
  "            let source_path = super::declaring_build_file(&sub_dir).to_string_lossy().to_string();",
  "            let source_path = sub_dir.to_string_lossy().to_string();", T),
 # R4 / FR-005: compileOnly
 ("P12 Groovy compileOnly is runtime", SP,
  "        \"compileOnly\" => EdgeScope::Optional,", "        \"compileOnly\" => EdgeScope::Runtime,", T),
 ("P13 Groovy compileOnly has no C122", SP,
  "            if scope == EdgeScope::Optional {", "            if scope == EdgeScope::Optional && false {", T),
 ("P14 Kotlin compileOnly is runtime", BS,
  "        \"compileOnly\" => Some(LifecycleScope::Optional),", "        \"compileOnly\" => None,", T),
 ("P15 Kotlin compileOnly has no C122", BS,
  "        if config_to_lifecycle_scope(&entry.config) == Some(LifecycleScope::Optional) {", "        if false {", T),
 # R6 / FR-008: Kotlin DSL unread
 ("P16 a project or platform call is recorded", BS,
  "        if arg.is_empty() || crate::scan_fs::package_db::gradle::static_parser::names_no_external(&arg) {",
  "        if arg.is_empty() {", T),
 ("P17 testFixtures(project(…)) is recorded", SP,
  "    while let Some(inner) = a.strip_prefix(\"testFixtures(\")", "    while let Some(inner) = a.strip_prefix(\"testFixtures((\")", T),
 ("P18 a string that is no coordinate is not recorded", BS,
  ".filter(|g| parse_gav_string(g.as_str()).is_none())", ".filter(|_| false)", T),
 ("P19 a call over several lines is not joined", BS,
  "                Some(l) if next < i + 50 => {", "                Some(l) if false => {", T),
 ("P20 the records are not threaded to C341", KM,
  "        for declaration in build_script::unread_declarations(&content) {",
  "        for declaration in build_script::unread_declarations(&content).into_iter().filter(|_| false) {", T),
 ("P21 the log does not name --gradle-resolve", KM,
  "        if unread > 0 {", "        if unread > 0 && false {", T),
 # R7 / A8: merges
 ("P22 C151 survives any merge", DD,
  "        if !self.c151_tiers.contains(&c.sbom_tier) {", "        if false {", T),
 ("P23 C151 goes unless design (the plain rule)", DD,
  "        if !self.c151_tiers.contains(&c.sbom_tier) {",
  "        if c.sbom_tier != Some(waybill_common::types::vocab::SbomTier::Design) {", T),
 ("P24 C122 survives any merge", DD,
  "        if !self.c122_scopes.contains(&c.lifecycle_scope) {", "        if false {", T),
 ("P25 optional outranks test in every ecosystem", DD,
  "            if ecosystem == \"maven\" =>", "            if !ecosystem.is_empty() =>", T),
 ("P26 no Maven optional rank in the deduplicator", DD,
  "            if ecosystem == \"maven\" =>", "            if ecosystem == \"none\" =>", T),
 ("P27 the Maven reader keeps its own merge", MV,
  "    let merged = crate::resolve::deduplicator::merge_scope_for(\"maven\", into.lifecycle_scope, from.lifecycle_scope);",
  "    let merged = crate::resolve::deduplicator::merge_lifecycle_scope(into.lifecycle_scope, from.lifecycle_scope);", T),
]
