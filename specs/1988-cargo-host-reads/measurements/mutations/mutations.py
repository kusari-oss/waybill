# Spec 1988 (T027): plan.md's decision points.
# id | file | old | new | nextest args (after -p waybill)
P = "waybill-cli/src/scan_fs/package_db/"
CA = P + "cargo.rs"
HC = P + "cargo/host_cache.rs"
CDX = "waybill-cli/src/generate/cyclonedx/builder.rs"
SP2 = "waybill-cli/src/generate/spdx/packages.rs"
SP3 = "waybill-cli/src/generate/spdx/v3_agents.rs"
SUITES = ["cargo_host_reads", "cargo_source_identity", "repository_document", "holistic_parity"]
UNIT = "s1988|host_cache|git_checkout|internal_filter"
T = ["--bins", *[a for s in SUITES for a in ("--test", s)],
     "-E", f"test(/{UNIT}/) | " + " | ".join(f"binary_id(waybill::{s})" for s in SUITES)]
GATE = "                if ctx.scan_mode == crate::scan_fs::ScanMode::Path && ctx.cargo.host_cache {"
M = [
 # The gate (R1)
 ("G01 the host cargo home is read without the flag", CA, GATE,
  "                if ctx.scan_mode == crate::scan_fs::ScanMode::Path {", T),
 ("G02 an image scan reads the host cargo home under the flag", CA, GATE,
  "                if ctx.cargo.host_cache {", T),
 ("G03 the checkout read runs without the flag", CA,
  GATE + "\n                    git_checkout::apply(&mut entries);",
  "                if ctx.scan_mode == crate::scan_fs::ScanMode::Path { git_checkout::apply(&mut entries); }\n" + GATE, T),
 # The cargo home (R2)
 ("H01 $CARGO_HOME is ignored", HC,
  '    if let Some(h) = std::env::var_os("CARGO_HOME").filter(|h| !h.is_empty()) {',
  '    if let Some(h) = std::env::var_os("WAYBILL_NO_SUCH_VARIABLE").filter(|h| !h.is_empty()) {', T),
 # The registry read (R3)
 ("R01 authors become the supplier again", HC,
  "            let Some(authors) = found else { continue };",
  "            let Some(authors) = found else { continue };\n            e.maintainer = Some(authors.join(\", \"));", T),
 ("R02 any registry's directory is read", HC,
  '        dir_name.starts_with("index.crates.io-") || dir_name == "github.com-1ecc6299db9ec823"',
  "        !dir_name.is_empty()", T),
 ("R03 a git crate takes a cached crate's authors", HC,
  "            if !super::super::from_crates_io(&e.purl, e.source_type.as_deref()) {",
  "            if false {", T),
 # The record (R5)
 ("C01 a registry crate carries no C340", HC,
  '            e.extra_annotations.insert(\n                super::super::git_checkout::HOST_CACHE_FACTS_KEY.to_string(),\n                serde_json::json!({"cache": "cargo-registry-src", "fields": ["authors"]}),\n            );',
  "", T),
 # The writers (R4)
 ("W01 CycloneDX authors[] dropped", CDX,
  "            if !authors.is_empty() {\n                entry[\"authors\"] = json!(authors",
  "            if false {\n                entry[\"authors\"] = json!(authors", T),
 ("W02 SPDX 2.3 originator dropped", SP2,
  "        originator: originator_string(c),", "        originator: None,", T),
 ("W03 SPDX 3 originatedBy dropped", SP3,
  "                attach.originated_by.push(iri);", "                let _ = iri;", T),
 ("W04 SPDX 2.3 originator drops the email", SP2,
  '        Some(e) => format!("Person: {} ({e})", first.name),',
  '        Some(_e) => format!("Person: {}", first.name),', T),
]
