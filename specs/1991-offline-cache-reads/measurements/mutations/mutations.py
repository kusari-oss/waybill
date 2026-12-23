# Spec 1991 (T023): plan.md's decision points.
# id | file | old | new | nextest args (after -p waybill)
CMD = "waybill-cli/src/cli/scan_cmd.rs"
DD = "waybill-cli/src/enrich/depsdev_source.rs"
HCF = "waybill-cli/src/scan_fs/package_db/host_cache_facts.rs"
G = "waybill-cli/src/scan_fs/package_db/golang/"
SCR = G + "scratch.rs"
MW = G + "mod_why.rs"
HC = G + "host_cache.rs"
MAIN = "waybill-cli/src/main.rs"
SUITES = ["offline_cache_reads", "truthful_licences", "cargo_host_reads", "repository_document", "go_cargo_host_reads"]
UNIT = "s1991|host_cache_facts|depsdev_source|golang::scratch|deps_dev_disk_cache"
T = ["--bins", *[a for s in SUITES for a in ("--test", s)],
     "-E", f"test(/{UNIT}/) | " + " | ".join(f"binary_id(waybill::{s})" for s in SUITES)]
M = [
 # The deps.dev gate (R1)
 ("D01 gate: the disk cache always on offline", CMD,
  "    !args.enrich_no_cache && (!offline || args.deps_dev_offline_cache)",
  "    let _ = (offline, args.deps_dev_offline_cache);\n    !args.enrich_no_cache", T),
 ("D02 gate: the flag ignored", CMD,
  "    !args.enrich_no_cache && (!offline || args.deps_dev_offline_cache)",
  "    let _ = args.deps_dev_offline_cache;\n    !args.enrich_no_cache && !offline", T),
 ("D03 gate: --enrich-no-cache no longer wins", CMD,
  "    !args.enrich_no_cache && (!offline || args.deps_dev_offline_cache)",
  "    (!offline || args.deps_dev_offline_cache)", T),
 # The record (R2)
 ("R01 record: missing", DD,
  "            if let Some(fetched) = source.disk_fetched_at(&key) {",
  "            if let Some(fetched) = source.disk_fetched_at(&key).filter(|_| false) {", T),
 ("R02 record: fetched is the scan's time", DD,
  "                    rfc3339(fetched),",
  "                    { let _ = fetched; rfc3339(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs() + 1) },", T),
 ("R03 record: licenses missing from fields", DD,
  "                if component.licenses.len() > licenses_before {\n                    fields.push(\"licenses\");\n                }",
  "                let _ = licenses_before;", T),
 ("R04 record: the second pass loses fetched_at", DD,
  "            .get(&(key.system.to_string(), key.name.clone(), key.version.clone()))\n            .copied()",
  "            .remove(&(key.system.to_string(), key.name.clone(), key.version.clone()))", T),
 ("R05 record: online disk hits recorded too", DD,
  "                        if self.offline {\n                            self.disk_fetched",
  "                        if true {\n                            self.disk_fetched", T),
 ("R06 record: C340 an object again for one element", HCF,
  "    annotations.insert(KEY.to_string(), Value::Array(elements));",
  "    let v = if elements.len() == 1 { elements[0].clone() } else { Value::Array(elements) };\n    annotations.insert(KEY.to_string(), v);", T),
 ("R07 record: the latest fetched kept", HCF,
  "        (Some(a), Some(b)) => Some(a.min(b)),",
  "        (Some(a), Some(b)) => Some(a.max(b)),", T),
 # Go (R5)
 ("G01 Go: GOCACHE not set", SCR,
  ".env(\"GOPATH\", &dirs.gopath).env(\"GOCACHE\", &dirs.gocache);",
  ".env(\"GOPATH\", &dirs.gopath);", T),
 ("G02 Go: an offline go list keeps the user's HOME", MW,
  "    if offline {\n        super::scratch::isolate_home(&mut cmd);\n    }",
  "    if false {\n        super::scratch::isolate_home(&mut cmd);\n    }", T),
 ("G03 Go: an online go list loses the user's HOME", MW,
  "    if offline {\n        super::scratch::isolate_home(&mut cmd);\n    }",
  "    if true {\n        super::scratch::isolate_home(&mut cmd);\n    }", T),
 ("G04 Go: telemetry not switched off in the scan's home", SCR,
  "        telemetry_off(&dirs.home);\n",
  "", T),
 ("G05 Go: the go version probes not isolated", SCR,
  "    cmd.arg(\"version\");\n    isolate_home(&mut cmd);",
  "    cmd.arg(\"version\");", T),
 ("G06 Go: go env runs without the gate", HC,
  "    if !allowed() {\n        return from_environment();\n    }",
  "    if false {\n        return from_environment();\n    }", T),
 ("G07 Go: isolate_home applies under the gate", SCR,
  "pub(crate) fn isolate_home(cmd: &mut Command) {\n    if super::host_cache::allowed() {\n        return;\n    }",
  "pub(crate) fn isolate_home(cmd: &mut Command) {", T),
 ("G08 Go: XDG_CONFIG_HOME not set", SCR,
  "        cmd.env(\"HOME\", &dirs.home).env(\"XDG_CONFIG_HOME\", dirs.home.join(\".config\"));",
  "        cmd.env(\"HOME\", &dirs.home);", T),
 # Test hygiene (R6)
 ("H01 hygiene: the guard in main removed", MAIN,
  "    let _scratch_guard = scan_fs::package_db::golang::scratch::ScratchRootGuard::new();\n\n    match cli.command {",
  "    match cli.command {", T),
]
