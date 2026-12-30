//! pnpm-lock.yaml parser.
//!
//! Handles v6/v7 (single `packages:` section with inline
//! `dependencies` / `peerDependencies` / `optionalDependencies`)
//! AND v9 (`packages:` for identity + `snapshots:` for edges).
//! Milestone 157 (2026-07-03) added `snapshots:` support after the
//! team reported argo-cd's pnpm v9 lockfile emitting 1329 components
//! but only 110 dep-graph edges. Q1 clarification 2026-07-03 also
//! brought pnpm to parity with `package_lock.rs`'s milestone-147
//! behavior (walks all three non-dev dep sub-mappings — see
//! `PNPM_DEP_SECTIONS` const).

use std::collections::{HashMap, HashSet};
use std::path::Path;

use waybill_catalog::entry::PackageDbEntry;
use super::NpmIntegrity;

/// Milestone 157: pnpm dep-section names walked by both the snapshots
/// pre-scan (v9) AND the packages-inline path (v6/v7). Kept in one
/// place so the SC-011 pnpm/npm parity assertion has a stable code
/// anchor and so a future dep-section addition is a single edit.
///
/// Package edges use these sections. v6/v7 encode development status
/// in per-package `dev: true`; v9 instead declares development roots
/// under `importers.<path>.devDependencies` (see `v9_importer_scopes`).
const PNPM_DEP_SECTIONS: &[&str] = &["dependencies", "peerDependencies", "optionalDependencies"];

/// Milestone 157: walk the three dep sub-mappings inside a single
/// packages-entry table (v6/v7 inline path). Returns the sorted-
/// deduped union of the sub-mappings' KEYS (dep NAMES only — the
/// scan_fs dep-graph resolver at `scan_fs/mod.rs:700` keys
/// `name_to_purl` by `(ecosystem, name)`, matching every other npm
/// sub-reader's convention). Peer-dep suffixes on the KEY column
/// are irrelevant (dep-name column is a plain package name); we
/// only strip suffixes to filter out non-registry values in the
/// VERSION column (git URLs, tarballs, file paths) via
/// `parse_pnpm_key` on a synthesized `"<name>@<value>"` string.
fn collect_pnpm_dep_names(
    entry_tbl: &serde_yaml::Mapping,
    aliases: &mut Vec<super::alias_mapping::AliasResolution>,
    source_path: &str,
    // Milestone 164 (T003, implements m164 FR-001): when true, push
    // `"<name> <version>"` disambiguation form into `deps` so the
    // downstream `name_to_purl` lookup at `scan_fs/mod.rs:519-525`
    // (extended for npm per issue #262 + m087 cargo precedent) can
    // pick the correct version when multiple emitted `pkg:npm/<name>@*`
    // components exist. When false, preserve pre-164 bare-name
    // emission — used at the v6/v7 inline call site to satisfy m164
    // User Story 2 byte-identity guard.
    emit_versioned: bool,
    versioned_counter: Option<&mut usize>,
    warn_counter: Option<&mut usize>,
) -> Vec<String> {
    let mut deps: Vec<String> = Vec::new();
    let mut versioned_local: usize = 0;
    let mut warn_local: usize = 0;
    for section in PNPM_DEP_SECTIONS {
        let Some(sub) = entry_tbl
            .get(serde_yaml::Value::String((*section).to_string()))
            .and_then(|v| v.as_mapping())
        else {
            continue;
        };
        for (dep_key, dep_value) in sub {
            let Some(dep_name) = dep_key.as_str() else {
                continue;
            };
            let Some(dep_ver_raw) = dep_value.as_str() else {
                continue;
            };
            // Milestone 159: detect pnpm alias syntax on the VALUE
            // string. When the value's canonical name differs from
            // the local dep-key, emit an AliasResolution and use the
            // ALIASED name as the edge target (FR-003 + FR-005).
            if let Some(alias) =
                super::alias_mapping::detect_pnpm_alias(dep_name, dep_ver_raw, source_path)
            {
                // Milestone 164: when emit_versioned, carry the aliased
                // version through for the downstream `rewrite_dep_names`
                // pass to preserve on substitution (m164 FR-003 + R7).
                if emit_versioned && !alias.aliased_version.is_empty() {
                    deps.push(format!("{} {}", alias.aliased_name, alias.aliased_version));
                    versioned_local += 1;
                } else {
                    deps.push(alias.aliased_name.clone());
                }
                aliases.push(alias);
                continue;
            }
            // Spec 1992 (FR-011): `link:<path>` is a workspace project; its
            // bare name resolves to that project's main module. Written as
            // `<name> link:<path>`, it matched no component (C115).
            if dep_ver_raw.starts_with("link:") {
                deps.push(dep_name.to_string());
                continue;
            }
            // Non-alias path (or self-referential value). Validate the
            // VALUE is a registry-source string via parse_pnpm_key
            // round-trip; drop non-registry sources.
            let dep_pair_raw = format!("{dep_name}@{dep_ver_raw}");
            let stripped = dep_pair_raw
                .strip_prefix('/')
                .unwrap_or(&dep_pair_raw);
            let Some((canon_name, canon_ver)) = parse_pnpm_key(stripped) else {
                tracing::debug!(target: "waybill::scan_fs::package_db::npm::pnpm_lock", dep = %dep_pair_raw, "pnpm-lock: skipping non-registry dep value");
                continue;
            };
            // Milestone 164 (T003, FR-001 + FR-008): thread the version
            // through when the caller wants disambiguation.
            if emit_versioned {
                if canon_ver.is_empty() {
                    tracing::warn!(
                        target: "waybill::scan_fs::package_db::npm::pnpm_lock",
                        key = %stripped,
                        "pnpm-lock v9: peer-dep-suffixed key parsed to empty version; falling back to bare-name form"
                    );
                    warn_local += 1;
                    deps.push(canon_name);
                } else {
                    versioned_local += 1;
                    deps.push(format!("{canon_name} {canon_ver}"));
                }
            } else {
                deps.push(canon_name);
            }
        }
    }
    deps.sort();
    deps.dedup();
    if let Some(c) = versioned_counter {
        *c += versioned_local;
    }
    if let Some(c) = warn_counter {
        *c += warn_local;
    }
    deps
}

/// Milestone 157: pre-scan the top-level `snapshots:` section
/// (introduced in pnpm-lock.yaml v9) into a lookup table keyed by
/// canonical `name@version` (peer-dep suffix stripped via
/// `parse_pnpm_key`). Values are the sorted-deduped union of the
/// three sub-mappings' keys, each normalized to canonical form.
///
/// Returns empty HashMap when the top-level `snapshots:` key is
/// missing or not a mapping (v6/v7 lockfiles, or anomalous v9
/// lockfiles).
/// Milestone 1272 (T014, FR-001) — per-identity optional flag lifted
/// out of the v9 `snapshots:` section.
///
/// Why this exists: the v9 `packages:` entry carries NO `optional:` key.
/// Measured on pnpm 12.16.1 — see `specs/1272-npm-optional-scope/
/// measurements/findings.md`, Probe A. pnpm moved the marker to
/// `snapshots:` between v7 and v9, and the classifier below was still
/// reading the `packages:` entry, so the optional branch could never
/// fire for a v9 lockfile.
///
/// The value is AND-folded across peer contexts. One canonical identity
/// can appear under several snapshot keys that differ only by their
/// peer-context suffix — `debug@4.3.4(supports-color@9.4.0)` and a bare
/// `debug@4.3.4` resolve to the same emitted component. FR-006 says any
/// non-optional path cancels optionality, so the identity is optional
/// only when EVERY context says so. A last-write-wins insert would make
/// the answer depend on YAML ordering.
type SnapshotOptionalFlags = HashMap<String, bool>;

fn build_snapshots_lookup(
    root: &serde_yaml::Value,
    aliases: &mut Vec<super::alias_mapping::AliasResolution>,
    source_path: &str,
    // Milestone 164 (T004): threaded from `parse_pnpm_lock` for
    // the FR-009 info-log summary.
    versioned_counter: &mut usize,
    warn_counter: &mut usize,
    // Milestone 1272 (T014): out-param rather than a changed return
    // type, deliberately. `v9_importer_scopes` consumes this function's
    // return value for the DEVELOPMENT axis, and FR-010 requires that
    // axis stay byte-identical — so the development path's types are
    // left untouched and the optional axis rides alongside.
    optional_flags: &mut SnapshotOptionalFlags,
) -> HashMap<String, Vec<String>> {
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    let Some(snapshots) = root.get("snapshots").and_then(|v| v.as_mapping()) else {
        return out;
    };
    for (key, entry) in snapshots {
        let Some(key_str) = key.as_str() else {
            continue;
        };
        let stripped = key_str.strip_prefix('/').unwrap_or(key_str);
        let Some((name, version)) = parse_pnpm_key(stripped) else {
            tracing::debug!(target: "waybill::scan_fs::package_db::npm::pnpm_lock", snapshot_key = %key_str, "pnpm-lock: skipping non-registry snapshot key");
            continue;
        };
        let canonical = format!("{name}@{version}");
        let Some(tbl) = entry.as_mapping() else {
            continue;
        };
        // Milestone 164 (T004, FR-001): v9 snapshots are the load-bearing
        // multi-version site — emit disambiguation form.
        let deps = collect_pnpm_dep_names(
            tbl,
            aliases,
            source_path,
            /* emit_versioned = */ true,
            Some(versioned_counter),
            Some(warn_counter),
        );
        // Milestone 1272 (T014, FR-001 + FR-006): AND-fold the optional
        // flag across every peer context of this identity.
        let entry_optional = tbl
            .get(serde_yaml::Value::String("optional".to_string()))
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let folded = optional_flags.entry(canonical.clone()).or_insert(true);
        *folded = *folded && entry_optional;

        // Peer contexts share one emitted identity. Keep every context's
        // edges, including those needed to establish runtime reachability.
        out.entry(canonical).or_default().extend(deps);
    }
    for deps in out.values_mut() {
        deps.sort();
        deps.dedup();
    }
    out
}

/// Milestone 1272 (T015, FR-009) — names some package declares as an
/// OPTIONAL PEER, read from the v9 `packages:` entries.
///
/// Measured, and not what this reader assumed. A real pnpm v9 lockfile
/// contains no `peer:` key anywhere — the classifier's `is_peer` input
/// read `tbl.get("peer")`, which for v9 is always absent, so the
/// peer-precedence guard could never fire. v9 expresses peer-optionality
/// as `peerDependenciesMeta.<name>.optional: true` on the DECLARING
/// PARENT's entry, with the peer context appearing as a suffix on the
/// snapshot key.
///
/// That did not matter while the optional branch was also dead. It
/// matters the moment it is not: without this, an optional peer would be
/// classified Optional and m178's `PROVIDED_DEPENDENCY_OF` would lose a
/// precedence FR-009 requires be preserved.
///
/// Keyed by bare name because `peerDependenciesMeta` is keyed by name.
/// See `measurements/findings.md` Probe D for the four shapes measured.
fn v9_peer_optional_names(packages: &serde_yaml::Mapping) -> HashSet<String> {
    let mut out = HashSet::new();
    for entry in packages.values() {
        let Some(meta) = entry
            .get("peerDependenciesMeta")
            .and_then(|v| v.as_mapping())
        else {
            continue;
        };
        for (name, flags) in meta {
            let Some(name) = name.as_str() else { continue };
            if flags
                .get("optional")
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
            {
                out.insert(name.to_string());
            }
        }
    }
    out
}

// -----------------------------------------------------------------------
// Importer-scope helper: normalize declarations and protect runtime closure.
// -----------------------------------------------------------------------

struct V9ImporterScopes {
    development: HashSet<String>,
    protected: HashSet<String>,
}

/// A dev declaration is insufficient when another importer or a runtime
/// subtree needs the same locked identity. Preserve that runtime evidence
/// even when its manifest cannot seed the global propagation pass.
fn v9_importer_scopes(
    root: &serde_yaml::Value,
    snapshots: &HashMap<String, Vec<String>>,
    source_path: &str,
) -> Option<V9ImporterScopes> {
    let importers = root.get("importers")?.as_mapping()?;
    let packages = root.get("packages")?.as_mapping()?;
    let mut dev = HashSet::new();
    let mut protected = HashSet::new();
    for importer in importers.values() {
        for section in ["dependencies", "optionalDependencies", "devDependencies"] {
            let Some(declarations) = importer.get(section).and_then(|v| v.as_mapping()) else {
                continue;
            };
            for (name, resolution) in declarations {
                let Some(name) = name.as_str() else { continue };
                let Some(version) = resolution.get("version").and_then(|v| v.as_str()) else {
                    continue;
                };
                let identity = if let Some(alias) =
                    super::alias_mapping::detect_pnpm_alias(name, version, source_path)
                {
                    format!("{}@{}", alias.aliased_name, alias.aliased_version)
                } else {
                    let Some((name, version)) = parse_pnpm_key(&format!("{name}@{version}")) else {
                        continue;
                    };
                    format!("{name}@{version}")
                };
                // link:/workspace:/file: references must not invent a
                // registry identity. All workspace importers are visited.
                if !packages.contains_key(serde_yaml::Value::String(identity.clone())) {
                    continue;
                }
                if section == "devDependencies" {
                    dev.insert(identity);
                } else {
                    protected.insert(identity);
                }
            }
        }
    }
    if dev.is_empty() && protected.is_empty() {
        return None;
    }
    let closure = |mut seen: HashSet<String>| {
        let mut pending: Vec<String> = seen.iter().cloned().collect();
        while let Some(identity) = pending.pop() {
            for dependency in snapshots.get(&identity).into_iter().flatten() {
                // Snapshot edges already carry resolved aliases and versions.
                if let Some((name, version)) = dependency.rsplit_once(' ') {
                    let identity = format!("{name}@{version}");
                    if seen.insert(identity.clone()) {
                        pending.push(identity);
                    }
                }
            }
        }
        seen
    };
    let protected = closure(protected);
    dev.retain(|identity| !protected.contains(identity));
    Some(V9ImporterScopes {
        development: dev,
        protected,
    })
}

// -----------------------------------------------------------------------
// End of importer-scope helper. Lockfile parsing and emission follow.
// -----------------------------------------------------------------------

pub(super) fn read_pnpm_lock(rootfs: &Path) -> Option<Vec<PackageDbEntry>> {
    let path = rootfs.join("pnpm-lock.yaml");
    let text = std::fs::read_to_string(&path).ok()?;
    let source_path = path.to_string_lossy().into_owned();
    let parsed = project_lockfile_document(&text, &source_path)?;
    let out = parse_pnpm_lock(&parsed, &source_path);
    if out.is_empty() { None } else { Some(out) }
}

/// The importer keys of pnpm's package-manager document, which records
/// pnpm itself rather than the project (#1582).
const PACKAGE_MANAGER_IMPORTER_KEYS: &[&str] = &["configDependencies", "packageManagerDependencies"];

/// #1582: the project's lockfile document from a `pnpm-lock.yaml` stream.
///
/// pnpm 12 (observed at 12.18.0) writes the file as a multi-document YAML
/// stream. The first document records pnpm itself: an importer holding
/// only `configDependencies` and `packageManagerDependencies`, and its own
/// `packages` and `snapshots` (`@pnpm/exe.*`). The project's lockfile comes
/// after the second `---`. `serde_yaml::from_str` rejects a stream with more
/// than one document, and the error was swallowed, so every npm dependency
/// fell back to a versionless `package.json` component with nothing logged.
///
/// Every document is parsed, and the package-manager document is set aside
/// by its importer shape. It cannot be told apart by `packages`, which both
/// documents have. A file that does not parse, or holds no project document,
/// is reported, because an existing lockfile that yields nothing reads
/// exactly like a project with no lockfile.
fn project_lockfile_document(text: &str, source_path: &str) -> Option<serde_yaml::Value> {
    use serde::Deserialize;
    let mut project: Vec<serde_yaml::Value> = Vec::new();
    let mut package_manager = 0usize;
    for document in serde_yaml::Deserializer::from_str(text) {
        let value = match serde_yaml::Value::deserialize(document) {
            Ok(v) => v,
            Err(error) => {
                // Spec 2005 (#2156): the document says so.
                waybill_catalog::catalog::losses::unreadable(waybill_catalog::walk_registry::ReaderId::NPM, std::path::Path::new(source_path));
                tracing::warn!(
                    target: "waybill::scan_fs::package_db::npm::pnpm_lock",
                    path = %source_path,
                    %error,
                    "pnpm: pnpm-lock.yaml could not be parsed; no version is read from it",
                );
                return None;
            }
        };
        if value.is_null() {
            continue;
        }
        if is_package_manager_document(&value) {
            package_manager += 1;
        } else {
            project.push(value);
        }
    }
    if project.len() > 1 {
        tracing::warn!(
            target: "waybill::scan_fs::package_db::npm::pnpm_lock",
            path = %source_path,
            documents = project.len(),
            "pnpm: pnpm-lock.yaml holds several project documents; reading the first",
        );
    }
    let first = project.into_iter().next();
    if first.is_none() {
        tracing::warn!(
            target: "waybill::scan_fs::package_db::npm::pnpm_lock",
            path = %source_path,
            package_manager_documents = package_manager,
            "pnpm: pnpm-lock.yaml holds no project lockfile document; no version is read from it",
        );
    }
    first
}

/// True for pnpm's package-manager document: it has importers, and every
/// importer holds nothing but `configDependencies` and
/// `packageManagerDependencies`. A project importer with no dependencies
/// at all (`.: {}`) is not one.
fn is_package_manager_document(doc: &serde_yaml::Value) -> bool {
    let Some(importers) = doc.get("importers").and_then(serde_yaml::Value::as_mapping) else {
        return false;
    };
    !importers.is_empty()
        && importers.values().all(|importer| {
            importer.as_mapping().is_some_and(|m| {
                !m.is_empty()
                    && m.keys().all(|k| k.as_str().is_some_and(|k| PACKAGE_MANAGER_IMPORTER_KEYS.contains(&k)))
            })
        })
}

/// Parse a deserialised `pnpm-lock.yaml` document. Handles v6/v7/v9
/// dialects per research.md R5. Milestone 157: v9's `snapshots:`
/// section is now the authoritative source for per-package dep-graph
/// edges (v6/v7 continued to use inline `packages:` entries). Both
/// paths now walk the union of the three non-dev sub-mappings
/// (`dependencies`, `peerDependencies`, `optionalDependencies`) per
/// Q1 clarification 2026-07-03, matching milestone-147 npm parity.
pub fn parse_pnpm_lock(
    root: &serde_yaml::Value,
    source_path: &str,
) -> Vec<PackageDbEntry> {
    let mut out = Vec::new();
    let mut fell_back_count: usize = 0;
    // Milestone 164 (T006, FR-009): tally counters threaded through
    // `build_snapshots_lookup` and surfaced in the `pnpm-lock parsed`
    // info-log summary at the end of this function.
    let mut multi_version_disambiguated_count: usize = 0;
    let mut malformed_key_warn_count: usize = 0;

    // Milestone 157: lockfileVersion detection for FR-007 / FR-008
    // diagnostic gating. Field may be quoted string ('9.0') or
    // unquoted number (6.0); accept both.
    let lock_version: String = root
        .get("lockfileVersion")
        .and_then(|v| {
            v.as_str()
                .map(|s| s.to_string())
                .or_else(|| v.as_f64().map(|n| n.to_string()))
        })
        .unwrap_or_default();
    let is_v9_or_later: bool = lock_version
        .split('.')
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .map(|major| major >= 9)
        .unwrap_or(false);

    // Milestone 1272 (T005, FR-011a) — the optional axis was measured
    // against v9. A newer major may have moved the marker again, exactly
    // as v7 -> v9 did, so say so rather than letting an unfindable
    // marker read as "not optional".
    if let Some(major) = lock_version
        .split('.')
        .next()
        .and_then(|s| s.parse::<u32>().ok())
    {
        if major > super::KNOWN_PNPM_LOCKFILE_MAJOR {
            super::warn_unrecognized_lockfile_version(
                "pnpm-lock.yaml",
                &lock_version,
                &super::KNOWN_PNPM_LOCKFILE_MAJOR.to_string(),
                source_path,
            );
        }
    }

    // Milestone 159 accumulator: alias-detection outputs from both
    // the snapshots first-pass AND the v6/v7 inline second-pass are
    // collected here for later edge-rewrite + annotation emission.
    let mut aliases: Vec<super::alias_mapping::AliasResolution> = Vec::new();

    // Milestone 157: pre-scan the v9 `snapshots:` section into a
    // lookup keyed by canonical name@version. Empty HashMap on
    // v6/v7 (no snapshots section) — the inline packages path
    // takes precedence via collect_pnpm_dep_names.
    let mut snapshot_optional_flags: SnapshotOptionalFlags = HashMap::new();
    let snapshots_lookup = build_snapshots_lookup(
        root,
        &mut aliases,
        source_path,
        &mut multi_version_disambiguated_count,
        &mut malformed_key_warn_count,
        &mut snapshot_optional_flags,
    );
    let importer_scopes = if is_v9_or_later {
        v9_importer_scopes(root, &snapshots_lookup, source_path)
    } else {
        None
    };

    // v6/v7 put per-package info under `packages:` keyed by
    // "/<name>@<version>" (or "/@scope/name@version"). v9 removes
    // the leading slash and moves dep edges to `snapshots:`; the
    // packages: side becomes identity + integrity metadata.
    let Some(packages) = root.get("packages").and_then(|v| v.as_mapping()) else {
        return out;
    };

    // Milestone 1272 (T015, FR-009): v9's peer-optional marker lives on
    // the declaring parent, not on the peer's own entry.
    let v9_peer_optional: HashSet<String> = if is_v9_or_later {
        v9_peer_optional_names(packages)
    } else {
        HashSet::new()
    };

    let mut keys: Vec<String> = packages
        .keys()
        .filter_map(|k| k.as_str().map(|s| s.to_string()))
        .collect();
    keys.sort();

    for key in keys {
        let Some(entry) = packages.get(serde_yaml::Value::String(key.clone())) else {
            continue;
        };
        let Some(tbl) = entry.as_mapping() else {
            continue;
        };

        // v6/v7 key form: "/foo@1.0.0" or "/@scope/name@1.0.0"
        // v9 key form: "foo@1.0.0" (no leading slash)
        let stripped = key.strip_prefix('/').unwrap_or(&key);
        let (name, version) = parse_pnpm_key(stripped).unwrap_or_default();
        if name.is_empty() || version.is_empty() {
            continue;
        }

        let is_dev = match &importer_scopes {
            Some(scopes) => scopes.development.contains(&format!("{name}@{version}")),
            None => tbl
                .get(serde_yaml::Value::String("dev".to_string()))
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
        };
        // Milestone 1272 (T015, FR-001 + FR-002) — the optional marker
        // is in a DIFFERENT SECTION per dialect, and reading the wrong
        // one is the whole defect this milestone fixes.
        //
        //   v9+   `snapshots.<id>.optional`  (AND-folded over peer
        //         contexts by `build_snapshots_lookup`). The v9
        //         `packages:` entry carries no `optional` key at all,
        //         so the pre-1272 read below always yielded `false`
        //         and the Optional branch was unreachable.
        //   v6/v7 the `packages:` entry, which is where those dialects
        //         genuinely put it. Frozen by FR-002.
        //
        // pnpm publishes this flag already closed AND already cancelled:
        // Probe C measured that a package reachable by both an optional
        // and a non-optional path carries no `optional` key, and that a
        // package reachable only through optional edges carries it even
        // when nothing declares it. So FR-006 and FR-007a need no
        // traversal here — reading the right field satisfies both.
        let is_optional = if is_v9_or_later {
            snapshot_optional_flags
                .get(&format!("{name}@{version}"))
                .copied()
                .unwrap_or(false)
        } else {
            tbl.get(serde_yaml::Value::String("optional".to_string()))
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
        };
        // Milestone 1272 (T015, FR-009) — peer-precedence guard input,
        // also dialect-dependent. v6/v7 set `peer: true` on the entry;
        // v9 has no such key and names optional peers from the parent's
        // `peerDependenciesMeta` instead. Combined with the optional
        // marker the package is peer-optional, and m178's
        // PROVIDED_DEPENDENCY_OF wins over m180's
        // OPTIONAL_DEPENDENCY_OF, so the classifier short-circuits.
        let is_peer = if is_v9_or_later {
            v9_peer_optional.contains(&name)
        } else {
            tbl.get(serde_yaml::Value::String("peer".to_string()))
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
        };

        // Spec 1978 (#2037): the key's version says where the entry came
        // from (a codeload URL for a git dependency, `file:` for a local
        // one); the entry's own `version` field, when present, is its
        // package version.
        let source = super::source::classify(&version);
        let lock_version = tbl
            .get(serde_yaml::Value::String("version".to_string()))
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .unwrap_or_else(|| version.clone());
        let Some(named) = super::source::name_entry(&name, &lock_version, &source, source_path) else {
            continue;
        };
        let purl = named.purl;
        let entry_source_type = named.source_type.map(str::to_string);
        let version = named.version;

        let hashes = tbl
            .get(serde_yaml::Value::String("resolution".to_string()))
            .and_then(|res| res.as_mapping())
            .and_then(|m| m.get(serde_yaml::Value::String("integrity".to_string())))
            .and_then(|v| v.as_str())
            .and_then(NpmIntegrity::parse)
            .and_then(|i| i.to_content_hash())
            .map(|h| vec![h])
            .unwrap_or_default();

        // Milestone 157 depends construction — branched by lockfileVersion:
        // - v9 path: `packages:` entries carry ONLY identity + integrity
        //   metadata plus (for 225/1329 entries in the argo-cd testbed)
        //   a `peerDependencies:` sub-mapping whose VALUES ARE SEMVER
        //   SPECIFIERS (e.g. `^7.0.0`, `^7.4.0 || ^8.0.0-0 <8.0.0`), NOT
        //   resolved versions. Resolved dep-graph edges live EXCLUSIVELY
        //   in `snapshots:`. Reading inline `packages:` sub-mappings on
        //   v9 emits WRONG edges (the specifier's dep-NAME happens to
        //   match a real component so the graph looks plausible, but
        //   the 7-of-8 real edges from snapshots are silently dropped).
        //   Verified empirically 2026-07-03 on argo-cd/ui pre-fix:
        //   `@babel/helper-create-class-features-plugin@7.29.3` was
        //   emitting 1 edge (@babel/core, from the specifier) instead
        //   of 8 (from snapshots).
        // - v6/v7 path: `packages:` entries carry inline `dependencies:`
        //   with RESOLVED versions (matches milestone-147 npm parity).
        //   Walk the 3-section union directly.
        // - Empty on both sides = leaf semantics (FR-005).
        //
        // On v9 the snapshots_lookup HIT case (deps or empty leaf)
        // increments fell_back_count. On v6/v7 fell_back_count stays 0
        // (as expected — no fallback happened).
        let depends: Vec<String> = if is_v9_or_later {
            let canonical = format!("{name}@{version}");
            if let Some(snap_deps) = snapshots_lookup.get(&canonical) {
                fell_back_count += 1;
                snap_deps.clone()
            } else {
                Vec::new()
            }
        } else {
            // Milestone 164 (T005): v6/v7 inline path preserves pre-164
            // bare-name emission (User Story 2 byte-identity guard).
            collect_pnpm_dep_names(
                tbl,
                &mut aliases,
                source_path,
                /* emit_versioned = */ false,
                None,
                None,
            )
        };

        // Milestone 180 T013 + T014 — three-way lifecycle classifier
        // (same shape as npm US1). Precedence:
        //   1. `dev: true`  → Development (m179 FR-015)
        //   2. `optional: true` AND NOT peer-optional → Optional (m180 US2)
        //      + emit `waybill:optional-derivation = "npm-optional-dependencies"`
        //   3. otherwise → Runtime
        // Peer-optional (`peer && optional`) short-circuits Optional
        // per FR-006 — m178's PROVIDED_DEPENDENCY_OF wins.
        use waybill_common::resolution::LifecycleScope;
        let mut m180_annotations: std::collections::BTreeMap<String, serde_json::Value> =
            std::collections::BTreeMap::new();
        let lifecycle_scope = if is_dev {
            Some(LifecycleScope::Development)
        } else if is_optional && !is_peer {
            m180_annotations.insert(
                "waybill:optional-derivation".to_string(),
                serde_json::Value::String("npm-optional-dependencies".to_string()),
            );
            Some(LifecycleScope::Optional)
        } else if importer_scopes
            .as_ref()
            .is_some_and(|scopes| scopes.protected.contains(&format!("{name}@{version}")))
        {
            // Non-dev evidence must survive a missing importer manifest.
            // Keep the legacy Runtime default for unmarked optional paths;
            // existing Optional/peer classification above takes precedence.
            Some(LifecycleScope::Runtime)
        } else if importer_scopes.is_some() {
            // Absence from the direct dev set is not runtime evidence:
            // leave transitives available to the existing scope pass.
            None
        } else {
            Some(LifecycleScope::Runtime)
        };

        out.push(PackageDbEntry {
            extra_source_paths: Vec::new(),
            depends_ecosystem: None,
            build_inclusion: None,
            purl,
            name,
            version,
            arch: None,
            source_path: source_path.to_string(),
            depends,
            maintainer: None,
            licenses: Vec::new(),
            lifecycle_scope,
            requirement_ranges: Vec::new(),
            source_type: entry_source_type,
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
            hashes,
            sbom_tier: Some(waybill_common::types::vocab::SbomTier::Source),
            shade_relocation: None,
            extra_annotations: m180_annotations,
            binary_role: None,
        });
    }

    // Milestone 159 post-processing (issue #493):
    //
    //   1. Build alias_map for edge rewriting (FR-005) — key = local-
    //      name, value = AliasedIdentity{aliased_name, aliased_version}.
    //   2. Build reverse-map for annotation emission (FR-006) — key =
    //      `<aliased_name>@<aliased_version>` canonical, value = sorted
    //      unique Vec<local_name> of every alias that reached that
    //      canonical (FR-012 multi-alias case).
    //   3. Rewrite each PackageDbEntry.depends via `rewrite_dep_names`.
    //   4. For each PackageDbEntry whose canonical matches the reverse-
    //      map, insert `waybill:pnpm-alias = <local-name>` into
    //      extra_annotations. Multi-alias emits Value::Array;
    //      single-alias emits Value::String.
    let mut alias_map: super::alias_mapping::AliasMap =
        std::collections::HashMap::new();
    let mut reverse_map: std::collections::HashMap<String, Vec<String>> =
        std::collections::HashMap::new();
    for a in &aliases {
        alias_map.entry(a.local_name.clone()).or_insert_with(|| {
            super::alias_mapping::AliasedIdentity {
                aliased_name: a.aliased_name.clone(),
                aliased_version: a.aliased_version.clone(),
            }
        });
        let key = format!("{}@{}", a.aliased_name, a.aliased_version);
        let locals = reverse_map.entry(key).or_default();
        if !locals.contains(&a.local_name) {
            locals.push(a.local_name.clone());
        }
    }
    // Sort each reverse-map value for deterministic annotation order.
    for locals in reverse_map.values_mut() {
        locals.sort();
    }
    // Rewrite edges + attach annotations.
    let alias_count = aliases.len();
    if alias_count > 0 {
        for entry in out.iter_mut() {
            entry.depends =
                super::alias_mapping::rewrite_dep_names(&entry.depends, &alias_map);
            let canonical = format!("{}@{}", entry.name, entry.version);
            if let Some(locals) = reverse_map.get(&canonical) {
                let value = if locals.len() == 1 {
                    serde_json::Value::String(locals[0].clone())
                } else {
                    serde_json::Value::Array(
                        locals
                            .iter()
                            .map(|s| serde_json::Value::String(s.clone()))
                            .collect(),
                    )
                };
                entry
                    .extra_annotations
                    .insert("waybill:pnpm-alias".to_string(), value);
            }
        }
        // Milestone 159 FR-011 info log — emit ONLY when at least one
        // alias was resolved. On no-alias lockfiles, the log line is
        // suppressed to preserve pre-159 byte-identity on unrelated
        // fixtures.
        tracing::info!(
            target: "waybill::scan_fs::package_db::npm::pnpm_lock",
            lockfile_path = %source_path,
            alias_count = alias_count,
            alias_ecosystem = "pnpm",
            "npm-alias resolution completed"
        );
    }

    // Milestone 157 FR-007 info-level diagnostic. Grep-friendly for
    // CI-log analysis. On v6/v7 lockfiles, fell_back_to_snapshots
    // will be 0 (inline path always populated); on well-formed v9
    // lockfiles, it approaches packages_count.
    tracing::info!(
        target: "waybill::scan_fs::package_db::npm::pnpm_lock",
        lockfile = %source_path,
        lockfile_version = %lock_version,
        packages_count = packages.len(),
        snapshots_count = snapshots_lookup.len(),
        fell_back_to_snapshots = fell_back_count,
        // Milestone 164 (T006, FR-009): two new fields extending the
        // existing summary line. Backward-compat for regex consumers.
        multi_version_disambiguated_count = multi_version_disambiguated_count,
        malformed_key_warn_count = malformed_key_warn_count,
        "pnpm-lock parsed"
    );

    // Milestone 157 FR-008 warn-level diagnostic — anomalous v9
    // lockfile shape. Fires when the operator's lockfile claims
    // v9 but has no snapshots section (pnpm's own tools would
    // refuse to install from it, but waybill's fail-open posture
    // emits the identity-only graph with a diagnostic).
    if is_v9_or_later && snapshots_lookup.is_empty() {
        tracing::warn!(
            target: "waybill::scan_fs::package_db::npm::pnpm_lock",
            lockfile = %source_path,
            lockfile_version = %lock_version,
            "pnpm-lock v9 with no snapshots section — dep-graph will be empty for all non-root components. Check lockfile validity."
        );
    }

    out
}

/// Parse a pnpm package key — `<name>@<version>` or
/// `@<scope>/<name>@<version>` — into (name, version). The last `@`
/// is the version separator; everything before it is the name.
fn parse_pnpm_key(key: &str) -> Option<(String, String)> {
    // Strip any parenthesised peer-dep suffix (e.g. "(react@18.0.0)").
    let key = key.split('(').next().unwrap_or(key);
    // Find the LAST '@' that's after position 0 (position 0 is the
    // scope prefix for @scope/name).
    let search_start = if key.starts_with('@') { 1 } else { 0 };
    let at_idx = key[search_start..].rfind('@').map(|i| i + search_start)?;
    let name = key[..at_idx].to_string();
    let version = key[at_idx + 1..].to_string();
    if name.is_empty() || version.is_empty() {
        return None;
    }
    Some((name, version))
}

// -----------------------------------------------------------------------
// Tier B: flat node_modules walk
// -----------------------------------------------------------------------

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    #[test]
    fn pnpm_v9_importer_generated_fixture_seeds_direct_dev_only() {
        let root: serde_yaml::Value = serde_yaml::from_str(include_str!(
            "../../../waybill-cli/tests/fixtures/pnpm_v9_scope/pnpm-lock.yaml"
        ))
        .unwrap();
        let entries = parse_pnpm_lock(&root, "/pnpm-lock.yaml");
        use waybill_common::resolution::LifecycleScope;
        assert_eq!(
            entry_by_name(&entries, "wrap-ansi")
                .unwrap()
                .lifecycle_scope,
            Some(LifecycleScope::Development)
        );
        assert_eq!(
            entry_by_name(&entries, "ansi-styles")
                .unwrap()
                .lifecycle_scope,
            None,
            "the existing propagation pass must classify the dev transitive"
        );
        assert_eq!(
            entry_by_name(&entries, "string-width")
                .unwrap()
                .lifecycle_scope,
            Some(LifecycleScope::Runtime),
            "shared runtime reachability must remain eligible for immunity"
        );
    }

    #[test]
    fn pnpm_v9_importer_runtime_transitive_and_other_importer_win_per_version() {
        let root: serde_yaml::Value = serde_yaml::from_str(
            r#"
lockfileVersion: '9.0'
importers:
  .:
    dependencies:
      waybill-fixture-prod: {version: 1.0.0}
    devDependencies:
      waybill-fixture-shared: {version: 1.0.0}
      waybill-fixture-dual: {version: 2.0.0}
      waybill-fixture-cross: {version: 1.0.0}
  packages/app:
    dependencies:
      waybill-fixture-dual: {version: 1.0.0}
      waybill-fixture-cross: {version: 1.0.0}
packages:
  waybill-fixture-prod@1.0.0: {}
  waybill-fixture-shared@1.0.0: {}
  waybill-fixture-dual@1.0.0: {}
  waybill-fixture-dual@2.0.0: {}
  waybill-fixture-cross@1.0.0: {}
snapshots:
  waybill-fixture-prod@1.0.0:
    dependencies:
      waybill-fixture-shared: 1.0.0
  waybill-fixture-shared@1.0.0: {}
  waybill-fixture-dual@1.0.0: {}
  waybill-fixture-dual@2.0.0: {}
  waybill-fixture-cross@1.0.0: {}
"#,
        )
        .unwrap();
        let entries = parse_pnpm_lock(&root, "/pnpm-lock.yaml");
        let development: Vec<_> = entries
            .iter()
            .filter(|entry| {
                entry.lifecycle_scope
                    == Some(waybill_common::resolution::LifecycleScope::Development)
            })
            .map(|entry| entry.purl.as_str())
            .collect();
        assert_eq!(development, ["pkg:npm/waybill-fixture-dual@2.0.0"]);
    }

    #[test]
    fn pnpm_v9_importer_aliases_and_all_peer_contexts_protect_runtime() {
        let root: serde_yaml::Value = serde_yaml::from_str(
            r#"
lockfileVersion: '9.0'
importers:
  .:
    dependencies:
      waybill-fixture-prod: {version: '1.0.0(peer@1.0.0)'}
    devDependencies:
      alias-shared: {version: '@scope/waybill-fixture-shared@1.0.0(peer@1.0.0)'}
      alias-dev: {version: '@scope/waybill-fixture-dev@2.0.0(peer@1.0.0)'}
      waybill-fixture-optional: {version: 1.0.0}
    optionalDependencies:
      waybill-fixture-optional: {version: 1.0.0}
packages:
  waybill-fixture-prod@1.0.0: {}
  '@scope/waybill-fixture-shared@1.0.0': {}
  '@scope/waybill-fixture-dev@2.0.0': {}
  # Milestone 1272: the marker moved to the snapshots entry below --
  # a real v9 `packages:` entry carries no `optional` key.
  waybill-fixture-optional@1.0.0: {}
snapshots:
  waybill-fixture-prod@1.0.0(peer@1.0.0):
    dependencies:
      '@scope/waybill-fixture-shared': 1.0.0
  waybill-fixture-prod@1.0.0(peer@2.0.0): {}
  '@scope/waybill-fixture-shared@1.0.0': {}
  '@scope/waybill-fixture-dev@2.0.0': {}
  waybill-fixture-optional@1.0.0:
    optional: true
"#,
        )
        .unwrap();
        for reverse in [false, true] {
            let mut ordered = root.clone();
            if reverse {
                ordered["snapshots"] = serde_yaml::Value::Mapping(
                    root["snapshots"]
                        .as_mapping()
                        .unwrap()
                        .iter()
                        .map(|(key, value)| (key.clone(), value.clone()))
                        .collect::<Vec<_>>()
                        .into_iter()
                        .rev()
                        .collect(),
                );
            }
            let entries = parse_pnpm_lock(&ordered, "/pnpm-lock.yaml");
            use waybill_common::resolution::LifecycleScope;
            assert_eq!(
                entry_by_name(&entries, "@scope/waybill-fixture-shared")
                    .unwrap()
                    .lifecycle_scope,
                Some(LifecycleScope::Runtime)
            );
            assert_eq!(
                entry_by_name(&entries, "@scope/waybill-fixture-dev")
                    .unwrap()
                    .lifecycle_scope,
                Some(LifecycleScope::Development)
            );
            assert_eq!(
                entry_by_name(&entries, "waybill-fixture-optional")
                    .unwrap()
                    .lifecycle_scope,
                Some(LifecycleScope::Optional)
            );
            assert_eq!(
                entry_by_name(&entries, "waybill-fixture-prod")
                    .unwrap()
                    .depends,
                ["@scope/waybill-fixture-shared 1.0.0"]
            );
        }
    }

    #[test]
    fn pnpm_v9_importer_missing_evidence_keeps_legacy_runtime_default() {
        let root: serde_yaml::Value = serde_yaml::from_str(
            r#"
lockfileVersion: '9.0'
packages:
  waybill-fixture-runtime@1.0.0: {}
  waybill-fixture-dev@1.0.0: {dev: true}
snapshots:
  waybill-fixture-runtime@1.0.0: {}
  waybill-fixture-dev@1.0.0: {}
"#,
        )
        .unwrap();
        let entries = parse_pnpm_lock(&root, "/pnpm-lock.yaml");
        // Spec 1998 (#1323): the dev entry is read too.
        assert_eq!(entries.len(), 2);
        let runtime = entries.iter().find(|e| e.name == "waybill-fixture-runtime").expect("runtime");
        assert_eq!(runtime.lifecycle_scope, Some(waybill_common::resolution::LifecycleScope::Runtime));
    }

    #[test]
    fn pnpm_lock_v6_style_parses() {
        let yaml = r#"
lockfileVersion: '6.0'
packages:
  /lodash@4.17.21:
    resolution:
      integrity: sha512-MJ7MSJwS1utMxA9QyQLytNDtd+5RGnx+7fIK+4qg9hvLABzzXAIaFMqoD6YFUYaCQPkMInyGdz6TQEsE7bPdCg==
    dev: false
  /eslint@8.0.0:
    dev: true
"#;
        let parsed: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        let out = parse_pnpm_lock(&parsed, "/pnpm-lock.yaml");
        // Spec 1998 (#1323): the dev entry is read too.
        assert_eq!(out.len(), 2);
        let lodash = out.iter().find(|e| e.name == "lodash").expect("lodash");
        assert_eq!(lodash.version, "4.17.21");
    }

    #[test]
    fn pnpm_lock_scoped_package_parses() {
        let yaml = r#"
lockfileVersion: '6.0'
packages:
  /@angular/core@16.0.0:
    resolution: {}
    dev: false
"#;
        let parsed: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        let out = parse_pnpm_lock(&parsed, "/pnpm-lock.yaml");
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].name, "@angular/core");
        assert_eq!(out[0].version, "16.0.0");
        assert_eq!(out[0].purl.as_str(), "pkg:npm/%40angular/core@16.0.0");
    }

    #[test]
    fn pnpm_key_parser_handles_peer_suffix() {
        // v9 adds peer-dep suffixes: `react-dom@18.0.0(react@18.0.0)`.
        let (name, version) = parse_pnpm_key("react-dom@18.0.0(react@18.0.0)").unwrap();
        assert_eq!(name, "react-dom");
        assert_eq!(version, "18.0.0");
    }

    // ============================================================
    // Milestone 157 unit tests (SC-007 floor ≥8; 9 tests total
    // after F1 remediation added test #9 for SC-005 behavioral
    // verification). All 9 fn names begin with pnpm_v6_ / pnpm_v9_
    // / pnpm_walks_ for SC-007 grep compatibility.
    // ============================================================

    /// Helper: find first emitted entry by name.
    fn entry_by_name<'a>(entries: &'a [PackageDbEntry], name: &str) -> Option<&'a PackageDbEntry> {
        entries.iter().find(|e| e.name == name)
    }

    #[test]
    fn pnpm_v9_minimal_dependencies_only_emits_edge() {
        // Minimal v9 fixture: packages: identity + snapshots: single
        // dependencies edge. Assert the edge appears in depends[].
        let yaml = r#"
lockfileVersion: '9.0'

packages:
  foo@1.0.0:
    resolution: {integrity: sha512-aaaa}
  bar@2.0.0:
    resolution: {integrity: sha512-bbbb}

snapshots:
  foo@1.0.0:
    dependencies:
      bar: 2.0.0
  bar@2.0.0: {}
"#;
        let parsed: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        let out = parse_pnpm_lock(&parsed, "/pnpm-lock.yaml");
        let foo = entry_by_name(&out, "foo").expect("foo emitted");
        // Milestone 164 (T003): v9 depends now carry version-qualified
        // disambiguation form so the downstream `name_to_purl` lookup
        // picks the correct version when multi-version cases arise.
        assert_eq!(foo.depends, vec!["bar 2.0.0"]);
    }

    #[test]
    fn pnpm_v9_empty_snapshot_body_leaf_node() {
        // SC-004 + FR-005: snapshots entry with empty body → empty depends.
        let yaml = r#"
lockfileVersion: '9.0'

packages:
  foo@1.0.0:
    resolution: {integrity: sha512-aaaa}

snapshots:
  foo@1.0.0: {}
"#;
        let parsed: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        let out = parse_pnpm_lock(&parsed, "/pnpm-lock.yaml");
        let foo = entry_by_name(&out, "foo").expect("foo emitted");
        assert!(foo.depends.is_empty(), "leaf node MUST have empty depends; got {:?}", foo.depends);
    }

    #[test]
    fn pnpm_v9_peer_dep_suffix_normalized_in_key_and_value() {
        // SC-003 + FR-003: peer-dep suffixes on snapshot KEY and dep VALUE
        // both normalize via parse_pnpm_key to canonical name@version.
        let yaml = r#"
lockfileVersion: '9.0'

packages:
  foo@1.0.0:
    resolution: {integrity: sha512-aaaa}
  baz@3.0.0:
    resolution: {integrity: sha512-cccc}

snapshots:
  foo@1.0.0(bar@2.0.0):
    dependencies:
      baz: 3.0.0(qux@4.0.0)
  baz@3.0.0: {}
"#;
        let parsed: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        let out = parse_pnpm_lock(&parsed, "/pnpm-lock.yaml");
        let foo = entry_by_name(&out, "foo").expect("foo emitted");
        // Identity peer-suffix stripped from PURL.
        assert_eq!(foo.purl.as_str(), "pkg:npm/foo@1.0.0");
        // Value peer-suffix stripped from edge target. Milestone 164
        // (T003): v9 depends carry version-qualified disambiguation form.
        assert_eq!(foo.depends, vec!["baz 3.0.0"]);
    }

    #[test]
    fn pnpm_v9_orphaned_snapshot_skipped() {
        // FR-006: snapshot with no matching packages entry → skip.
        let yaml = r#"
lockfileVersion: '9.0'

packages: {}

snapshots:
  foo@1.0.0:
    dependencies:
      bar: 2.0.0
"#;
        let parsed: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        let out = parse_pnpm_lock(&parsed, "/pnpm-lock.yaml");
        assert!(out.is_empty(), "orphan snapshot MUST NOT emit; got {:?}", out);
    }

    #[test]
    fn pnpm_v9_all_three_sub_mappings_union_with_dedup() {
        // FR-002 + Q1 clarification: union of dependencies +
        // peerDependencies + optionalDependencies with defensive dedup.
        let yaml = r#"
lockfileVersion: '9.0'

packages:
  foo@1.0.0:
    resolution: {integrity: sha512-aaaa}
  a@1.0.0:
    resolution: {}
  b@2.0.0:
    resolution: {}
  c@3.0.0:
    resolution: {}
  shared@5.0.0:
    resolution: {}

snapshots:
  foo@1.0.0:
    dependencies:
      a: 1.0.0
      shared: 5.0.0
    peerDependencies:
      b: 2.0.0
      shared: 5.0.0
    optionalDependencies:
      c: 3.0.0
"#;
        let parsed: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        let out = parse_pnpm_lock(&parsed, "/pnpm-lock.yaml");
        let foo = entry_by_name(&out, "foo").expect("foo emitted");
        // Sorted + deduped union (shared@5.0.0 appears once). Milestone
        // 164 (T003): v9 depends carry version-qualified form.
        assert_eq!(
            foo.depends,
            vec!["a 1.0.0", "b 2.0.0", "c 3.0.0", "shared 5.0.0"]
        );
    }

    #[test]
    fn pnpm_v6_v7_inline_peer_and_optional_now_emit() {
        // FR-004 + Q1: v6/v7 inline path now walks 3 sub-mappings.
        // No snapshots section — pure v6-style fixture.
        let yaml = r#"
lockfileVersion: '6.0'

packages:
  /foo@1.0.0:
    resolution: {integrity: sha512-aaaa}
    dependencies:
      a: 1.0.0
    peerDependencies:
      b: 2.0.0
    optionalDependencies:
      c: 3.0.0
"#;
        let parsed: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        let out = parse_pnpm_lock(&parsed, "/pnpm-lock.yaml");
        let foo = entry_by_name(&out, "foo").expect("foo emitted");
        assert_eq!(foo.depends, vec!["a", "b", "c"]);
    }

    #[test]
    fn pnpm_v9_snapshots_authoritative_ignoring_packages_specifiers() {
        // Empirical bug 2026-07-03 (post-T014 argo-cd/ui audit): on a
        // real pnpm v9 lockfile, `packages:` entries carry ONLY
        // identity/integrity metadata plus (for a subset) a
        // `peerDependencies:` sub-mapping whose values are SEMVER
        // SPECIFIERS, not resolved versions. Resolved dep-graph edges
        // live EXCLUSIVELY in `snapshots:`. Reading `packages:` inline
        // sub-mappings on v9 emits WRONG edges (the specifier's
        // dep-NAME may coincidentally match a real component). Correct
        // behavior: on v9, ALWAYS use snapshots and IGNORE inline
        // packages: sub-mappings.
        let yaml = r#"
lockfileVersion: '9.0'

packages:
  foo@1.0.0:
    resolution: {integrity: sha512-aaaa}
    peerDependencies:
      only-specifier: ^7.0.0

snapshots:
  foo@1.0.0:
    dependencies:
      only-snapshots: 2.0.0
"#;
        let parsed: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        let out = parse_pnpm_lock(&parsed, "/pnpm-lock.yaml");
        let foo = entry_by_name(&out, "foo").expect("foo emitted");
        assert_eq!(
            foo.depends,
            vec!["only-snapshots 2.0.0"],
            "v9 MUST read edges from snapshots and MUST NOT emit \
             the specifier-only edge from packages:.peerDependencies. \
             Milestone 164 (T003): depends carry version-qualified form."
        );
    }

    #[test]
    fn pnpm_walks_same_dep_sections_as_package_lock_non_dev() {
        // SC-011 parity: PNPM_DEP_SECTIONS matches the non-dev subset
        // of package_lock.rs's 4-section walk. Legacy `dev: true`
        // handles v6/v7 status; v9 importer classification is covered
        // independently above. These sections describe package edges.
        assert_eq!(
            PNPM_DEP_SECTIONS,
            &["dependencies", "peerDependencies", "optionalDependencies"],
            "SC-011: PNPM_DEP_SECTIONS drift from expected parity set"
        );
    }

    #[test]
    fn pnpm_v9_no_snapshots_scans_cleanly_with_empty_deps() {
        // F1 remediation, SC-005 behavioral verification: v9 lockfile
        // with no `snapshots:` key at all. Parser MUST return cleanly
        // (no panic) and emit components with empty depends. The
        // FR-008 tracing::warn! side effect is documented in FR-008
        // for operator grep; automated log-string capture is out of
        // scope per SC-005's downgraded automation claim.
        let yaml = r#"
lockfileVersion: '9.0'

packages:
  foo@1.0.0:
    resolution: {integrity: sha512-aaaa}
  bar@2.0.0:
    resolution: {integrity: sha512-bbbb}
"#;
        let parsed: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        let out = parse_pnpm_lock(&parsed, "/pnpm-lock.yaml");
        assert_eq!(out.len(), 2);
        for entry in &out {
            assert!(
                entry.depends.is_empty(),
                "v9 with no snapshots MUST emit empty depends; {} got {:?}",
                entry.name,
                entry.depends
            );
        }
    }

    // ─── Milestone 159 alias resolution tests (T014, T015a, T016) ───

    /// T014 — real test-podman-desktop-shape aliases: `react-helmet-async`,
    /// `react-loadable`, `string-width-cjs`, `strip-ansi-cjs` all resolve
    /// to their aliased canonical PURLs; the local-name PURLs are NOT
    /// emitted; each aliased entry carries `waybill:pnpm-alias =
    /// <local-name>`; the depender's depends list contains the aliased
    /// canonical names.
    #[test]
    fn m159_pnpm_alias_test_podman_desktop_shape() {
        let yaml = r#"
lockfileVersion: '9.0'

packages:
  docusaurus-core@3.10.1:
    resolution: {integrity: sha512-aaaa}
  '@slorber/react-helmet-async@1.3.0':
    resolution: {integrity: sha512-bbbb}
  '@docusaurus/react-loadable@6.0.0':
    resolution: {integrity: sha512-cccc}
  cliui@8.0.2:
    resolution: {integrity: sha512-dddd}
  string-width@4.2.3:
    resolution: {integrity: sha512-eeee}
  strip-ansi@6.0.1:
    resolution: {integrity: sha512-ffff}

snapshots:
  docusaurus-core@3.10.1:
    dependencies:
      react-helmet-async: '@slorber/react-helmet-async@1.3.0'
      react-loadable: '@docusaurus/react-loadable@6.0.0'
  cliui@8.0.2:
    dependencies:
      string-width-cjs: string-width@4.2.3
      strip-ansi-cjs: strip-ansi@6.0.1
  '@slorber/react-helmet-async@1.3.0':
    resolution: {integrity: sha512-bbbb}
  '@docusaurus/react-loadable@6.0.0':
    resolution: {integrity: sha512-cccc}
  string-width@4.2.3: {}
  strip-ansi@6.0.1: {}
"#;
        let parsed: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        let out = parse_pnpm_lock(&parsed, "/test.yaml");

        // Aliased-canonical components MUST be emitted.
        let by_name: std::collections::HashMap<String, &PackageDbEntry> =
            out.iter().map(|e| (e.name.clone(), e)).collect();
        assert!(
            by_name.contains_key("@slorber/react-helmet-async"),
            "aliased component @slorber/react-helmet-async missing"
        );
        assert!(
            by_name.contains_key("@docusaurus/react-loadable"),
            "aliased component @docusaurus/react-loadable missing"
        );
        assert!(by_name.contains_key("string-width"), "aliased component string-width missing");
        assert!(by_name.contains_key("strip-ansi"), "aliased component strip-ansi missing");

        // Local-name components MUST NOT be emitted.
        assert!(
            !by_name.contains_key("react-helmet-async"),
            "local-name react-helmet-async MUST NOT be emitted"
        );
        assert!(
            !by_name.contains_key("string-width-cjs"),
            "local-name string-width-cjs MUST NOT be emitted"
        );

        // Aliased entries carry `waybill:pnpm-alias = <local-name>`.
        let slorber = by_name["@slorber/react-helmet-async"];
        assert_eq!(
            slorber.extra_annotations.get("waybill:pnpm-alias"),
            Some(&serde_json::Value::String("react-helmet-async".to_string())),
        );
        let sw = by_name["string-width"];
        assert_eq!(
            sw.extra_annotations.get("waybill:pnpm-alias"),
            Some(&serde_json::Value::String("string-width-cjs".to_string())),
        );

        // The depender's depends list references the aliased identity.
        // Milestone 164 (T003 + T007): v9 depends now carry the
        // version-qualified disambiguation form; milestone-159 alias
        // substitution preserves the version segment through the rename
        // (per T007 `rewrite_dep_names` update).
        let docusaurus = by_name["docusaurus-core"];
        assert!(docusaurus.depends.contains(&"@slorber/react-helmet-async 1.3.0".to_string()));
        assert!(docusaurus.depends.contains(&"@docusaurus/react-loadable 6.0.0".to_string()));
        assert!(!docusaurus.depends.contains(&"react-helmet-async".to_string()));

        let cliui = by_name["cliui"];
        assert!(cliui.depends.contains(&"string-width 4.2.3".to_string()));
        assert!(cliui.depends.contains(&"strip-ansi 6.0.1".to_string()));
        assert!(!cliui.depends.contains(&"string-width-cjs".to_string()));
    }

    /// T015a (analyze finding A2) — FR-012 multi-alias: same canonical
    /// component reached via TWO different local-names emits a
    /// Value::Array of local-names in `waybill:pnpm-alias`.
    #[test]
    fn m159_pnpm_multi_alias_emits_array() {
        let yaml = r#"
lockfileVersion: '9.0'

packages:
  peer-a@1.0.0:
    resolution: {integrity: sha512-aaaa}
  peer-b@1.0.0:
    resolution: {integrity: sha512-bbbb}
  '@slorber/react-helmet-async@1.3.0':
    resolution: {integrity: sha512-cccc}

snapshots:
  peer-a@1.0.0:
    dependencies:
      helmet-shim: '@slorber/react-helmet-async@1.3.0'
  peer-b@1.0.0:
    dependencies:
      react-helmet-async: '@slorber/react-helmet-async@1.3.0'
  '@slorber/react-helmet-async@1.3.0':
    resolution: {integrity: sha512-cccc}
"#;
        let parsed: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        let out = parse_pnpm_lock(&parsed, "/test.yaml");
        let by_name: std::collections::HashMap<String, &PackageDbEntry> =
            out.iter().map(|e| (e.name.clone(), e)).collect();
        let helmet = by_name["@slorber/react-helmet-async"];
        let anno = helmet.extra_annotations.get("waybill:pnpm-alias").unwrap();
        // Expected: Value::Array of both locals, sorted.
        let arr = anno.as_array().expect("annotation must be Value::Array for multi-alias");
        let values: Vec<&str> = arr.iter().filter_map(|v| v.as_str()).collect();
        assert_eq!(values, vec!["helmet-shim", "react-helmet-async"]);
    }

    /// T016 — no-alias pnpm-lock is byte-identical to pre-159 behavior:
    /// no `waybill:pnpm-alias` annotations added on any entry.
    #[test]
    fn m159_pnpm_no_alias_no_annotation() {
        let yaml = r#"
lockfileVersion: '9.0'

packages:
  foo@1.0.0:
    resolution: {integrity: sha512-aaaa}
  bar@2.0.0:
    resolution: {integrity: sha512-bbbb}

snapshots:
  foo@1.0.0:
    dependencies:
      bar: 2.0.0
  bar@2.0.0: {}
"#;
        let parsed: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        let out = parse_pnpm_lock(&parsed, "/no-alias.yaml");
        for entry in &out {
            assert!(
                !entry.extra_annotations.contains_key("waybill:pnpm-alias"),
                "no-alias lockfile MUST NOT add waybill:pnpm-alias; {} did",
                entry.name
            );
        }
    }

    // -----------------------------------------------------------------
    // Milestone 164 (T008-T014, implements m164 FR-001 through FR-010)
    // Cross-workspace multi-version disambiguation unit tests.
    // -----------------------------------------------------------------

    fn make_yaml_mapping(yaml: &str) -> serde_yaml::Mapping {
        let v: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        v.as_mapping().unwrap().clone()
    }

    /// T008: `emit_versioned=true` produces `"<name> <version>"` form
    /// per SC-007 (a) + (b).
    #[test]
    fn t008_collect_pnpm_dep_names_emit_versioned_true_produces_versioned() {
        let tbl = make_yaml_mapping(
            r#"
dependencies:
  foo: 1.2.3(peer@4.5.6)
"#,
        );
        let mut aliases = Vec::new();
        let deps = collect_pnpm_dep_names(&tbl, &mut aliases, "/test", true, None, None);
        assert_eq!(deps, vec!["foo 1.2.3".to_string()]);
    }

    /// T009: `emit_versioned=false` preserves pre-164 bare-name form
    /// per SC-007 (b) + US2 regression guard.
    #[test]
    fn t009_collect_pnpm_dep_names_emit_versioned_false_preserves_bare_name() {
        let tbl = make_yaml_mapping(
            r#"
dependencies:
  foo: 1.2.3(peer@4.5.6)
"#,
        );
        let mut aliases = Vec::new();
        let deps = collect_pnpm_dep_names(&tbl, &mut aliases, "/test", false, None, None);
        assert_eq!(deps, vec!["foo".to_string()]);
    }

    /// T010: FR-008 malformed-key fallback. Per research R3 option (a),
    /// verified empirically 2026-07-05 (`malformed_key_warn_count=0`
    /// on live podman-desktop): `parse_pnpm_key` returns `None` (never
    /// `Some((name, ""))`) for empty-version keys, so the WARN branch
    /// is defensive-only. This test asserts THAT parser property —
    /// the FR-008 branch fires only if `parse_pnpm_key` ever regresses
    /// to returning `Some(_, "")`. Any future change to `parse_pnpm_key`
    /// that violates this invariant will surface here.
    #[test]
    fn t010_parse_pnpm_key_never_returns_empty_version() {
        // Cases that should return None (either malformed or unparseable):
        let none_cases = &[
            "foo@",         // empty version
            "@scope/foo@",  // scoped empty version
            "@scope/foo",   // no @version separator (scope-only)
            "foo",          // no @version separator
            "",             // empty
        ];
        for case in none_cases {
            let result = parse_pnpm_key(case);
            assert!(
                result.is_none() || result.as_ref().map(|(_, v)| !v.is_empty()).unwrap_or(true),
                "parse_pnpm_key({case:?}) returned Some with empty version — \
                 milestone-164 FR-008 WARN branch would fire on this input. \
                 Fix `parse_pnpm_key` to return None on empty-version keys."
            );
        }
    }

    /// T011: v9 `build_snapshots_lookup` emits versioned form + threads
    /// counters per SC-007 (b).
    #[test]
    fn t011_build_snapshots_lookup_emits_versioned_for_v9() {
        let yaml = r#"
lockfileVersion: '9.0'
packages:
  foo@1.0.0:
    resolution: {integrity: sha512-aaaa}
  bar@2.0.0:
    resolution: {integrity: sha512-bbbb}
snapshots:
  foo@1.0.0:
    dependencies:
      bar: 2.0.0
  bar@2.0.0: {}
"#;
        let root: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        let mut aliases = Vec::new();
        let mut versioned = 0usize;
        let mut warned = 0usize;
        let mut optional_flags = HashMap::new();
        let lookup = build_snapshots_lookup(
            &root,
            &mut aliases,
            "/test.yaml",
            &mut versioned,
            &mut warned,
            &mut optional_flags,
        );
        assert_eq!(lookup.get("foo@1.0.0"), Some(&vec!["bar 2.0.0".to_string()]));
        // Milestone 1272: neither snapshot carries `optional`, so the
        // AND-fold must yield false for both -- not the `true` the
        // accumulator is seeded with.
        assert_eq!(
            optional_flags.get("foo@1.0.0"),
            Some(&false),
            "an entry with no `optional` key must fold to false"
        );
        assert_eq!(optional_flags.get("bar@2.0.0"), Some(&false));
        assert!(versioned >= 1, "versioned_counter must increment on v9");
        assert_eq!(warned, 0, "no malformed keys expected on well-formed fixture");
    }

    /// T012: multi-version edges resolve correctly — parents pointing
    /// at different versions of the same package. Per SC-007 (f).
    #[test]
    fn t012_parse_pnpm_lock_multi_version_edges_resolve_correctly() {
        let yaml = r#"
lockfileVersion: '9.0'
packages:
  foo@1.0.0:
    resolution: {integrity: sha512-aaaa}
  foo@2.0.0:
    resolution: {integrity: sha512-bbbb}
  parent-a@1.0.0:
    resolution: {integrity: sha512-cccc}
  parent-b@1.0.0:
    resolution: {integrity: sha512-dddd}
snapshots:
  foo@1.0.0: {}
  foo@2.0.0: {}
  parent-a@1.0.0:
    dependencies:
      foo: 1.0.0
  parent-b@1.0.0:
    dependencies:
      foo: 2.0.0
"#;
        let root: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        let out = parse_pnpm_lock(&root, "/test.yaml");
        // (a) both foo@1.0.0 AND foo@2.0.0 emitted
        let foo_versions: Vec<&str> = out
            .iter()
            .filter(|e| e.name == "foo")
            .map(|e| e.version.as_str())
            .collect();
        assert!(foo_versions.contains(&"1.0.0"), "foo@1.0.0 missing: {foo_versions:?}");
        assert!(foo_versions.contains(&"2.0.0"), "foo@2.0.0 missing: {foo_versions:?}");
        // (b) parent-a → foo 1.0.0 (versioned form for downstream disambiguation)
        let parent_a = entry_by_name(&out, "parent-a").expect("parent-a emitted");
        assert_eq!(parent_a.depends, vec!["foo 1.0.0"]);
        // (c) parent-b → foo 2.0.0
        let parent_b = entry_by_name(&out, "parent-b").expect("parent-b emitted");
        assert_eq!(parent_b.depends, vec!["foo 2.0.0"]);
    }

    /// T013: FR-005 — emitted PURL NEVER contains peer-dep suffix `(`.
    #[test]
    fn t013_parse_pnpm_lock_purl_never_includes_peer_dep_suffix() {
        let yaml = r#"
lockfileVersion: '9.0'
packages:
  foo@1.0.0:
    resolution: {integrity: sha512-aaaa}
  bar@2.0.0:
    resolution: {integrity: sha512-bbbb}
snapshots:
  foo@1.0.0(bar@2.0.0):
    dependencies:
      bar: 2.0.0
  bar@2.0.0: {}
"#;
        let root: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        let out = parse_pnpm_lock(&root, "/test.yaml");
        for entry in &out {
            assert!(
                !entry.purl.as_str().contains('('),
                "FR-005 violated: emitted PURL contains `(`: {}",
                entry.purl.as_str()
            );
        }
    }

    /// T014: FR-010 — `peerDependencies` inclusion behavior unchanged
    /// by milestone 164 (still part of the SC-004 3-section union per
    /// milestone 157 Q1). Milestone 164 does NOT touch peer-dep
    /// semantics; verifies pre-164 handling persists.
    #[test]
    fn t014_peer_dependencies_handling_unchanged_after_164() {
        let yaml = r#"
lockfileVersion: '9.0'
packages:
  foo@1.0.0:
    resolution: {integrity: sha512-aaaa}
  peer-dep@2.0.0:
    resolution: {integrity: sha512-bbbb}
snapshots:
  foo@1.0.0:
    peerDependencies:
      peer-dep: 2.0.0
  peer-dep@2.0.0: {}
"#;
        let root: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        let out = parse_pnpm_lock(&root, "/test.yaml");
        let foo = entry_by_name(&out, "foo").expect("foo emitted");
        // Per milestone 157 Q1, peerDependencies is part of the union;
        // milestone 164 preserves that behavior AND applies the new
        // disambiguation-key form to peer-dep edges (uniform treatment
        // across all 3 sub-sections).
        assert_eq!(foo.depends, vec!["peer-dep 2.0.0"]);
    }

    /// T016 (US2): pnpm v6/v7 inline path emits bare-name form (NO
    /// version-qualified disambiguation). Confirms FR-002 byte-identity
    /// guard for pre-v9 lockfiles — even though `collect_pnpm_dep_names`
    /// now has an `emit_versioned` parameter, the v6/v7 code path calls
    /// it with `emit_versioned=false` so pre-164 output shape is
    /// preserved. Milestone 164 (T005 + T016 US2).
    #[test]
    fn t016_v6_v7_inline_path_emits_bare_names() {
        let yaml = r#"
lockfileVersion: '6.0'
packages:
  /foo@1.0.0:
    resolution: {integrity: sha512-aaaa}
    dependencies:
      bar: 2.0.0
      baz: 3.0.0
    peerDependencies:
      qux: 4.0.0
    optionalDependencies:
      opt: 5.0.0
"#;
        let root: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        let out = parse_pnpm_lock(&root, "/test.yaml");
        let foo = entry_by_name(&out, "foo").expect("foo emitted");
        // Pre-164 bare-name form preserved for v6/v7 lockfiles.
        assert_eq!(
            foo.depends,
            vec!["bar", "baz", "opt", "qux"],
            "v6/v7 inline path MUST emit bare-name form (US2 byte-identity guard); \
             got {:?}",
            foo.depends
        );
        // Guard: no versioned form leaked through.
        for dep in &foo.depends {
            assert!(
                !dep.contains(' '),
                "v6/v7 dep `{dep}` MUST NOT contain space — versioned form leaked from m164 path"
            );
        }
    }

    // ------------------------------------------------------------------
    // Milestone 180 US2 — optional-dep classification for pnpm reader.
    // ------------------------------------------------------------------

    #[test]
    fn pnpm_optional_true_populates_lifecycle_scope_optional() {
        // Milestone 1272 (T010, FR-001) — rewritten to the shape pnpm
        // v9 ACTUALLY produces.
        //
        // As written for m180 this fixture declared `lockfileVersion:
        // '9.0'`, used the v6/v7 slash key form, put `optional: true`
        // in the `packages:` entry and had no `snapshots:` section at
        // all. Measurement (pnpm 12.16.1, `measurements/findings.md`
        // Probe A) shows a real v9 lockfile does the opposite: bare
        // keys, and the marker ONLY under `snapshots:`. The test passed
        // against a file pnpm cannot emit, which is why the reader's
        // inability to classify any real v9 project went unnoticed.
        let yaml = r#"
lockfileVersion: '9.0'
packages:
  waybill-fixture-optional@2.3.3:
    resolution: {integrity: sha512-testtest}
snapshots:
  waybill-fixture-optional@2.3.3:
    optional: true
"#;
        let root: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        let out = parse_pnpm_lock(&root, "/test.yaml");
        let fsevents =
            entry_by_name(&out, "waybill-fixture-optional").expect("optional pkg emitted");
        assert_eq!(
            fsevents.lifecycle_scope,
            Some(waybill_common::resolution::LifecycleScope::Optional),
            "v9 MUST read the optional marker from `snapshots:` (FR-001)"
        );
        assert_eq!(
            fsevents
                .extra_annotations
                .get("waybill:optional-derivation"),
            Some(&serde_json::Value::String(
                "npm-optional-dependencies".to_string()
            ))
        );
    }

    #[test]
    fn pnpm_dev_true_wins_over_optional() {
        // Milestone 180 T015 / FR-015 — dev wins over optional even
        // when both flags are set on the same pnpm entry.
        let yaml = r#"
lockfileVersion: '9.0'
packages:
  /some-dev-opt@1.0.0:
    resolution: {integrity: sha512-devopt}
    dev: true
    optional: true
"#;
        let root: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        let out = parse_pnpm_lock(&root, "/test.yaml");
        let entry = entry_by_name(&out, "some-dev-opt").expect("entry emitted");
        assert_eq!(
            entry.lifecycle_scope,
            Some(waybill_common::resolution::LifecycleScope::Development)
        );
        assert!(
            !entry
                .extra_annotations
                .contains_key("waybill:optional-derivation")
        );
    }

    #[test]
    fn pnpm_peer_optional_stays_peer_not_optional() {
        // Milestone 180 T015 / FR-006 — an entry with BOTH `peer: true`
        // AND `optional: true` short-circuits to Runtime; m178's
        // PROVIDED_DEPENDENCY_OF fires separately.
        //
        // Milestone 1272: relabelled to v6, which is the dialect this
        // shape belongs to. `peer:` and `optional:` on a `packages:`
        // entry is the v6/v7 form; measurement found NO `peer:` key
        // anywhere in a real v9 lockfile. Left as '9.0' this test would
        // still pass after 1272 -- but only because both flags now read
        // as absent, i.e. for the wrong reason. The v9 equivalent is
        // `m1272_v9_peer_optional_stays_peer_not_optional` below.
        let yaml = r#"
lockfileVersion: '6.0'
packages:
  /react@18.3.1:
    resolution: {integrity: sha512-reactint}
    peer: true
    optional: true
"#;
        let root: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        let out = parse_pnpm_lock(&root, "/test.yaml");
        let react = entry_by_name(&out, "react").expect("react emitted");
        assert_ne!(
            react.lifecycle_scope,
            Some(waybill_common::resolution::LifecycleScope::Optional),
            "peer-optional entry MUST NOT be classified as Optional (FR-006)"
        );
        assert!(
            !react
                .extra_annotations
                .contains_key("waybill:optional-derivation"),
            "peer-optional entry MUST NOT carry waybill:optional-derivation (FR-006)"
        );
    }

    // ------------------------------------------------------------------
    // Milestone 1272 — the optional axis for pnpm v9.
    //
    // Every fixture below is in the shape pnpm 12.16.1 actually emits,
    // captured by `specs/1272-npm-optional-scope/measurements/
    // optional-axis-probe.sh` and `cancellation-probe.sh`. Bare keys,
    // and the `optional:` marker only under `snapshots:`.
    // ------------------------------------------------------------------

    /// T011 / FR-007a — optionality propagates along optional edges.
    ///
    /// Probe C's control case: pnpm marks a package optional that
    /// nothing declares optional, purely because its only path runs
    /// through an optional parent. The reader must agree.
    #[test]
    fn m1272_v9_transitive_optional_is_classified() {
        let yaml = r#"
lockfileVersion: '9.0'
importers:
  .:
    optionalDependencies:
      waybill-fixture-parent: {version: 1.0.0}
packages:
  waybill-fixture-parent@1.0.0: {}
  waybill-fixture-child@2.0.0: {}
snapshots:
  waybill-fixture-parent@1.0.0:
    dependencies:
      waybill-fixture-child: 2.0.0
    optional: true
  waybill-fixture-child@2.0.0:
    optional: true
"#;
        let root: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        let out = parse_pnpm_lock(&root, "/test.yaml");
        use waybill_common::resolution::LifecycleScope;
        let child = entry_by_name(&out, "waybill-fixture-child").expect("child emitted");
        assert_eq!(
            child.lifecycle_scope,
            Some(LifecycleScope::Optional),
            "a package reachable only through an optional edge MUST be \
             Optional even though nothing declares it so (FR-007a)"
        );
        assert_eq!(
            child.extra_annotations.get("waybill:optional-derivation"),
            Some(&serde_json::Value::String(
                "npm-optional-dependencies".to_string()
            )),
            "FR-008: every newly Optional component carries the derivation"
        );
    }

    /// T012 / FR-006 — a non-optional path cancels optionality.
    ///
    /// Probe C's contested case, measured: the root declares
    /// `contested` optional AND a runtime parent depends on it. npm
    /// writes `optional: false`, pnpm writes no key. Neither marks it.
    #[test]
    fn m1272_v9_runtime_path_cancels_optionality() {
        let yaml = r#"
lockfileVersion: '9.0'
importers:
  .:
    dependencies:
      waybill-fixture-runtime: {version: 1.0.0}
    optionalDependencies:
      waybill-fixture-contested: {version: 3.0.0}
packages:
  waybill-fixture-runtime@1.0.0: {}
  waybill-fixture-contested@3.0.0: {}
snapshots:
  waybill-fixture-runtime@1.0.0:
    dependencies:
      waybill-fixture-contested: 3.0.0
  waybill-fixture-contested@3.0.0: {}
"#;
        let root: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        let out = parse_pnpm_lock(&root, "/test.yaml");
        use waybill_common::resolution::LifecycleScope;
        let contested =
            entry_by_name(&out, "waybill-fixture-contested").expect("contested emitted");
        assert_ne!(
            contested.lifecycle_scope,
            Some(LifecycleScope::Optional),
            "a package a runtime path reaches MUST NOT be Optional even \
             when the root declared it optional (FR-006, Probe C)"
        );
        assert!(
            !contested
                .extra_annotations
                .contains_key("waybill:optional-derivation"),
            "a cancelled package MUST NOT carry the derivation annotation"
        );
    }

    /// T012 / FR-006 — the AND-fold across peer contexts.
    ///
    /// One canonical identity can appear under several snapshot keys
    /// differing only by peer-context suffix. They collapse to one
    /// emitted component, so FR-006 requires that ANY non-optional
    /// context cancel. A last-write-wins insert would make the answer
    /// depend on YAML ordering, so both orderings are asserted.
    #[test]
    fn m1272_v9_optional_and_folds_across_peer_contexts() {
        // Two orderings of the same two peer contexts. A last-write-wins
        // insert would pass one and fail the other.
        let optional_first = r#"
lockfileVersion: '9.0'
packages:
  waybill-fixture-multi@1.0.0: {}
snapshots:
  waybill-fixture-multi@1.0.0(a@1.0.0):
    optional: true
  waybill-fixture-multi@1.0.0(b@1.0.0): {}
"#;
        let optional_last = r#"
lockfileVersion: '9.0'
packages:
  waybill-fixture-multi@1.0.0: {}
snapshots:
  waybill-fixture-multi@1.0.0(b@1.0.0): {}
  waybill-fixture-multi@1.0.0(a@1.0.0):
    optional: true
"#;
        for (label, yaml) in [
            ("optional-first", optional_first),
            ("optional-last", optional_last),
        ] {
            let root: serde_yaml::Value = serde_yaml::from_str(yaml)
                .unwrap_or_else(|e| panic!("{label}: fixture must parse: {e}"));
            let out = parse_pnpm_lock(&root, "/test.yaml");
            use waybill_common::resolution::LifecycleScope;
            let multi = entry_by_name(&out, "waybill-fixture-multi")
                .unwrap_or_else(|| panic!("{label}: multi emitted"));
            assert_ne!(
                multi.lifecycle_scope,
                Some(LifecycleScope::Optional),
                "{label}: one non-optional peer context MUST cancel \
                 optionality regardless of YAML order (FR-006)"
            );
        }

        // Positive control: when EVERY context is optional, the fold
        // must still yield optional -- otherwise the assertion above
        // would pass for a reader that never classifies anything.
        let all_optional = r#"
lockfileVersion: '9.0'
packages:
  waybill-fixture-multi@1.0.0: {}
snapshots:
  waybill-fixture-multi@1.0.0(a@1.0.0):
    optional: true
  waybill-fixture-multi@1.0.0(b@1.0.0):
    optional: true
"#;
        let root: serde_yaml::Value = serde_yaml::from_str(all_optional).unwrap();
        let out = parse_pnpm_lock(&root, "/test.yaml");
        use waybill_common::resolution::LifecycleScope;
        assert_eq!(
            entry_by_name(&out, "waybill-fixture-multi")
                .expect("multi emitted")
                .lifecycle_scope,
            Some(LifecycleScope::Optional),
            "control: all-optional contexts MUST fold to optional"
        );
    }

    /// T018 / FR-009 — v9 peer-optional precedence, from the source v9
    /// actually uses.
    ///
    /// A real v9 lockfile has no `peer:` key. The optional-peer marker
    /// is `peerDependenciesMeta.<name>.optional: true` on the DECLARING
    /// PARENT. Without reading it, this package would be classified
    /// Optional and m178's PROVIDED_DEPENDENCY_OF would lose a
    /// precedence FR-009 requires be preserved.
    #[test]
    fn m1272_v9_peer_optional_stays_peer_not_optional() {
        let yaml = r#"
lockfileVersion: '9.0'
importers:
  .:
    optionalDependencies:
      waybill-fixture-parent: {version: 1.0.0}
packages:
  waybill-fixture-parent@1.0.0:
    peerDependencies:
      waybill-fixture-peerish: '*'
    peerDependenciesMeta:
      waybill-fixture-peerish:
        optional: true
  waybill-fixture-peerish@4.0.0: {}
snapshots:
  waybill-fixture-parent@1.0.0(waybill-fixture-peerish@4.0.0):
    optionalDependencies:
      waybill-fixture-peerish: 4.0.0
    optional: true
  waybill-fixture-peerish@4.0.0:
    optional: true
"#;
        let root: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        let out = parse_pnpm_lock(&root, "/test.yaml");
        use waybill_common::resolution::LifecycleScope;
        let peerish =
            entry_by_name(&out, "waybill-fixture-peerish").expect("peerish emitted");
        assert_ne!(
            peerish.lifecycle_scope,
            Some(LifecycleScope::Optional),
            "an optional PEER MUST NOT be classified Optional -- m178's \
             PROVIDED_DEPENDENCY_OF wins (FR-009)"
        );
        assert!(
            !peerish
                .extra_annotations
                .contains_key("waybill:optional-derivation"),
            "FR-009: peer-optional MUST NOT carry the derivation annotation"
        );
        // The parent itself is plainly optional and must still be caught,
        // so this fixture cannot pass by classifying nothing.
        assert_eq!(
            entry_by_name(&out, "waybill-fixture-parent")
                .expect("parent emitted")
                .lifecycle_scope,
            Some(LifecycleScope::Optional),
            "control: the optional parent MUST still be Optional, else \
             this test would pass by doing nothing at all"
        );
    }

    /// T017 / FR-002 — v6 keeps reading the `packages:` entry.
    ///
    /// The flag genuinely lives there for v6/v7. Only v9 moved it, so
    /// only v9's source changes.
    #[test]
    fn m1272_v6_still_reads_the_packages_entry() {
        let yaml = r#"
lockfileVersion: '6.0'
packages:
  /waybill-fixture-legacy@1.0.0:
    resolution: {integrity: sha512-legacy}
    optional: true
"#;
        let root: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        let out = parse_pnpm_lock(&root, "/test.yaml");
        use waybill_common::resolution::LifecycleScope;
        assert_eq!(
            entry_by_name(&out, "waybill-fixture-legacy")
                .expect("legacy emitted")
                .lifecycle_scope,
            Some(LifecycleScope::Optional),
            "v6 MUST still read `optional` from the packages entry (FR-002)"
        );
    }

    /// T008 / FR-011a + SC-008 — an unrecognized future format version
    /// still reads every location the reader knows, and does not fail.
    #[test]
    fn m1272_unrecognized_version_still_reads_known_locations() {
        let yaml = r#"
lockfileVersion: '99.0'
packages:
  waybill-fixture-future@1.0.0: {}
snapshots:
  waybill-fixture-future@1.0.0:
    optional: true
"#;
        let root: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        let out = parse_pnpm_lock(&root, "/test.yaml");
        use waybill_common::resolution::LifecycleScope;
        assert_eq!(
            entry_by_name(&out, "waybill-fixture-future")
                .expect("future-version entry still emitted")
                .lifecycle_scope,
            Some(LifecycleScope::Optional),
            "FR-011a: a newer format version MUST NOT stop the reader \
             from attempting the locations it knows"
        );
    }

    // #1582: pnpm 12 writes `pnpm-lock.yaml` as a multi-document stream,
    // pnpm's own package-manager document first. Shape taken from a real
    // pnpm 12.18.0 lockfile; names are synthetic.
    const PROJECT_DOC: &str = "lockfileVersion: '9.0'\n\nsettings:\n  autoInstallPeers: true\n\nimporters:\n\n  .:\n    dependencies:\n      waybill-fixture-lib:\n        specifier: ^1.0.0\n        version: 1.2.3\n\npackages:\n\n  waybill-fixture-lib@1.2.3:\n    resolution: {integrity: sha512-AAAA}\n\nsnapshots:\n\n  waybill-fixture-lib@1.2.3: {}\n";
    const PACKAGE_MANAGER_DOC: &str = "lockfileVersion: '9.0'\n\nimporters:\n\n  .:\n    configDependencies: {}\n    packageManagerDependencies:\n      pnpm:\n        specifier: 12.18.0\n        version: 12.18.0\n\npackages:\n\n  pnpm@12.18.0:\n    resolution: {integrity: sha512-BBBB}\n\nsnapshots:\n\n  pnpm@12.18.0: {}\n";

    fn read(text: &str) -> Option<Vec<String>> {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("pnpm-lock.yaml"), text).unwrap();
        read_pnpm_lock(dir.path()).map(|v| {
            let mut p: Vec<String> = v.iter().map(|e| e.purl.as_str().to_string()).collect();
            p.sort();
            p
        })
    }

    #[test]
    fn s1582_a_multi_document_lockfile_reads_the_project_document() {
        let got = read(&format!("---\n{PACKAGE_MANAGER_DOC}---\n{PROJECT_DOC}"));
        assert_eq!(got, Some(vec!["pkg:npm/waybill-fixture-lib@1.2.3".to_string()]));
    }

    #[test]
    fn s1582_the_package_manager_document_is_not_the_project_in_either_order() {
        let got = read(&format!("{PROJECT_DOC}---\n{PACKAGE_MANAGER_DOC}"));
        assert_eq!(got, Some(vec!["pkg:npm/waybill-fixture-lib@1.2.3".to_string()]));
    }

    /// Control: a single document, with or without a leading `---`, reads
    /// exactly as before.
    #[test]
    fn s1582_a_single_document_is_unchanged() {
        let want = Some(vec!["pkg:npm/waybill-fixture-lib@1.2.3".to_string()]);
        assert_eq!(read(PROJECT_DOC), want);
        assert_eq!(read(&format!("---\n{PROJECT_DOC}")), want);
    }

    #[test]
    fn s1582_a_lockfile_with_only_the_package_manager_document_yields_nothing() {
        assert_eq!(read(&format!("---\n{PACKAGE_MANAGER_DOC}")), None);
    }

    #[test]
    fn s1582_an_unparseable_lockfile_yields_nothing() {
        assert_eq!(read("lockfileVersion: '9.0'\nimporters: [unclosed\n"), None);
    }

    #[test]
    fn s1582_package_manager_document_shape() {
        let doc = |y: &str| -> serde_yaml::Value { serde_yaml::from_str(y).unwrap() };
        assert!(is_package_manager_document(&doc(PACKAGE_MANAGER_DOC)));
        assert!(!is_package_manager_document(&doc(PROJECT_DOC)));
        assert!(
            !is_package_manager_document(&doc("importers:\n  .: {}\n")),
            "a project importer with no dependencies is still the project"
        );
        assert!(
            !is_package_manager_document(&doc(
                "importers:\n  .:\n    packageManagerDependencies: {}\n    dependencies: {}\n"
            )),
            "an importer with any other key is the project's"
        );
        assert!(!is_package_manager_document(&doc("lockfileVersion: '6.0'\ndependencies: {}\n")));
    }

}
