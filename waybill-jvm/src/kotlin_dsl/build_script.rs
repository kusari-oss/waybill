//! Kotlin DSL `build.gradle.kts` dependency extractor.
//!
//! Surface-syntax regex extraction; not a full Kotlin parser (Constitution
//! Principle I + Strict Boundary 3 prohibit the dependencies). Three regex
//! shapes per contracts/kotlin-dsl-extraction.md § "`build.gradle.kts` dep
//! declaration surface syntax":
//!
//! 1. Fully-qualified string-literal GAV:
//!    `implementation("com.squareup.okhttp3:okhttp:4.12.0")`
//! 2. Catalog-alias: `implementation(libs.okhttp)`
//! 3. Named-args: `implementation(group = "g", name = "n", version = "v")`
//!
//! Source-set tracking via brace-depth counting tags each declaration
//! with the originating KMP source-set name (`commonMain`, `jvmMain`, …)
//! or `None` for top-level `dependencies { ... }` blocks.

use std::path::Path;
use std::sync::LazyLock;

use waybill_common::resolution::LifecycleScope;
use waybill_common::types::purl::{encode_purl_segment, Purl};
use regex::Regex;
use serde_json::Value as JsonValue;

use waybill_catalog::entry::PackageDbEntry;
use super::version_catalog::{self, VersionCatalog};
use super::KmpSourceSetTracker;

#[derive(Debug, Clone)]
pub struct KotlinDslEntry {
    /// Dep configuration name as written (`implementation`, `api`,
    /// `testImplementation`, etc.).
    pub config: String,
    pub raw: KotlinDepRaw,
    pub source_set: Option<String>,
    /// Spec 1978 (#2036): the variable an emptied version named, when no
    /// literal defines it ([`resolve_variables`]).
    pub unresolved_version: Option<String>,
}

#[derive(Debug, Clone)]
pub enum KotlinDepRaw {
    Gav { group: String, name: String, version: String },
    PartialGav { group: String, name: String },
    CatalogAlias { alias: String },
}

static GAV_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        // Spec 1978: a `${…}` inside the string may hold quotes
        // (`${property("x")}`); before, the string ended at the first.
        r#"(?m)^\s*(?P<config>implementation|api|testImplementation|androidTestImplementation|debugImplementation|releaseImplementation|kapt|annotationProcessor|ksp|runtimeOnly|compileOnly|testRuntimeOnly|testCompileOnly)\s*\(\s*"(?P<gav>(?:\$\{[^}]*\}|[^"])+)"\s*\)"#,
    )
    .expect("GAV regex compiles")
});

static CATALOG_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?m)^\s*(?P<config>implementation|api|testImplementation|androidTestImplementation|debugImplementation|releaseImplementation|kapt|annotationProcessor|ksp|runtimeOnly|compileOnly|testRuntimeOnly|testCompileOnly)\s*\(\s*libs\.(?P<alias>[\w\.]+)\s*\)"#,
    )
    .expect("catalog regex compiles")
});

static NAMED_ARGS_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?m)^\s*(?P<config>implementation|api|testImplementation|androidTestImplementation|debugImplementation|releaseImplementation|kapt|annotationProcessor|ksp|runtimeOnly|compileOnly|testRuntimeOnly|testCompileOnly)\s*\(\s*group\s*=\s*"(?P<group>[^"]+)"\s*,\s*name\s*=\s*"(?P<name>[^"]+)"\s*,\s*version\s*=\s*"(?P<version>[^"]+)"\s*\)"#,
    )
    .expect("named-args regex compiles")
});

/// Spec 1983 (#2092): a configuration call, whatever its argument.
static CALL_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"^\s*(?:implementation|api|testImplementation|androidTestImplementation|debugImplementation|releaseImplementation|kapt|annotationProcessor|ksp|runtimeOnly|compileOnly|testRuntimeOnly|testCompileOnly)\s*\("#,
    )
    .expect("call regex compiles")
});

/// Spec 1983 (#2092, A6): the arguments of the configuration calls
/// [`extract_deps`] cannot read, as written, whitespace collapsed: a
/// concatenation, a call such as `kotlin("stdlib")`, a reference, a string
/// that is no coordinate, or a call spread over several lines. A project,
/// file or platform argument names no external coordinate and is not one
/// (`gradle::static_parser::NOT_EXTERNAL`, Groovy's list). Before, each was
/// dropped with no record, where the Groovy reader records it (spec 1981).
pub fn unread_declarations(content: &str) -> Vec<String> {
    let lines: Vec<&str> = content.lines().collect();
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let Some(call) = CALL_RE.find(line) else { continue };
        if let Some(c) = GAV_RE.captures(line) {
            if let Some(gav) = c.name("gav").filter(|g| parse_gav_string(g.as_str()).is_none()) {
                out.push(gav.as_str().to_string());
            }
            continue;
        }
        if CATALOG_RE.is_match(line) || NAMED_ARGS_RE.is_match(line) {
            continue;
        }
        // The argument: to the parenthesis that closes the call, across lines.
        let mut text = line[call.end()..].to_string();
        let mut next = i + 1;
        let arg = loop {
            if let Some(end) = closing_paren(&text) {
                break Some(text[..end].to_string());
            }
            match lines.get(next) {
                Some(l) if next < i + 50 => {
                    text.push(' ');
                    text.push_str(l);
                    next += 1;
                }
                _ => break None,
            }
        };
        let arg = arg.unwrap_or(text).split_whitespace().collect::<Vec<_>>().join(" ");
        if arg.is_empty() || crate::gradle::static_parser::names_no_external(&arg) {
            continue;
        }
        out.push(arg);
    }
    out
}

/// The byte offset of the `)` closing a call whose `(` came just before
/// `text`, quotes respected; `None` if `text` does not close it.
fn closing_paren(text: &str) -> Option<usize> {
    let (mut depth, mut quote) = (0usize, None::<char>);
    for (i, ch) in text.char_indices() {
        match (quote, ch) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(ch),
            (None, '(') => depth += 1,
            (None, ')') if depth == 0 => return Some(i),
            (None, ')') => depth -= 1,
            _ => {}
        }
    }
    None
}

/// Source-set name as it appears immediately before `{ dependencies {` —
/// e.g., `commonMain`, `jvmMain`, `iosX64Main`. The regex captures the
/// identifier preceding a `{` brace; the brace-depth walker then notes
/// that any `dependencies {` block inside it inherits this name.
static SOURCE_SET_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"^\s*(?P<name>[A-Za-z_][A-Za-z0-9_]*)\s*(?:\.\s*\w+\s*)?\{"#)
        .expect("source-set regex compiles")
});

/// Walks a `build.gradle.kts` file content line-by-line and returns
/// every dep declaration that matches one of the three surface shapes.
/// Source-set tracking via brace-depth counting populates the
/// `source_set` field on each entry; declarations inside a top-level
/// `dependencies { ... }` block have `source_set = None`.
pub fn extract_deps(content: &str) -> Vec<KotlinDslEntry> {
    let mut out: Vec<KotlinDslEntry> = Vec::new();
    let mut brace_stack: Vec<Option<String>> = Vec::new();
    // Track which depth level corresponds to `dependencies { ... }`
    // inside a source-set block. We push the source-set name onto the
    // brace_stack at the matching depth so when we encounter a dep
    // declaration line, the LAST source-set in the stack wins.

    for line in content.lines() {
        // Match dep declarations FIRST so the regexes capture before
        // brace-depth tracking advances. The brace position for `(...)`
        // doesn't affect block-level `{}` tracking.
        let active_source_set = brace_stack
            .iter()
            .rev()
            .find_map(|opt| opt.clone());

        if let Some(c) = GAV_RE.captures(line) {
            if let (Some(config), Some(gav)) = (c.name("config"), c.name("gav")) {
                if let Some(raw) = parse_gav_string(gav.as_str()) {
                    out.push(KotlinDslEntry {
                        config: config.as_str().to_string(),
                        raw,
                        source_set: active_source_set.clone(),
                        unresolved_version: None,
                    });
                }
            }
        } else if let Some(c) = CATALOG_RE.captures(line) {
            if let (Some(config), Some(alias)) = (c.name("config"), c.name("alias")) {
                out.push(KotlinDslEntry {
                    config: config.as_str().to_string(),
                    raw: KotlinDepRaw::CatalogAlias {
                        alias: alias.as_str().to_string(),
                    },
                    source_set: active_source_set.clone(),
                    unresolved_version: None,
                });
            }
        } else if let Some(c) = NAMED_ARGS_RE.captures(line) {
            if let (Some(config), Some(group), Some(name), Some(version)) = (
                c.name("config"),
                c.name("group"),
                c.name("name"),
                c.name("version"),
            ) {
                out.push(KotlinDslEntry {
                    config: config.as_str().to_string(),
                    raw: KotlinDepRaw::Gav {
                        group: group.as_str().to_string(),
                        name: name.as_str().to_string(),
                        version: version.as_str().to_string(),
                    },
                    source_set: active_source_set.clone(),
                    unresolved_version: None,
                });
            }
        }

        // Now advance brace-depth tracking based on this line's braces.
        for c in line.chars() {
            match c {
                '{' => {
                    // Look at what came before `{` on this line for a
                    // source-set name. We look only at the immediate
                    // prefix word.
                    let source_set_name =
                        SOURCE_SET_RE.captures(line).and_then(|c| {
                            c.name("name").map(|m| m.as_str().to_string())
                        });
                    // Only consider it a source-set if it's a known KMP
                    // identifier (heuristic: ends with `Main`/`Test`).
                    let is_kmp_source_set = source_set_name
                        .as_ref()
                        .is_some_and(|n| n.ends_with("Main") || n.ends_with("Test"));
                    brace_stack.push(if is_kmp_source_set {
                        source_set_name
                    } else {
                        None
                    });
                }
                '}' => {
                    brace_stack.pop();
                }
                _ => {}
            }
        }
    }
    out
}

fn parse_gav_string(s: &str) -> Option<KotlinDepRaw> {
    let parts: Vec<&str> = s.split(':').collect();
    match parts.len() {
        3 => Some(KotlinDepRaw::Gav {
            group: parts[0].to_string(),
            name: parts[1].to_string(),
            version: parts[2].to_string(),
        }),
        2 => Some(KotlinDepRaw::PartialGav {
            group: parts[0].to_string(),
            name: parts[1].to_string(),
        }),
        _ => None,
    }
}

/// Spec 1978 (#2036): resolve each declaration's variable references in
/// `scope` (`gradle::variables`). An unresolved version empties it and is
/// named on the entry; an unresolved group or name drops the declaration
/// into `unnamed` (C341), since no identity can be named.
pub fn resolve_variables(
    entries: Vec<KotlinDslEntry>,
    scope: &crate::gradle::variables::Scope,
    file_rel: &str,
    unnamed: &mut Vec<waybill_catalog::identity_records::UnnamedDeclaration>,
) -> Vec<KotlinDslEntry> {
    let mut out = Vec::with_capacity(entries.len());
    for mut entry in entries {
        let names = match &entry.raw {
            KotlinDepRaw::Gav { group, name, .. } | KotlinDepRaw::PartialGav { group, name } => Some((group.clone(), name.clone())),
            KotlinDepRaw::CatalogAlias { .. } => None,
        };
        if let Some((group, name)) = names {
            let (Ok(g), Ok(n)) = (scope.expand(&group), scope.expand(&name)) else {
                let declaration = match &entry.raw {
                    KotlinDepRaw::Gav { group, name, version } => format!("{group}:{name}:{version}"),
                    _ => format!("{group}:{name}"),
                };
                unnamed.push(waybill_catalog::identity_records::UnnamedDeclaration {
                    file: file_rel.to_string(),
                    declaration,
                    reason: waybill_catalog::identity_records::UnnamedReason::GradleVariableUnresolved,
                });
                continue;
            };
            match &mut entry.raw {
                KotlinDepRaw::Gav { group, name, version } => {
                    *group = g;
                    *name = n;
                    match scope.expand(version) {
                        Ok(v) => *version = v,
                        Err(var) => {
                            version.clear();
                            entry.unresolved_version = Some(var);
                        }
                    }
                }
                KotlinDepRaw::PartialGav { group, name } => {
                    *group = g;
                    *name = n;
                }
                KotlinDepRaw::CatalogAlias { .. } => {}
            }
        }
        out.push(entry);
    }
    out
}

/// Project Kotlin dep configuration → waybill lifecycle scope per
/// contracts/kotlin-dsl-extraction.md § "Dep-configuration →
/// lifecycle-scope mapping".
fn config_to_lifecycle_scope(config: &str) -> Option<LifecycleScope> {
    match config {
        "testImplementation"
        | "androidTestImplementation"
        | "testRuntimeOnly"
        | "testCompileOnly" => Some(LifecycleScope::Test),
        "debugImplementation" | "releaseImplementation" => Some(LifecycleScope::Development),
        "kapt" | "annotationProcessor" | "ksp" => Some(LifecycleScope::Build),
        // Spec 1983 (FR-005): compiled against, not on the runtime classpath,
        // as the Groovy and lockfile readers classify it.
        "compileOnly" => Some(LifecycleScope::Optional),
        _ => None,
    }
}

/// Resolve each `KotlinDslEntry` against the optional catalog and emit
/// `PackageDbEntry` records. Records source-set hits on the tracker; the
/// caller stamps the merged JSON-array onto every duplicate after
/// `tracker.finalize()`.
pub fn resolve_and_emit(
    entries: Vec<KotlinDslEntry>,
    catalog: Option<&VersionCatalog>,
    source_path: &Path,
    tracker: &mut KmpSourceSetTracker,
) -> Vec<PackageDbEntry> {
    let source_path_str = source_path.to_string_lossy().into_owned();
    let mut out: Vec<PackageDbEntry> = Vec::new();
    for entry in entries {
        let resolved = match &entry.raw {
            KotlinDepRaw::Gav { group, name, version } => Some(ResolvedDep {
                group: group.clone(),
                name: name.clone(),
                version: version.clone(),
            }),
            KotlinDepRaw::PartialGav { group, name } => {
                // Look up version via catalog where the library matches
                // group:name. v0.1 simple lookup: scan all catalog entries.
                catalog.and_then(|cat| {
                    cat.libraries
                        .values()
                        .find(|r| r.group == *group && r.name == *name)
                        .map(|r| ResolvedDep {
                            group: group.clone(),
                            name: name.clone(),
                            version: r.version.clone(),
                        })
                })
            }
            KotlinDepRaw::CatalogAlias { alias } => match catalog {
                Some(cat) => version_catalog::lookup(cat, alias).map(|r| ResolvedDep {
                    group: r.group.clone(),
                    name: r.name.clone(),
                    version: r.version.clone(),
                }),
                None => None,
            },
        };
        let Some(dep) = resolved else {
            // Spec 2007 (#2156): a form this reader does not read, as written.
            let written = match &entry.raw {
                KotlinDepRaw::PartialGav { group, name } => format!("{group}:{name}"),
                KotlinDepRaw::CatalogAlias { alias } => format!("libs.{alias}"),
                KotlinDepRaw::Gav { group, name, version } => format!("{group}:{name}:{version}"),
            };
            waybill_catalog::catalog::losses::form_not_read(waybill_catalog::walk_registry::ReaderId::KOTLIN_DSL, &written, source_path);
            tracing::warn!(
                target: "waybill::scan_fs::package_db::kotlin_dsl::build_script",
                source = %source_path_str,
                config = %entry.config,
                raw = ?entry.raw,
                "kotlin_dsl: dep declaration could not be resolved; dropping"
            );
            continue;
        };
        // Spec 1984 (#2091): only an exact version is the package URL's
        // version; a range or a dynamic one (`1.+`) gives a versionless
        // package URL, kept as written in `requirement_ranges`. A catalog's
        // version passes the same test.
        let exact = if dep.version.is_empty() { None } else { waybill_catalog::version_requirement::exact(waybill_catalog::version_requirement::Grammar::Maven, &dep.version) };
        let ranges: Vec<String> = if exact.is_none() && !dep.version.is_empty() { vec![dep.version.clone()] } else { Vec::new() };
        let Some(purl) = build_maven_purl(&dep.group, &dep.name, exact.as_deref().unwrap_or("")) else {
            // Spec 2007 (#2156): the document says so.
            waybill_catalog::catalog::losses::unnamed(waybill_catalog::walk_registry::ReaderId::KOTLIN_DSL, &format!("{}:{}:{}", dep.group, dep.name, dep.version), source_path);
            tracing::warn!(
                target: "waybill::scan_fs::package_db::kotlin_dsl::build_script",
                source = %source_path_str,
                group = %dep.group,
                name = %dep.name,
                version = %dep.version,
                "kotlin_dsl: PURL construction failed; dropping entry"
            );
            continue;
        };
        let mut extra_annotations: std::collections::BTreeMap<String, JsonValue> =
            Default::default();
        extra_annotations.insert(
            "waybill:source-files".to_string(),
            JsonValue::String(source_path_str.clone()),
        );
        // Milestone 236 (C151): buildscript-classpath declarations
        // always emit design-tier (see sbom_tier below); tag every
        // component with the Kotlin DSL buildscript reason string.
        let reason = match &entry.unresolved_version {
            Some(var) => format!("Gradle variable {var} has no literal definition"),
            None => "Kotlin DSL buildscript declaration; --include-declared-deps enables emission".to_string(),
        };
        extra_annotations.insert("waybill:unresolved-reason".to_string(), JsonValue::String(reason));
        // Spec 1983 (FR-005): why it is optional (C122).
        if config_to_lifecycle_scope(&entry.config) == Some(LifecycleScope::Optional) {
            extra_annotations.insert(
                "waybill:optional-derivation".to_string(),
                JsonValue::String("gradle-compile-only".to_string()),
            );
        }
        // Record the source-set hit BEFORE pushing the entry; the
        // tracker's finalize() runs later and stamps the merged array
        // onto every duplicate.
        if let Some(set) = entry.source_set.as_ref() {
            tracker.record(purl.clone(), set.clone());
        }
        let lifecycle_scope = config_to_lifecycle_scope(&entry.config);
        out.push(PackageDbEntry {
            extra_source_paths: Vec::new(),
            depends_ecosystem: None,
            build_inclusion: None,
            purl,
            name: dep.name,
            version: exact.unwrap_or_default(),
            arch: None,
            source_path: source_path_str.clone(),
            depends: Vec::new(),
            maintainer: None,
            licenses: Vec::new(),
            lifecycle_scope,
            requirement_ranges: ranges,
            source_type: None,
            buildinfo_status: None,
            evidence_kind: None,
            binary_class: None,
            binary_stripped: None,
            linkage_kind: None,
            detected_go: None,
            confidence: None,
            binary_packed: None,
            raw_version: None,
            parent_purl: None,
            npm_role: None,
            co_owned_by: None,
            hashes: Vec::new(),
            sbom_tier: Some(waybill_common::types::vocab::SbomTier::Design),
            shade_relocation: None,
            extra_annotations,
            binary_role: None,
        });
    }
    out
}

struct ResolvedDep {
    group: String,
    name: String,
    version: String,
}

fn build_maven_purl(group: &str, name: &str, version: &str) -> Option<Purl> {
    // Spec 1978: an unresolved version is no version (no `@`).
    let version = if version.is_empty() { String::new() } else { format!("@{}", encode_purl_segment(version)) };
    Purl::new(&format!("pkg:maven/{}/{}{version}", encode_purl_segment(group), encode_purl_segment(name))).ok()
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    /// Spec 1983 (#2092, A6): what the Kotlin DSL reader records as unread.
    #[test]
    fn spec1983_unread_declarations() {
        let content = r#"
val v = "1.0.0"
dependencies {
    implementation("org.waybill.fixture:waybill-fixture-literal:2.0.0")
    implementation(libs.waybill.alias)
    implementation(group = "g", name = "n", version = "1")
    implementation(project(":core"))
    implementation(platform("org.waybill.fixture:waybill-fixture-bom:1.0.0"))
    implementation(files("libs/a.jar"))
    testImplementation(testFixtures(project(":core")))
    testImplementation(testFixtures("org.waybill.fixture:waybill-fixture-tf:1.0.0"))
    implementation(kotlin("stdlib"))
    implementation("org.waybill.fixture:waybill-fixture-x:" + v)
    implementation(someLib)
    testImplementation("not-a-coordinate")
    api(
        "org.waybill.fixture:waybill-fixture-split:1.0.0"
    )
}
"#;
        assert_eq!(
            unread_declarations(content),
            [
                "testFixtures(\"org.waybill.fixture:waybill-fixture-tf:1.0.0\")",
                "kotlin(\"stdlib\")",
                "\"org.waybill.fixture:waybill-fixture-x:\" + v",
                "someLib",
                "not-a-coordinate",
                "\"org.waybill.fixture:waybill-fixture-split:1.0.0\"",
            ]
        );
    }

    #[test]
    fn extracts_string_literal_gav() {
        let entries = extract_deps(
            r#"dependencies {
    implementation("com.squareup.okhttp3:okhttp:4.12.0")
}"#,
        );
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].config, "implementation");
        match &entries[0].raw {
            KotlinDepRaw::Gav { group, name, version } => {
                assert_eq!(group, "com.squareup.okhttp3");
                assert_eq!(name, "okhttp");
                assert_eq!(version, "4.12.0");
            }
            _ => panic!("expected Gav"),
        }
    }

    #[test]
    fn extracts_catalog_alias() {
        let entries = extract_deps(
            r#"dependencies {
    implementation(libs.okhttp)
    api(libs.ktor.client.cio)
}"#,
        );
        assert_eq!(entries.len(), 2);
        match &entries[0].raw {
            KotlinDepRaw::CatalogAlias { alias } => assert_eq!(alias, "okhttp"),
            _ => panic!("expected CatalogAlias"),
        }
        match &entries[1].raw {
            KotlinDepRaw::CatalogAlias { alias } => assert_eq!(alias, "ktor.client.cio"),
            _ => panic!("expected CatalogAlias"),
        }
    }

    #[test]
    fn extracts_named_args() {
        let entries = extract_deps(
            r#"dependencies {
    implementation(group = "g", name = "n", version = "1.0.0")
}"#,
        );
        assert_eq!(entries.len(), 1);
        match &entries[0].raw {
            KotlinDepRaw::Gav { group, name, version } => {
                assert_eq!(group, "g");
                assert_eq!(name, "n");
                assert_eq!(version, "1.0.0");
            }
            _ => panic!("expected Gav"),
        }
    }

    #[test]
    fn assigns_kmp_source_set_for_nested_block() {
        let entries = extract_deps(
            r#"kotlin {
    sourceSets {
        commonMain {
            dependencies {
                implementation("io.example:lib:1.0.0")
            }
        }
        jvmMain {
            dependencies {
                implementation("io.example:jvm-only:2.0.0")
            }
        }
    }
}"#,
        );
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].source_set.as_deref(), Some("commonMain"));
        assert_eq!(entries[1].source_set.as_deref(), Some("jvmMain"));
    }

    #[test]
    fn top_level_dependencies_block_has_no_source_set() {
        let entries = extract_deps(
            r#"dependencies {
    implementation("io.example:lib:1.0.0")
}"#,
        );
        assert_eq!(entries.len(), 1);
        assert!(entries[0].source_set.is_none());
    }

    #[test]
    fn config_to_lifecycle_scope_maps_all_families() {
        assert!(config_to_lifecycle_scope("implementation").is_none());
        assert!(config_to_lifecycle_scope("api").is_none());
        // Spec 1983 (FR-005): compiled against, not on the runtime classpath.
        assert_eq!(config_to_lifecycle_scope("compileOnly"), Some(LifecycleScope::Optional));
        assert_eq!(
            config_to_lifecycle_scope("testImplementation"),
            Some(LifecycleScope::Test)
        );
        assert_eq!(
            config_to_lifecycle_scope("androidTestImplementation"),
            Some(LifecycleScope::Test)
        );
        assert_eq!(
            config_to_lifecycle_scope("debugImplementation"),
            Some(LifecycleScope::Development)
        );
        assert_eq!(
            config_to_lifecycle_scope("kapt"),
            Some(LifecycleScope::Build)
        );
        assert_eq!(
            config_to_lifecycle_scope("ksp"),
            Some(LifecycleScope::Build)
        );
    }

    #[test]
    fn m236_kotlin_dsl_buildscript_design_tier_carries_unresolved_reason() {
        // Milestone 236 (C151): every buildscript-derived component
        // carries the reason string.
        let entries = extract_deps(
            r#"dependencies {
    implementation("com.example.waybillfixture:kts-dep:1.0.0")
}"#,
        );
        let mut tracker = KmpSourceSetTracker::default();
        let out = resolve_and_emit(
            entries,
            None,
            std::path::Path::new("/tmp/build.gradle.kts"),
            &mut tracker,
        );
        assert!(!out.is_empty(), "expected ≥1 kotlin_dsl component");
        for e in &out {
            assert_eq!(e.sbom_tier, Some(waybill_common::types::vocab::SbomTier::Design));
            let reason = e
                .extra_annotations
                .get("waybill:unresolved-reason")
                .unwrap_or_else(|| panic!("C151 annotation present on {}", e.name));
            assert_eq!(
                reason.as_str().unwrap(),
                "Kotlin DSL buildscript declaration; --include-declared-deps enables emission",
            );
        }
    }
}
