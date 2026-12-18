//! Spec 1977 (#2015): a file a pinned submodule's commit lists is contained
//! in that submodule (`contracts/submodule-files.md`).
//!
//! Binaries, archives and file-tier components only: package components
//! inside a submodule are projects with identities of their own, which
//! spec 1973's owner index already places. A file in several submodules'
//! lists is contained in each, by spec 1714's rule (one copy per further
//! owner, after spec 1536); the innermost submodule wins over one that
//! holds it. Containment is `parent_purl`, which the emitters render as
//! CycloneDX nesting and SPDX `CONTAINS`/`contains`, and which
//! reachability follows (spec 1541), so a contained binary is no orphan.

use std::path::Path;

use waybill_common::resolution::ResolvedComponent;

use super::TrackedSubmodule;

/// What [`contain_tracked`] did, for its INFO line.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Coverage {
    pub(crate) contained: usize,
    pub(crate) copies: usize,
}

/// A binary file, archive or file-tier component: what a pinned tree can
/// own. Package components never are.
fn is_candidate(c: &ResolvedComponent) -> bool {
    let p = c.purl.as_str();
    p.contains("?file-sha256=") || p.starts_with("pkg:generic/file-tier?")
}

/// `p` relative to the first of `roots` it is under, `/`-separated;
/// unchanged (already relative) otherwise.
fn rel(p: &str, roots: &[std::path::PathBuf]) -> String {
    let path = Path::new(p);
    for root in roots {
        if let Ok(r) = path.strip_prefix(root) {
            return r.to_string_lossy().replace('\\', "/");
        }
    }
    p.replace('\\', "/")
}

/// The submodules owning `path`: of those whose list holds it, the ones
/// whose directory is deepest (a nested submodule over its parent).
fn owners<'a>(path: &str, tracked: &'a [TrackedSubmodule]) -> Vec<&'a TrackedSubmodule> {
    let holding: Vec<&TrackedSubmodule> = tracked.iter().filter(|t| t.paths.contains(path)).collect();
    let deepest = holding.iter().map(|t| t.dir.len()).max().unwrap_or(0);
    holding.into_iter().filter(|t| t.dir.len() == deepest).collect()
}

/// Contain each candidate whose every path some submodule lists.
pub(crate) fn contain_tracked(components: &mut Vec<ResolvedComponent>, tracked: &[TrackedSubmodule], root: &Path) -> Coverage {
    let mut cov = Coverage::default();
    let mut copies = Vec::new();
    let roots: Vec<std::path::PathBuf> =
        std::iter::once(root.to_path_buf()).chain(std::fs::canonicalize(root).ok()).collect();
    for c in components.iter_mut().filter(|c| c.parent_purl.is_none() && is_candidate(c)) {
        let paths: Vec<String> = c.evidence.source_file_paths.iter().map(|p| rel(p, &roots)).collect();
        if paths.is_empty() {
            continue;
        }
        let mut owned: Vec<String> = Vec::new();
        let mut every_path_owned = true;
        for p in &paths {
            let os = owners(p, tracked);
            if os.is_empty() {
                every_path_owned = false;
                break;
            }
            owned.extend(os.into_iter().map(|t| t.purl.clone()));
        }
        if !every_path_owned {
            continue;
        }
        owned.sort();
        owned.dedup();
        let mut owners = owned.into_iter();
        let Some(first) = owners.next() else { continue };
        for other in owners {
            let mut copy = c.clone();
            copy.parent_purl = Some(other);
            copies.push(copy);
            cov.copies += 1;
        }
        c.parent_purl = Some(first);
        cov.contained += 1;
    }
    components.extend(copies);
    cov
}
