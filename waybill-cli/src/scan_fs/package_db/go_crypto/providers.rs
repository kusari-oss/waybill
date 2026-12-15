//! Spec 1961 (research R7): which component provides each crypto asset.
//!
//! A standard-library package (`crypto/...`, and the standard library's
//! vendored `vendor/golang.org/x/crypto/...`) is provided by the
//! `pkg:golang/stdlib@…` component; `golang.org/x/crypto/...` by the
//! `pkg:golang/golang.org/x/crypto@…` component. Of those, an occurrence in
//! a binary is provided by the one whose source path is that binary; an
//! occurrence in source by the one whose Go manifest (`go.mod`, `go.sum`,
//! `go.work`) is in the deepest directory enclosing it.
//!
//! Only occurrences whose symbol is a public Go crypto package are resolved
//! or counted: an imported asset's occurrence of anything else keeps the
//! providers its document stated.

use std::path::Path;

use waybill_common::crypto::CryptoAsset;
use waybill_common::resolution::ResolvedComponent;

use super::table;

const STDLIB: &str = "pkg:golang/stdlib@";
const X_CRYPTO: &str = "pkg:golang/golang.org/x/crypto@";
const MANIFESTS: [&str; 3] = ["go.mod", "go.sum", "go.work"];

/// The directory part of a `/`-separated relative path (`""` for the root).
fn dir_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(d, _)| d)
}

fn encloses(dir: &str, path: &str) -> bool {
    dir.is_empty() || path == dir || path.starts_with(&format!("{dir}/"))
}

/// Sets each asset's providers; returns how many occurrences found none.
pub(crate) fn resolve(assets: &mut [CryptoAsset], components: &[ResolvedComponent], root: &Path) -> usize {
    // (purl, relative source paths) of the candidate providers.
    let candidates: Vec<(&str, Vec<String>)> = components
        .iter()
        .filter(|c| c.purl.as_str().starts_with(STDLIB) || c.purl.as_str().starts_with(X_CRYPTO))
        .map(|c| {
            let paths = c.evidence.source_file_paths.iter().map(|p| super::relative(Path::new(p), root)).collect();
            (c.purl.as_str(), paths)
        })
        .collect();
    let mut unresolved = 0;
    for asset in assets.iter_mut() {
        let mut providers: Vec<String> = Vec::new();
        for o in asset.occurrences.iter().filter(|o| table::is_public_crypto(&o.symbol)) {
            let prefix = if table::from_stdlib(&o.symbol) { STDLIB } else { X_CRYPTO };
            let mine: Vec<&(&str, Vec<String>)> = candidates.iter().filter(|(p, _)| p.starts_with(prefix)).collect();
            let exact: Vec<&str> = mine.iter().filter(|(_, paths)| paths.iter().any(|p| p == &o.path)).map(|(p, _)| *p).collect();
            let found = if !exact.is_empty() {
                exact
            } else {
                // The deepest manifest directory enclosing the occurrence.
                let mut best: Option<usize> = None;
                let mut at_best: Vec<&str> = Vec::new();
                for (purl, paths) in &mine {
                    let depth = paths
                        .iter()
                        .filter(|p| MANIFESTS.iter().any(|m| p.rsplit('/').next() == Some(*m)))
                        .map(|p| dir_of(p))
                        .filter(|d| encloses(d, &o.path))
                        .map(|d| if d.is_empty() { 0 } else { d.split('/').count() })
                        .max();
                    let Some(depth) = depth else { continue };
                    match best {
                        Some(b) if depth < b => {}
                        Some(b) if depth == b => at_best.push(purl),
                        _ => {
                            best = Some(depth);
                            at_best = vec![purl];
                        }
                    }
                }
                at_best
            };
            if found.is_empty() {
                unresolved += 1;
            }
            providers.extend(found.into_iter().map(str::to_string));
        }
        providers.extend(std::mem::take(&mut asset.providers));
        providers.sort();
        providers.dedup();
        asset.providers = providers;
    }
    unresolved
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use waybill_common::crypto::{AssetType, EvidenceLevel, Occurrence};

    fn component(purl: &str, sources: &[&str]) -> ResolvedComponent {
        let mut c = crate::generate::graph_completeness::test_support::mk_component(purl);
        c.evidence.source_file_paths = sources.iter().map(|s| s.to_string()).collect();
        c
    }

    fn asset(occurrences: &[(&str, &str)]) -> CryptoAsset {
        CryptoAsset {
            id: "crypto/algorithm/x".into(),
            asset_type: AssetType::Algorithm,
            name: "X".into(),
            crypto_properties: serde_json::json!({}),
            occurrences: occurrences
                .iter()
                .map(|(path, symbol)| Occurrence { path: path.to_string(), symbol: symbol.to_string(), level: EvidenceLevel::Imported, test_only: false })
                .collect(),
            providers: Vec::new(),
        }
    }

    #[test]
    fn s1961_providers() {
        let root = Path::new("/waybill-fixture-root");
        let components = [
            component("pkg:golang/stdlib@v1.27.3", &["/waybill-fixture-root/go.mod", "/waybill-fixture-root/bin/app"]),
            component("pkg:golang/stdlib@v1.26.0", &["/waybill-fixture-root/tools/go.sum"]),
            component("pkg:golang/golang.org/x/crypto@v0.57.0", &["/waybill-fixture-root/go.sum"]),
            component("pkg:golang/example.invalid/waybill-fixture-other@v1.0.0", &["/waybill-fixture-root/go.mod"]),
        ];
        let mut assets = vec![
            asset(&[("cmd/main.go", "crypto/sha256")]),
            asset(&[("tools/gen/main.go", "crypto/sha256")]),
            asset(&[("bin/app", "crypto/aes")]),
            asset(&[("main.go", "golang.org/x/crypto/argon2")]),
            asset(&[("main.go", "vendor/golang.org/x/crypto/chacha20poly1305")]),
        ];
        let unresolved = resolve(&mut assets, &components, root);
        assert_eq!(assets[0].providers, ["pkg:golang/stdlib@v1.27.3"], "the root module");
        assert_eq!(assets[1].providers, ["pkg:golang/stdlib@v1.26.0"], "the deepest enclosing manifest");
        assert_eq!(assets[2].providers, ["pkg:golang/stdlib@v1.27.3"], "the binary's own stdlib");
        assert_eq!(assets[3].providers, ["pkg:golang/golang.org/x/crypto@v0.57.0"]);
        assert_eq!(assets[4].providers, ["pkg:golang/stdlib@v1.27.3"], "the stdlib's vendored copy");
        assert_eq!(unresolved, 0);

        let mut lone = vec![asset(&[("main.go", "crypto/md5")])];
        assert_eq!(resolve(&mut lone, &components[2..], root), 1, "no stdlib component");
        assert!(lone[0].providers.is_empty());

        // An imported occurrence of something that is not a Go package keeps
        // its stated provider, gains none and is not counted.
        let mut other = vec![asset(&[("src/Main.java", "javax.crypto.Cipher")])];
        other[0].providers = vec!["pkg:maven/example.invalid/waybill-fixture@1".into()];
        assert_eq!(resolve(&mut other, &components, root), 0);
        assert_eq!(other[0].providers, ["pkg:maven/example.invalid/waybill-fixture@1"]);
    }
}
