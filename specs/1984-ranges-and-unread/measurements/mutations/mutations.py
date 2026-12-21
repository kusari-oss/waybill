# Spec 1984 (T029): the plan's decision points.
# id | file | old | new | nextest args (after -p waybill)
P = "waybill-cli/src/scan_fs/package_db/"
VR = P + "version_requirement.rs"
X = "crate::scan_fs::package_db::version_requirement::exact(crate::scan_fs::package_db::version_requirement::Grammar::"
# tasks.md T029: the spec's unit tests, its suite, and the baseline suite T024 touched.
T = ["--bins", "--test", "declared_ranges", "--test", "post_move_reader_fixes",
     "-E", "test(/spec1984/) | binary_id(waybill::declared_ranges) | binary_id(waybill::post_move_reader_fixes)"]
M = [
 # The rule: each exact form, and the not-exact test
 ("R01 composer = and == are not stripped", VR,
  "let v = raw.strip_prefix(\"==\").or_else(|| raw.strip_prefix('=')).unwrap_or(raw).trim();", "let v = raw.trim();", T),
 ("R02 Gradle's strict v!! is not stripped", VR,
  "let v = raw.strip_suffix(\"!!\").filter(|_| grammar == Grammar::Maven).unwrap_or(raw);", "let v = raw;", T),
 ("R03 [v] is not stripped", VR,
  "match v.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {", "match None::<&str> {", T),
 ("R04 [a,b] is taken as exact", VR,
  "Some(inner) if !inner.contains(',') => inner,", "Some(inner) => inner,", T),
 ("R05 unspecified is a version", VR,
  "if v.is_empty() || v == \"unspecified\" ||", "if v.is_empty() ||", T),
 ("R06 whitespace does not mark a range", VR,
  "c.is_whitespace() || RANGE_CHARS.contains(&c)", "RANGE_CHARS.contains(&c)", T),
 ("R07 a + segment (1.+) is a version", VR,
  "matches!(s, \"x\" | \"X\" | \"*\" | \"+\")", "matches!(s, \"x\" | \"X\" | \"*\")", T),
 ("R08 any + marks a range (1.2.3+build)", VR,
  "if v.split('.').any(|s| matches!(s, \"x\" | \"X\" | \"*\" | \"+\")) {", "if v.contains('+') || v.split('.').any(|s| matches!(s, \"x\" | \"X\" | \"*\")) {", T),
 ("R09 a version must start with a digit (r09)", VR,
  "if v.is_empty() || v == \"unspecified\" ||", "if v.is_empty() || !v.starts_with(|c: char| c.is_ascii_digit()) || v == \"unspecified\" ||", T),
 ("R10 composer branches are versions", VR,
  "Grammar::Composer => !v.starts_with(\"dev-\") && !v.ends_with(\"-dev\"),", "Grammar::Composer => true,", T),
 ("R11 Maven dynamic keywords are versions", VR,
  "Grammar::Maven => !v.starts_with(\"latest.\") && v != \"RELEASE\" && v != \"LATEST\",", "Grammar::Maven => true,", T),
 ("R12 helm partial 1.2 is exact", VR,
  "core.split('.').count() >= 3", "core.split('.').count() >= 1", T),
 # Each reader's call: the raw requirement becomes the version again
 ("D01 pub", P + "dart.rs", X + "Pub, c)", "Some(c.to_string())", T),
 ("D02 composer", P + "composer.rs", X + "Composer, constraint)", "Some(constraint.to_string())", T),
 ("D03 helm", P + "helm.rs", X + "Helm, &version)", "Some(version.to_string())", T),
 ("D04 Kotlin DSL", P + "kotlin_dsl/build_script.rs", X + "Maven, &dep.version)", "Some(dep.version.clone())", T),
 ("D05 maven, resolved value", P + "maven.rs", X + "Maven, &v)", "Some(v.to_string())", T),
 ("D06 maven, transitive seeds", P + "maven.rs", X + "Maven, &version)", "Some(version.clone())", T),
 ("D07 nuget", P + "nuget/mod.rs", X + "Nuget, &v)", "Some(v.clone())", T),
 # Maven's and NuGet's C151 for a range
 ("T01 maven range C151", P + "maven.rs", "_ if is_range => \"version range in pom.xml", "_ if false => \"version range in pom.xml", T),
 ("T02 nuget range C151", P + "nuget/mod.rs", "Some(file) if !acc_entry.ranges.is_empty() =>", "Some(file) if false =>", T),
 # conan
 ("C01 conanfile.txt [test_requires] is not a section", P + "conan.rs",
  "\"test_requires\" => Section::TestRequires,", "\"test_requires_off\" => Section::TestRequires,", T),
 ("C02 conanfile.py test_requires = [...] is not matched", P + "conan.rs",
  "r\"(?m)^\\s*(requires|tool_requires|build_requires|test_requires)\\s*=\\s*\\[\",",
  "r\"(?m)^\\s*(requires|tool_requires|build_requires)\\s*=\\s*\\[\",", T),
 ("C03 the list ends at a ] inside quotes", P + "conan.rs",
  "            Some(_) => current.push(ch),", "            Some(_) if ch == ']' => break,\n            Some(_) => current.push(ch),", T),
 # The count
 ("N01 path-outside-scan-root is not counted", P + "identity_records.rs",
  "Self::PathNotAProject | Self::PathOutsideScanRoot | Self::UrlNotADistribution => Some(\"pip\"),",
  "Self::PathOutsideScanRoot => None,\n            Self::PathNotAProject | Self::UrlNotADistribution => Some(\"pip\"),", T),
 ("N02 compositions keeps pip, not pypi", "waybill-cli/src/generate/cyclonedx/compositions.rs", "\"pip\" => \"pypi\",", "\"pip\" => \"pip\",", T),
 # Merges
 ("U01 Maven keeps the first declaration's range only", P + "maven.rs",
  "if !existing.requirement_ranges.contains(range) {", "if false && !existing.requirement_ranges.contains(range) {", T),
]
