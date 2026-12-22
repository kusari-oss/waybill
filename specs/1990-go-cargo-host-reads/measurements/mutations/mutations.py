# Spec 1990 (T029): plan.md's decision points.
# id | file | old | new | nextest args (after -p waybill)
# Run with WAYBILL_TEST_CARGO_HOME set to a populated cargo home, so the
# local-only cargo tests run (analyze A1).
P = "waybill-cli/src/scan_fs/package_db/"
HC = P + "golang/host_cache.rs"
LEG = P + "golang/legacy.rs"
SCR = P + "golang/scratch.rs"
MOD = P + "mod.rs"
CA = P + "cargo.rs"
SEC = P + "cargo/sections.rs"
SCOPE = "waybill-cli/src/resolve/cargo_scope.rs"
CMD = "waybill-cli/src/cli/scan_cmd.rs"
SUITES = ["go_cargo_host_reads", "read_only_scan", "go_build_inclusion"]
UNIT = "s1990|cargo_scope::|verdict_|each_no_evidence|golang::scratch"
T = ["--bins", *[a for s in SUITES for a in ("--test", s)],
     "-E", f"test(/{UNIT}/) | " + " | ".join(f"binary_id(waybill::{s})" for s in SUITES)]
M = [
 # The gate (R1)
 ("G01 gate: always allowed", HC,
  '    std::env::var(ENV).map(|v| v == "1").unwrap_or(false)',
  '    let _ = std::env::var(ENV);\n    true', T),
 ("G02 gate: scan_cmd drops the directory-only condition", CMD,
  "    if args.go_host_cache && args.image.is_none() && args.image_id.is_none() {",
  "    if args.go_host_cache {", T),
 ("G03 gate: the cataloger drops its scan-mode check", LEG,
  "            host_cache: ctx.go.host_cache && ctx.scan_mode == crate::scan_fs::ScanMode::Path,",
  "            host_cache: ctx.go.host_cache,", T),
 # waybill's walk (R2)
 ("W01 walk: the host added without the gate", LEG,
  "        if host {\n            if let Some(cache) = crate::scan_fs::package_db::golang::host_cache::host_module_cache() {",
  "        if true {\n            if let Some(cache) = crate::scan_fs::package_db::golang::host_cache::host_module_cache() {", T),
 ("W02 walk: $GOPATH ignored under the gate", HC,
  '    if let Some(first) = std::env::var_os("GOPATH")',
  '    if let Some(first) = std::env::var_os("WAYBILL_MUTANT_NO_GOPATH")', T),
 # The children (R3)
 ("C01 children: GOMODCACHE and GOPATH not set", SCR,
  '                cmd.env("GOMODCACHE", cache).env("GOPATH", gopath);',
  '                let _ = (cache, gopath);', T),
 ("C02 children: GOPATH not set", SCR,
  '                cmd.env("GOMODCACHE", cache).env("GOPATH", gopath);',
  '                cmd.env("GOMODCACHE", cache);\n                let _ = gopath;', T),
 ("C03 children: GOENV=off not set", SCR,
  '            cmd.env("GOENV", "off");\n',
  '', T),
 ("C04 children: -modcacherw dropped", SCR,
  '            add_goflag(cmd, "-modcacherw");\n',
  '', T),
 # cargo metadata (R4)
 ("K01 cargo: metadata runs online without the flag", CA,
  "        let metadata_allowed = ctx.scan_mode == crate::scan_fs::ScanMode::Path && ctx.cargo.host_cache;",
  "        let metadata_allowed = ctx.scan_mode == crate::scan_fs::ScanMode::Path;", T),
 ("K02 cargo: C199 says absent-offline online", CA,
  "        let skip_reason = if offline { NoEvidenceReason::Offline } else { NoEvidenceReason::NoHostCache };",
  "        let skip_reason = NoEvidenceReason::Offline;", T),
 # The record (R5)
 ("R01 record: no C345 for module-cache edges", LEG,
  "        ResolutionStep::GoModCache => {\n            let from = module_cache_mod_file(module, version);",
  "        ResolutionStep::Proxy => {\n            let from = module_cache_mod_file(module, version);", T),
 ("R02 record: no C345 for go mod graph edges", LEG,
  '        ResolutionStep::GoModGraph => Some("go mod graph".to_string()),',
  '        ResolutionStep::GoModGraph => None,', T),
 ("R03 record: an in-root cache recorded as the host's", LEG,
  "            host_cache::host_module_cache()?.join(&from).is_file().then_some(from)",
  "            Some(from)", T),
 ("R04 record: no C345 for a go mod why verdict", MOD,
  "        if host {\n            add_management_records(",
  "        if false && host {\n            add_management_records(", T),
 ("R05 record: a needed verdict recorded on a cache-resolved module", MOD,
  '            GoModWhyVerdict::ProdNeeded => {\n                classified.insert(e.name.clone());\n                if go_fallback_discovered(e) {',
  '            GoModWhyVerdict::ProdNeeded => {\n                classified.insert(e.name.clone());\n                if true {', T),
 ("R06 record: no C345 for cargo metadata scopes", SCOPE,
  "        let decided = fact(c, \"activation\") || derived.scope.get(purl) != without.scope.get(purl);",
  "        let decided = false && (fact(c, \"activation\") || derived.scope.get(purl) != without.scope.get(purl));", T),
 ("R07 record: the counterfactual keeps cargo metadata's proc-macro marks", SCOPE,
  "    for c in without_components.iter_mut().filter(|c| fact(c, \"proc-macro\")) {\n        c.extra_annotations.remove(PROC_MACRO_KEY);\n    }",
  "    let _ = &mut without_components;", T),
 ("R08 record: a stale cargo-home record is kept", SCOPE,
  '            elements.retain(|e| !(e["source"] == "cargo-home" && e["from"] == "cargo metadata"));',
  '            elements.retain(|_| true);', T),
 ("R09 record: build-inclusion ranked first", MOD,
  '["version", "scope", "hashes", "dependencies", "build-inclusion"]',
  '["build-inclusion", "version", "scope", "hashes", "dependencies"]', T),
 # The warning (R6)
 ("N01 warning: emitted with the flag", HC,
  "    if allowed() || !read_go_modules || !directory_scan {",
  "    if !read_go_modules || !directory_scan {", T),
 ("N02 warning: never emitted", HC,
  "    if allowed() || !read_go_modules || !directory_scan {",
  "    if true {", T),
 ("N03 warning: cargo's never emitted", CA,
  "                    if let Some(home) = host_cache::cargo_home().filter(|h| h.is_dir()) {",
  "                    if let Some(home) = host_cache::cargo_home().filter(|_| false) {", T),
]
