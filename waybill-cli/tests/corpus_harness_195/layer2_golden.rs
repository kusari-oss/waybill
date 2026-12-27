//! Layer 2 — full-SBOM byte-identity golden diff. Research §R5.
//!
//! Reuses the masking helpers from the existing `cdx_regression.rs` /
//! `spdx_regression.rs` / `spdx3_regression.rs` pattern (workspace-
//! path rewrite, HOME isolation, hash normalization, timestamp
//! masking, serial-number masking). When `WAYBILL_UPDATE_PUBLIC_
//! CORPUS_GOLDENS=1` is set, comparison is replaced with a golden
//! file write.

use std::path::PathBuf;

use super::harness::{AssertionFailure, EmittedSboms, FailureFormat, update_goldens_gate};
use super::js_filter;

/// Fixture root under the workspace: `waybill-cli/tests/fixtures/public_corpus/`.
pub(crate) fn fixtures_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("public_corpus")
}

/// Golden file path for a given target + format.
pub(crate) fn golden_path(target: &str, format: FailureFormat) -> PathBuf {
    let filename = match format {
        FailureFormat::Cdx => "cdx.json",
        FailureFormat::Spdx23 => "spdx-2.3.json",
        FailureFormat::Spdx3 => "spdx-3.json",
        FailureFormat::OpenVex => "openvex.json",
        FailureFormat::All => unreachable!("Layer 2 is per-format"),
    };
    fixtures_root().join(target).join(filename)
}

/// What a regen run did to one golden file (#1345).
///
/// Pure so it is testable without a gate, an env var, or a real golden — the
/// defect it fixes was invisible precisely because the regen path had no
/// observable output to assert on.
pub(crate) fn regen_verdict(existing: Option<&[u8]>, fresh: &[u8]) -> &'static str {
    match existing {
        Some(prev) if prev == fresh => "unchanged",
        Some(_) => "CHANGED",
        None => "CREATED",
    }
}

/// Compares an emitted SBOM against its golden. On drift, writes an
/// `.actual.json` sibling next to the golden so `diff` is copy-
/// pasteable per contracts/corpus-harness.md.
///
/// Under `WAYBILL_UPDATE_PUBLIC_CORPUS_GOLDENS=1`, writes the actual
/// as the new golden (regen mode).
/// Spec 2018 — the scan wrote no sidecar. Without a golden that is agreement.
/// With one, a regeneration removes it (and says so), and a comparison fails.
fn no_sidecar(target: &str) -> Result<(), AssertionFailure> {
    let golden = golden_path(target, FailureFormat::OpenVex);
    if !golden.exists() {
        return Ok(());
    }
    if update_goldens_gate() {
        std::fs::remove_file(&golden)
            .unwrap_or_else(|e| panic!("spec 2018: failed to remove {}: {e}", golden.display()));
        println!("corpus-regen-golden: {target}: openvex removed");
        return Ok(());
    }
    Err(AssertionFailure {
        format: FailureFormat::OpenVex,
        check_name: "layer2-golden-drift",
        observed: "the scan wrote no OpenVEX sidecar".to_string(),
        expected: format!("golden: {}", golden.display()),
        suggested_action: "the target's VEX statements are gone; if that is intended, regenerate the goldens in CI",
    })
}

/// Spec 2018 — the sidecar's own volatile fields: its `@id` hashes waybill's
/// version, and `author` and `tooling` are `waybill-<version>`. Its
/// `timestamp` is masked by [`mask_nondeterministic`].
pub(crate) fn mask_openvex(v: &mut serde_json::Value) {
    let Some(map) = v.as_object_mut() else { return };
    if map.contains_key("@id") {
        map.insert("@id".to_string(), serde_json::Value::String("<masked>".to_string()));
    }
    for k in ["author", "tooling"] {
        if map.get(k).and_then(|x| x.as_str()).is_some_and(|x| x.starts_with("waybill-")) {
            map.insert(k.to_string(), serde_json::Value::String("waybill-<masked>".to_string()));
        }
    }
}

pub fn compare_golden(
    target: &str,
    format: FailureFormat,
    sboms: &EmittedSboms,
) -> Result<(), AssertionFailure> {
    let (actual_path, actual_value) = match format {
        FailureFormat::Cdx => (&sboms.paths.cdx, &sboms.cdx),
        FailureFormat::Spdx23 => (&sboms.paths.spdx_2_3, &sboms.spdx_2_3),
        FailureFormat::Spdx3 => (&sboms.paths.spdx_3, &sboms.spdx_3),
        // Spec 2018 — a target that wrote no sidecar has no sidecar golden.
        // One that has a golden and wrote none has lost its statements.
        FailureFormat::OpenVex => match (&sboms.paths.openvex, &sboms.openvex) {
            (Some(p), Some(v)) => (p, v),
            _ => return no_sidecar(target),
        },
        FailureFormat::All => unreachable!(),
    };
    let mut masked = mask_nondeterministic(actual_value);
    if matches!(format, FailureFormat::OpenVex) {
        mask_openvex(&mut masked);
    }
    // Feature 675 — per-target JS-only filter for pants-example-javascript
    // per FR-008 clarification (Session 2026-09-02). Every other target
    // stays byte-identical to pre-675 output.
    if target == "pants-example-javascript" {
        match format {
            FailureFormat::Cdx => js_filter::filter_cdx_to_js(&mut masked),
            FailureFormat::Spdx23 => js_filter::filter_spdx23_to_js(&mut masked),
            FailureFormat::Spdx3 => js_filter::filter_spdx3_to_js(&mut masked),
            FailureFormat::OpenVex => {}
            FailureFormat::All => unreachable!("layer 2 is per-format"),
        }
    }
    // #1677 — the hpack targets' goldens keep only the Haskell surface. The
    // per-target expectations and the invariant layer still see the whole
    // document; only what is committed as the golden is filtered. Gated on
    // `GOLDENS_ARE_FILTERED` as well as the prefix, so a target cannot be
    // filtered here without the hermetic invariant matrix skipping it.
    if target.starts_with("hpack-") && super::invariants::goldens::GOLDENS_ARE_FILTERED.contains(&target) {
        let prefix = js_filter::HASKELL_PREFIX;
        match format {
            FailureFormat::Cdx => js_filter::filter_cdx_to_prefix(&mut masked, prefix),
            FailureFormat::Spdx23 => js_filter::filter_spdx23_to_prefix(&mut masked, prefix),
            FailureFormat::Spdx3 => js_filter::filter_spdx3_to_prefix(&mut masked, prefix),
            FailureFormat::OpenVex => {}
            FailureFormat::All => unreachable!("layer 2 is per-format"),
        }
    }
    let masked_bytes = serde_json::to_vec_pretty(&masked).expect("serialize masked");
    let golden = golden_path(target, match format {
        FailureFormat::Cdx => FailureFormat::Cdx,
        FailureFormat::Spdx23 => FailureFormat::Spdx23,
        FailureFormat::Spdx3 => FailureFormat::Spdx3,
        FailureFormat::OpenVex => FailureFormat::OpenVex,
        FailureFormat::All => unreachable!(),
    });

    // #1067 — a missing golden is written only in regen mode. Bootstrapping
    // it on any run meant the natural first step when adding a target —
    // running it locally to check its Layer 1 assertions — wrote goldens from
    // the developer's machine and reported `ok`. Rule zero exists to prevent
    // exactly that: on a host with a populated Go module cache,
    // `go-opentelemetry` emitted 957 edges where CI emits 280. The #978 audit
    // catches a bootstrap that never finished, not one finished on the wrong
    // machine.
    if !golden.exists() && !update_goldens_gate() {
        return Err(AssertionFailure {
            check_name: "layer2-golden-missing",
            format: match format {
                FailureFormat::Cdx => FailureFormat::Cdx,
                FailureFormat::Spdx23 => FailureFormat::Spdx23,
                FailureFormat::Spdx3 => FailureFormat::Spdx3,
                FailureFormat::OpenVex => FailureFormat::OpenVex,
                FailureFormat::All => unreachable!(),
            },
            observed: format!("no committed golden at {}", golden.display()),
            expected: "a golden generated in CI".to_string(),
            suggested_action: "generate through CI -- `gh workflow run \"Public corpus regression\" -f branch=<your-branch> -f regen_goldens=true` -- then install the `corpus-goldens-regen` artifact. Never locally: rule zero in docs/development/refreshing-corpus-goldens.md (#1067)",
        });
    }
    if update_goldens_gate() {
        // #1345 — say which goldens the regen actually CHANGED.
        //
        // This branch used to write and return without reading what was
        // there, so in a regen run the drift path below could not fire for
        // any target and `N of 3 formats drifted` was never printed. The
        // workflow's "Drifted" heading then fell back to listing failed
        // tests, which in regen mode is a different set entirely: a run that
        // rewrote three targets' goldens reported two, and the third --
        // changed by exactly one new document-scope property -- appeared
        // nowhere. The comparison costs one read of a file that is about to
        // be overwritten anyway.
        let verdict = regen_verdict(std::fs::read(&golden).ok().as_deref(), &masked_bytes);
        // Unanchored and one line per format, to survive the interleaving
        // that `--nocapture --test-threads=3` produces.
        println!("corpus-regen-golden: {target}: {format} {verdict}");
        if let Some(parent) = golden.parent() {
            std::fs::create_dir_all(parent).ok();
        }
        std::fs::write(&golden, &masked_bytes).unwrap_or_else(|e| {
            panic!("m195 T014: failed to write golden {}: {e}", golden.display())
        });
        return Ok(());
    }
    let golden_bytes = std::fs::read(&golden).unwrap_or_else(|e| {
        panic!("m195 T014: failed to read golden {}: {e}", golden.display())
    });
    if golden_bytes == masked_bytes {
        return Ok(());
    }
    // Drift — write sibling `.actual.json` for copy-paste diffing.
    let actual_sibling = actual_path.with_extension(format!(
        "{}.actual",
        actual_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("json")
    ));
    std::fs::write(&actual_sibling, &masked_bytes).ok();
    let fmt_kind = match format {
        FailureFormat::Cdx => FailureFormat::Cdx,
        FailureFormat::Spdx23 => FailureFormat::Spdx23,
        FailureFormat::Spdx3 => FailureFormat::Spdx3,
        FailureFormat::OpenVex => FailureFormat::OpenVex,
        FailureFormat::All => unreachable!(),
    };
    // #918 — put the first divergent lines in the LOG.
    //
    // Pointing at two file paths is useless in CI, where the filesystem is
    // gone when the job ends. The common case (a handful of changed lines)
    // should be readable without downloading anything, and a reviewer should
    // never have to reconstruct this masking by hand to find out what moved.
    let excerpt = first_divergences(&golden_bytes, &masked_bytes, 12);
    eprintln!(
        "--- {} drift, first divergences (masked, both sides) ---\n{}\n--- end excerpt; full masked output is the `.actual` file, uploaded as the `corpus-emitted-sboms` artifact ---",
        golden.display(),
        excerpt
    );

    Err(AssertionFailure {
        check_name: "layer2-golden-drift",
        format: fmt_kind,
        observed: format!("emitted (masked): {}", actual_sibling.display()),
        expected: format!("golden: {}", golden.display()),
        suggested_action: "read the excerpt above; for the full diff use `xtask corpus-diff --old <golden> --new <actual>` on the `corpus-emitted-sboms` artifact. Regen via WAYBILL_UPDATE_PUBLIC_CORPUS_GOLDENS=1 ONLY once the drift is understood",
    })
}

/// First `limit` differing lines between two masked JSON documents, as a
/// unified-ish excerpt. #918: the point is that a CI log alone should answer
/// "what moved" for the common case.
pub(crate) fn first_divergences(golden: &[u8], actual: &[u8], limit: usize) -> String {
    let g = String::from_utf8_lossy(golden);
    let a = String::from_utf8_lossy(actual);
    let (gl, al): (Vec<&str>, Vec<&str>) = (g.lines().collect(), a.lines().collect());
    let mut out = Vec::new();
    let mut shown = 0usize;
    for (i, (x, y)) in gl.iter().zip(al.iter()).enumerate() {
        if x != y {
            out.push(format!("  line {i}:\n    - {}\n    + {}", x.trim(), y.trim()));
            shown += 1;
            if shown >= limit {
                out.push(format!(
                    "  … truncated at {limit}; the two documents differ on more lines"
                ));
                break;
            }
        }
    }
    if gl.len() != al.len() {
        out.push(format!(
            "  (line counts differ: golden {} vs actual {} — content was added or removed, \
             not just changed)",
            gl.len(),
            al.len()
        ));
    }
    if out.is_empty() {
        "  (no line-level difference: the documents differ only in trailing bytes)".to_string()
    } else {
        out.join("\n")
    }
}

/// Spec 1542 (#1600): how two scans of one input differ after masking, or
/// `None` when they are identical byte for byte, array order included.
/// The result says whether the difference is only in array order (the same
/// multiset of values) or in content, and names the first differing path.
pub fn masked_difference(a: &serde_json::Value, b: &serde_json::Value) -> Option<String> {
    let (ma, mb) = (mask_nondeterministic(a), mask_nondeterministic(b));
    if ma == mb {
        return None;
    }
    let kind = if order_insensitive(&ma) == order_insensitive(&mb) { "order-only" } else { "content" };
    let at = first_difference(&ma, &mb, "").unwrap_or_default();
    Some(format!("{kind}: {at}"))
}

/// Every leaf of a JSON value as a path with array indices removed, sorted:
/// equal for two values that differ only in array order.
pub(crate) fn order_insensitive(v: &serde_json::Value) -> Vec<String> {
    fn walk(v: &serde_json::Value, path: &str, out: &mut Vec<String>) {
        match v {
            serde_json::Value::Object(m) => m.iter().for_each(|(k, x)| walk(x, &format!("{path}/{k}"), out)),
            serde_json::Value::Array(a) => a.iter().for_each(|x| walk(x, &format!("{path}/[]"), out)),
            leaf => out.push(format!("{path}={leaf}")),
        }
    }
    let mut out = Vec::new();
    walk(v, "", &mut out);
    out.sort();
    out
}

/// The first JSON path at which `a` and `b` differ, with both values.
pub fn first_difference(a: &serde_json::Value, b: &serde_json::Value, path: &str) -> Option<String> {
    use serde_json::Value;
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            let keys: std::collections::BTreeSet<&String> = x.keys().chain(y.keys()).collect();
            keys.into_iter().find_map(|k| match (x.get(k), y.get(k)) {
                (Some(p), Some(q)) => first_difference(p, q, &format!("{path}/{k}")),
                _ => Some(format!("{path}/{k}: present in one only")),
            })
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => x
            .iter()
            .zip(y)
            .enumerate()
            .find_map(|(i, (p, q))| first_difference(p, q, &format!("{path}[{i}]"))),
        _ if a == b => None,
        _ => {
            let (sa, sb) = (a.to_string(), b.to_string());
            let cut = |s: &str| if s.len() > 1200 { format!("{}…", &s[..1200]) } else { s.to_string() };
            Some(format!("{path}: {} | {}", cut(&sa), cut(&sb)))
        }
    }
}

/// Structural mask of non-deterministic fields per memory
/// `feedback_cross_host_goldens`: masks known volatile fields to
/// stable placeholders so byte-identity compares across hosts, dates,
/// and workspace paths.
pub fn mask_nondeterministic(v: &serde_json::Value) -> serde_json::Value {
    let mut cloned = v.clone();
    walk_mask(&mut cloned);
    cloned
}

/// Spec 1962: whether `a` is an SPDX annotation (2.3 `comment`, 3
/// `statement`) whose envelope carries C332, the identity data a scan used.
fn is_identity_corpus_annotation(a: &serde_json::Value) -> bool {
    ["comment", "statement"]
        .iter()
        .filter_map(|k| a.get(*k).and_then(|v| v.as_str()))
        .filter_map(|s| serde_json::from_str::<serde_json::Value>(s).ok())
        .any(|env| env.get("field").and_then(|f| f.as_str()) == Some("waybill:identity-corpus"))
}

pub(crate) fn walk_mask(v: &mut serde_json::Value) {
    match v {
        serde_json::Value::Object(map) => {
            // Spec 1962: the identity data a scan used. C332, and the
            // CycloneDX `data` tool components naming the corpus and any
            // local source, are DROPPED, not masked. A release build writes
            // them on every scan, the corpus lane runs a release build (so
            // the placeholder switch that keeps them out of debug-built
            // goldens has no effect there), and the commit they state changes
            // whenever the embedded snapshot is refreshed, which must change
            // no golden. `tests/identity_corpus.rs` pins the records instead.
            if let Some(props) = map.get_mut("properties").and_then(|v| v.as_array_mut()) {
                props.retain(|p| p.get("name").and_then(|n| n.as_str()) != Some("waybill:identity-corpus"));
            }
            if let Some(tools) = map
                .get_mut("tools")
                .and_then(|t| t.get_mut("components"))
                .and_then(|c| c.as_array_mut())
            {
                tools.retain(|t| t.get("type").and_then(|x| x.as_str()) != Some("data"));
            }
            for key in ["annotations", "@graph"] {
                if let Some(arr) = map.get_mut(key).and_then(|v| v.as_array_mut()) {
                    arr.retain(|a| !is_identity_corpus_annotation(a));
                }
            }

            let volatile_keys: &[&str] = &[
                "serialNumber",
                "timestamp",
                "created",
                "createdAt",
                "creationInfo",
                "documentNamespace",
                "creators",
                // SPDX 2.3 per-annotation timestamp — rotates per scan
                // regardless of pinned input (Utc::now() at emit time).
                "annotationDate",
            ];
            for k in volatile_keys {
                if map.contains_key(*k) {
                    map.insert((*k).to_string(), serde_json::Value::String("<masked>".to_string()));
                }
            }

            // SPDX 2.3 `externalDocumentRefs[].checksum` is the SHA-256 of
            // another document waybill wrote in the same run — today only
            // the OpenVEX sidecar, which records its creation `timestamp` and
            // waybill's version, so its hash rotates every run by
            // construction. First seen on `nix-closure-moat`, the first
            // target that emits a sidecar: two CI regenerations of one pinned
            // tree differed in exactly this value. Scoped to this array so
            // package and file checksums are still compared.
            if let Some(refs) = map.get_mut("externalDocumentRefs").and_then(|v| v.as_array_mut()) {
                for r in refs {
                    if let Some(c) = r.pointer_mut("/checksum/checksumValue") {
                        *c = serde_json::Value::String("<masked>".to_string());
                    }
                }
            }
            // Spec 2018 — CycloneDX's reference to the same sidecar carries its
            // SHA-256 too, which rotates for the same reason. Scoped to the
            // `exploitability-statement` entry.
            if let Some(refs) = map.get_mut("externalReferences").and_then(|v| v.as_array_mut()) {
                for r in refs {
                    if r.get("type").and_then(|t| t.as_str()) == Some("exploitability-statement") {
                        for h in r.get_mut("hashes").and_then(|h| h.as_array_mut()).into_iter().flatten() {
                            if let Some(c) = h.get_mut("content") {
                                *c = serde_json::Value::String("<masked>".to_string());
                            }
                        }
                    }
                }
            }

            // #918 — the TOOL's own version, and only the tool's.
            //
            // waybill's version is baked into every emitted document, so a
            // release bump drifts all 11 targets in all 3 formats at once,
            // by construction. Six releases in seventeen days meant this lane
            // was red after nearly every one, and a gate that is red by
            // default gates nothing: the standing response becomes "refresh
            // the goldens", which is exactly how a real regression gets
            // encoded as expected output.
            //
            // This is deliberately NOT a blanket mask of the `version` key.
            // Component versions are the single most load-bearing thing in
            // these goldens — masking them would leave a gate that cannot see
            // a dependency change. Only the two carriers that hold waybill's
            // OWN version are masked:
            //
            //   CDX        metadata.tools.components[] where name == "waybill"
            //   SPDX 2.3   annotations[].annotator  "Tool: waybill-<semver>"
            //   SPDX 3     the same two shapes
            //
            // The tool version has no regression-detection value anyway: you
            // always know which version produced a golden — it is recorded in
            // the commit that regenerated it.
            if map.get("name").and_then(|v| v.as_str()) == Some("waybill")
                && map.contains_key("version")
            {
                map.insert(
                    "version".to_string(),
                    serde_json::Value::String("<masked-tool-version>".to_string()),
                );
            }
            if let Some(annotator) = map.get("annotator").and_then(|v| v.as_str()) {
                if annotator.starts_with("Tool: waybill-") {
                    map.insert(
                        "annotator".to_string(),
                        serde_json::Value::String("Tool: waybill-<masked>".to_string()),
                    );
                }
            }
            // SPDX 3 spells the tool as ONE concatenated string with no
            // separate version field: `"name": "waybill-0.9.0"`. The two
            // rules above miss it entirely, which the first valid CI-side
            // diff caught immediately — `+ "name": "waybill-0.9.0"` showed up
            // in all eleven SPDX-3 documents while CDX and SPDX 2.3 were
            // clean. A third carrier, because the formats genuinely differ.
            if let Some(name) = map.get("name").and_then(|v| v.as_str()) {
                if name.starts_with("waybill-")
                    && name["waybill-".len()..]
                        .starts_with(|c: char| c.is_ascii_digit())
                {
                    map.insert(
                        "name".to_string(),
                        serde_json::Value::String("waybill-<masked>".to_string()),
                    );
                }
            }
            // m196: mask SHA256 / MD5 content hashes embedded inside
            // annotation `statement:` / `comment:` / `value:` JSON-in-
            // string values (chiefly the `evidence.occurrences[]` shape
            // in image-tier scans). These hashes are (a) noisy in golden
            // diffs — they rotate with any upstream re-publish of the
            // pinned image, adding drift with no regression-detection
            // signal, and (b) false-positive fodder for secret-scanners
            // (Kusari Inspector flagged `/etc/protocols` SHA256 as a
            // ProtocolsIO API key on PR #576). Masking eliminates both
            // classes of noise while preserving the shape and file paths
            // that make the annotation useful for regression detection.
            for key in ["statement", "comment", "value", "additionalContext"] {
                if let Some(v) = map.get_mut(key) {
                    if let Some(s) = v.as_str() {
                        let masked = mask_content_hashes_in_string(s);
                        if masked != s {
                            *v = serde_json::Value::String(masked);
                        }
                    }
                }
            }
            for (_, child) in map.iter_mut() {
                walk_mask(child);
            }
        }
        serde_json::Value::Array(arr) => {
            for child in arr.iter_mut() {
                walk_mask(child);
            }
        }
        // Issue #865: mask the document IRI wherever it appears, at the
        // string leaf, so this does not depend on enumerating the keys
        // that happen to carry one. The previous version keyed on
        // `spdxId` alone and left every relationship endpoint, annotation
        // subject and rootElement holding the real hash.
        //
        // #918 widened the guard. `SPDXRef-DocumentRoot-<BASE32>` is the SPDX
        // 2.3 spelling of the same content-addressed identity and contains no
        // `/spdx3/doc-`, so an m865-shaped guard skips it — which is exactly
        // what happened when the DocumentRoot mask was first added *inside*
        // this arm and silently never fired. Caught by verifying the
        // regenerated goldens before committing them, not by a test.
        serde_json::Value::String(s)
            if s.contains("/spdx3/doc-") || s.contains("SPDXRef-DocumentRoot-") =>
        {
            *v = serde_json::Value::String(mask_document_root_id(&mask_doc_prefix(s)));
        }
        _ => {}
    }
}

/// Replace 64-hex sha256 and 32-hex md5 values inside JSON-in-string
/// annotation payloads with a stable placeholder. Preserves the
/// enclosing structure (field names, paths, JSON braces) — only the
/// hex payload itself rotates.
pub(crate) fn mask_content_hashes_in_string(s: &str) -> String {
    // Only bother if the string plausibly contains `sha256` or `md5`
    // as a JSON field. Cheap prefilter avoids regex work on 99% of
    // annotations.
    if !s.contains("sha256") && !s.contains("md5") {
        return s.to_string();
    }
    // Field-scoped mask: `"sha256":"<64-hex>"` → `"sha256":"<masked-sha256>"`
    // (same for md5). Handles both inside JSON-in-string annotation
    // payloads and top-level JSON fields when the walker recurses.
    use std::sync::OnceLock;
    static SHA256_RE: OnceLock<regex::Regex> = OnceLock::new();
    static MD5_RE: OnceLock<regex::Regex> = OnceLock::new();
    let sha256_re = SHA256_RE.get_or_init(|| {
        regex::Regex::new(r#""sha256":"[0-9a-fA-F]{64}""#).expect("valid regex")
    });
    let md5_re = MD5_RE.get_or_init(|| {
        regex::Regex::new(r#""md5":"[0-9a-fA-F]{32}""#).expect("valid regex")
    });
    let a = sha256_re.replace_all(s, r#""sha256":"<masked-sha256>""#);
    let b = md5_re.replace_all(&a, r#""md5":"<masked-md5>""#);
    b.into_owned()
}

/// Replace every `/spdx3/doc-<opaque>` segment with
/// `/spdx3/doc-<masked>` so a stored golden survives per-scan
/// document-ID rotation.
///
/// Anchored on the full `/spdx3/doc-` namespace rather than a bare
/// `/doc-`: image scans contain real filesystem paths such as
/// `/usr/share/doc-base/findutils.findutils`, and a looser match
/// rewrites those into the golden as corrupted data. Caught by the
/// regeneration diff on `image-postgres16` — CDX and SPDX 2.3 moved
/// when only SPDX 3 should have.
///
/// Issue #865: this used to mask only the FIRST occurrence, and was only
/// ever called on values under the `spdxId` key. Relationship endpoints
/// (`from`, `to`), annotation `subject`s, `rootElement` and `suppliedBy`
/// all carry the same IRI and were left holding the real hash — so a
/// stored SPDX 3 golden referenced identifiers that appeared nowhere in
/// its own document, and any structural check on one was meaningless.
/// It also inflated every SPDX 3 diff, because an unmasked
/// content-addressed hash cascades on any content change.
/// #918 — `SPDXRef-DocumentRoot-<BASE32>` is content-addressed over the
/// document namespace, which is itself content-addressed over document
/// content INCLUDING the tool version. So it rotates on every release just
/// as the version string does, and masking the version alone would leave the
/// lane still drifting on every release — the exact problem this is meant to
/// end.
///
/// The SPDX 3 spelling of the same identity (`.../spdx3/doc-<hash>`) has been
/// masked since m865 for the same reason. This is its SPDX 2.3 counterpart,
/// which that milestone did not cover because SPDX 2.3 was not the format
/// that motivated it.
pub(crate) fn mask_document_root_id(s: &str) -> String {
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let re = RE.get_or_init(|| {
        #[allow(clippy::unwrap_used)]
        regex::Regex::new(r"SPDXRef-DocumentRoot-[A-Z2-7]{8,}").unwrap()
    });
    re.replace_all(s, "SPDXRef-DocumentRoot-<masked>").into_owned()
}

pub(crate) fn mask_doc_prefix(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(idx) = rest.find("/spdx3/doc-") {
        out.push_str(&rest[..idx]);
        out.push_str("/spdx3/doc-<masked>");
        let after = &rest[idx + 11..];
        // The opaque segment runs to the next `/`, or to a character
        // that cannot appear in it (quote, whitespace) when the IRI is
        // embedded in a larger string such as a JSON-in-string value.
        match after.find(|c: char| c == '/' || c == '"' || c.is_whitespace()) {
            Some(end) => rest = &after[end..],
            None => return out,
        }
    }
    out.push_str(rest);
    out
}
