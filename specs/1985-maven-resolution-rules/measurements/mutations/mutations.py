# Spec 1985 (T030): the plan's decision points.
# id | file | old | new | nextest args (after -p waybill)
P = "waybill-cli/src/scan_fs/package_db/"
MV = P + "maven.rs"
MR = P + "maven_requirements.rs"
SC = "waybill-cli/src/cli/scan_cmd.rs"
PJ = "waybill-cli/src/cli/pre_join_passes.rs"
# tasks.md T030: the spec's unit tests, its suite, and each baseline suite T025 touched.
SUITES = ["maven_resolution_rules", "maven_effective_pom", "os_readers_on_trait", "cataloger_selection",
          "subject_and_reach", "binary_tier_cataloger", "cataloger_pass_hooks", "cdx_regression"]
T = ["--bins", *[a for s in SUITES for a in ("--test", s)],
     "-E", "test(/spec1985|catalog_tests|maven/) | " + " | ".join(f"binary_id(waybill::{s})" for s in SUITES)]
NA = "crate::scan_fs::package_db::maven_requirements::Lookup::NotAsked"
M = [
 # The walk's scope and optional filters (FR-001)
 ("W01 the walk follows a test dependency", MV,
  'matches!(effective_scope(dep, eff), None | Some("" | "compile" | "runtime"))',
  'matches!(effective_scope(dep, eff), None | Some("" | "compile" | "runtime" | "test"))', T),
 ("W02 the walk follows a provided dependency", MV,
  'matches!(effective_scope(dep, eff), None | Some("" | "compile" | "runtime"))',
  'matches!(effective_scope(dep, eff), None | Some("" | "compile" | "runtime" | "provided"))', T),
 ("W03 the walk follows an optional dependency", MV,
  "    !dep.optional && matches!(effective_scope(dep, eff),", "    matches!(effective_scope(dep, eff),", T),
 # The project's management on a transitive dependency (FR-003, #2099)
 ("W04 the managed scope does not reach a transitive", MV,
  "        lifecycle_scope_from_maven(Some(scope.as_str()))\n    };\n    // Spec 1985 (R6, C345)",
  "        { let _ = scope; None }\n    };\n    // Spec 1985 (R6, C345)", T),
 ("W05 the managed version does not reach a transitive", MV,
  "        project_management?.dependency_management.get(&(g.to_string(), a.to_string())).cloned()",
  "        { let _ = (g, a, project_management); None }", T),
 # Edges by package URL (FR-004, FR-005; #1235, #2028)
 ("E01 a module's edges are names, not package URLs", MV,
  "            synthesized.depends = purls.clone();", "            let _ = purls;", T),
 ("E02 a merged project keeps only the first declaration's edges", MV,
  "                if !existing_deps.contains(d) {\n                    existing.depends.push(d.clone());",
  "                if false && !existing_deps.contains(d) {\n                    existing.depends.push(d.clone());", T),
 ("E03 an unemitted package URL is not turned back into a name", MV,
  'if !dep.starts_with("pkg:maven/") || emitted.contains(dep.as_str()) {', "if true {", T),
 ("E04 every package URL is turned back into a name", MV,
  'if !dep.starts_with("pkg:maven/") || emitted.contains(dep.as_str()) {', 'if !dep.starts_with("pkg:maven/") {', T),
 # The host's repository (FR-006, FR-007, #2100)
 ("H01 the host's repository is read without the flag", MV,
  "let host_requested = std::env::var(HOST_REPOSITORY_ENV).is_ok_and(|v| !v.is_empty());",
  "let host_requested = true;", T),
 ("H02 a host POM's decision is labelled the tree's", MV,
  "        (Some(s), _) if *s != ManagementSource::Tree => s.clone(),\n        (_, Some(v)) => v.clone(),",
  "        (Some(s), _) if *s != ManagementSource::Tree => s.clone(),\n        (_, Some(_)) => ManagementSource::Tree,", T),
 ("H03 C345 omits the values it decided", MV,
  '    if v == Some(source) {\n        decided.push("version");', '    if false {\n        decided.push("version");', T),
 ("H04 C151 never mentions the host's repository", MV,
  """let host = if host_read { ", nor in the host's local repository" } else { "" };""", 'let host = { let _ = host_read; "" };', T),
 # The deps.dev parent fallback (FR-008, FR-013, #1776)
 ("D01 an offline scan asks deps.dev", SC,
  "    if !offline && !args.no_deps_dev {", "    if !args.no_deps_dev {", T),
 ("D02 a 404 is reported as a failure", MR, "Ok(None) => Lookup::Unknown,", "Ok(None) => Lookup::Failed,", T),
 ("D03 a failure does not stop further lookups", MR, "                    state.tripped = true;", "                    state.tripped = false;", T),
 ("D04 an import entry is a managed dependency", MR, 'if version.is_empty() || scope == "import" {', "if version.is_empty() {", T),
 ("D05 an absent BOM is not asked", MV,
  "            cache.lookup_online(&bom_g, &entry.artifact_id, &bom_v)\n", f"            {{ let _ = (&bom_g, &bom_v); {NA} }}\n", T),
 ("D06 an absent parent is not asked", MV,
  "            Some(lookup) => lookup.lookup(g, a, v),", f"            Some(_) => {NA},", T),
 # root-only (FR-010, #1777)
 ("R01 root-only drops a reactor's modules", PJ,
  "                declared_member_dirs.extend(dirs.iter().cloned());", "                let _ = dirs;", T),
 ("R02 a module's own modules are not followed", MV,
  "            queue.push(module_pom);\n        }\n    }", "            let _ = module_pom;\n        }\n    }", T),
 # The JAR claim (FR-011)
 ("J01 the Maven reader claims no JAR", MV,
  "    fn claims(&self) -> crate::scan_fs::catalog::ClaimKind {\n        crate::scan_fs::catalog::ClaimKind::Other",
  "    fn claims(&self) -> crate::scan_fs::catalog::ClaimKind {\n        crate::scan_fs::catalog::ClaimKind::None", T),
 ("J02 a repository component cites the scan root", MV,
  "            if entry.source_path == root_source {\n                entry.source_path = jar;",
  "            if entry.source_path == root_source {\n                let _ = jar;", T),
]
