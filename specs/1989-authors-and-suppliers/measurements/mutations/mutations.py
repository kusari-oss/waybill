# Spec 1989 (T037): plan.md's decision points.
# id | file | old | new | nextest args (after -p waybill)
P = "waybill-cli/src/scan_fs/package_db/"
GEM = P + "gem.rs"
ENR = P + "npm/enrich.rs"
WALK = P + "npm/walk.rs"
DI = P + "pip/dist_info.rs"
PIP = P + "pip/mod.rs"
NU = P + "nuget/mod.rs"
CA = P + "cargo.rs"
MOD = "waybill-cli/src/scan_fs/mod.rs"
META = "waybill-cli/src/generate/cyclonedx/metadata.rs"
SP2D = "waybill-cli/src/generate/spdx/document.rs"
SP3D = "waybill-cli/src/generate/spdx/v3_document.rs"
SP3A = "waybill-cli/src/generate/spdx/v3_agents.rs"
CR = "waybill-cli/src/binding/user_metadata/creator.rs"
XCDX = "waybill-cli/src/parity/extractors/cdx.rs"
XSP2 = "waybill-cli/src/parity/extractors/spdx2.rs"
SUITES = ["authors_and_suppliers", "cargo_host_reads", "sbom_user_metadata", "holistic_parity"]
UNIT = "s1989|authors::|gem::tests|enrich::tests|dist_info::tests|supplier_tests|creator::tests"
T = ["--bins", *[a for s in SUITES for a in ("--test", s)],
     "-E", f"test(/{UNIT}/) | " + " | ".join(f"binary_id(waybill::{s})" for s in SUITES)]
M = [
 # Installed packages (R2)
 ("R01 gem: an installed gemspec's authors are not set", GEM,
  "    super::authors::set(&mut extra_annotations, &authors);\n    Some(PackageDbEntry {",
  "    let _ = &authors;\n    Some(PackageDbEntry {", T),
 ("R02 gem: the authors array is joined into one", GEM,
  "    if out.is_empty() {\n        None\n    } else {\n        Some(out)\n    }",
  "    if out.is_empty() {\n        None\n    } else {\n        Some(vec![out.join(\", \")])\n    }", T),
 ("R03 npm: a string author is not parsed (email and URL kept in the name)", ENR,
  "        serde_json::Value::String(s) => Author::parse(s),",
  "        serde_json::Value::String(s) => Some(Author { name: s.trim().to_string(), email: None }),", T),
 ("R04 npm: the maintainers fallback restored", ENR,
  "    match pkg_json.get(\"author\")? {",
  "    match pkg_json.get(\"author\").or_else(|| pkg_json.get(\"maintainers\").and_then(|m| m.get(0)))? {", T),
 ("R05 pip: Author-email is not split", DI,
  "    let listed = author_email.map(|e| parse_list(e, &[','])).unwrap_or_default();",
  "    let listed: Vec<Author> = author_email.and_then(Author::parse).into_iter().collect();", T),
 ("R06 pip: a distribution's authors are not set", DI,
  "            &dist_info_authors(self.author.as_deref(), self.author_email.as_deref()),",
  "            &[],", T),
 # The own-package supplier (R3)
 ("S01 the own-package rule dropped", MOD,
  "                    if own {", "                    if false {", T),
 ("S02 the own-package rule applied to every component", MOD,
  "                    if own {", "                    if true {", T),
 # Own-package authors (R4)
 ("O01 npm: the own package's author dropped", WALK,
  "    // Spec 1989 (#2065, research R4): the project's own `author`.\n    if let Some(author) = extract_author(&parsed) {",
  "    // Spec 1989 (#2065, research R4): the project's own `author`.\n    if let Some(author) = extract_author(&serde_json::Value::Null) {", T),
 ("O02 pypi: the own package's authors dropped", PIP,
  "    crate::scan_fs::package_db::authors::set(&mut extra_annotations, &pyproject_authors(project));",
  "    let _ = pyproject_authors(project);", T),
 ("O03 gem: the own package's authors dropped", GEM,
  "    super::authors::set(&mut extra_annotations, &authors);\n\n    // Milestone 116",
  "    let _ = &authors;\n\n    // Milestone 116", T),
 ("O04 nuget: Authors not read", NU,
  "    if let Some(raw) = property_map.get(\"authors\")", "    if let Some(raw) = property_map.get(\"no-such-property\")", T),
 ("O05 cargo: the own crate's authors dropped", CA,
  "        &resolve_cargo_main_module_authors(manifest_dir, package, workspace),", "        &[],", T),
 ("O06 cargo: authors.workspace = true not resolved", CA,
  "            workspace.lookup_authors_for_member(manifest_dir).map(<[String]>::to_vec).unwrap_or_default()",
  "            Vec::new()", T),
 ("O07 CycloneDX: the promoted subject's authors dropped", META,
  "        if !authors.is_empty() {\n            metadata[\"component\"][\"authors\"]",
  "        if false {\n            metadata[\"component\"][\"authors\"]", T),
 # SPDX 3 author email (R5)
 ("W01 SPDX 3: the author Person's email identifier dropped", SP3A,
  "                if let Some(email) = &author.email {", "                if let Some(email) = author.email.as_ref().filter(|_| false) {", T),
 # Creators (R6)
 ("C01 contact() returns the whole name", CR,
  "        let whole = Contact { name: self.name.clone(), email: None, url: None };\n",
  "        let whole = Contact { name: self.name.clone(), email: None, url: None };\n        if !whole.name.is_empty() { return whole; }\n", T),
 ("C02 CycloneDX: a Person creator's email dropped", META,
  "                user_authors.push(match c.email {", "                user_authors.push(match None::<String> {", T),
 ("C03 CycloneDX: an Organization creator's email dropped", META,
  "    if let Some(email) = c.email {\n        entity[\"contact\"]", "    if let Some(email) = c.email.filter(|_| false) {\n        entity[\"contact\"]", T),
 ("C04 SPDX 2.3: a creator's email dropped", SP2D,
  "        creators.push(match c.email {", "        creators.push(match None::<String> {", T),
 ("C05 SPDX 3: a creator's email identifier dropped", SP3D,
  "[(\"email\", contact.email), (\"urlScheme\", contact.url)]", "[(\"email\", None::<String>), (\"urlScheme\", contact.url)]", T),
 # Parity (R7)
 ("P01 A5's CycloneDX extractor ignores the email", XCDX,
  "            Some(match first.get(\"email\").and_then(Value::as_str) {", "            Some(match None::<&str> {", T),
 ("P02 G5's SPDX 2.3 extractor ignores the email", XSP2,
  "        out.insert(match rest.strip_suffix(')').and_then(|r| r.rsplit_once(\" (\")) {",
  "        out.insert(match None::<(&str, &str)> {", T),
]
