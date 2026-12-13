"""Spec 1954 T019 (SC-005): mutations of the new logic only.

Per the maintainer's guidance (memory: mutate only what changes), this covers
the refusal, the annotation-map check, the category methods, the phase
mappings, `--tier`, the catalog test in both directions, the setter guard,
and the conversions whose shape changed (prefix checks that became variant
lists, and a sort key). One-for-one type changes pinned by existing tests
and documents are not mutated.

Spec 1723's runner: exact-string edits (each must occur once), files restored
by copy and checked byte for byte; a mutation is killed when nextest reports
a failed test or the build fails. Run from the repository root:

    python3 -I -B specs/1954-component-value-types/measurements/mutate.py [ids...]
"""
import filecmp
import glob
import os
import re
import shutil
import subprocess
import sys
import tempfile

C = "waybill-common/src/"
S = "waybill-cli/src/"
V = "waybill_common::types::vocab"

MUTATIONS = [
    # The refusal (FR-003, FR-008).
    ("f1", "FromStr accepts any unknown text as the first value", [
        (C + "types/vocab.rs", "                    _ => Err(UnknownValue { vocabulary: $key, value: s.to_string(), expected: Self::TEXTS }),",
         "                    _ => Ok(Self::ALL[0]),")]),
    ("f2", "one value's text changed (C16 `high`)", [
        (C + "types/vocab.rs", '        High => "high",', '        High => "hi",')]),
    # The annotation-map check (FR-004, FR-011).
    ("m1", "extra_annotations deserialised without the check", [
        (C + "resolution.rs", '''        skip_serializing_if = "std::collections::BTreeMap::is_empty",
        deserialize_with = "crate::types::vocab::deserialize_annotations"''', '''        skip_serializing_if = "std::collections::BTreeMap::is_empty"''')]),
    ("m2", "a non-string mechanism passes", [
        (C + "types/vocab.rs", "        let text = value.as_str().ok_or_else(|| {", "        let Some(text) = value.as_str() else { return Ok(map) };\n        let _unused = value.as_str().ok_or_else(|| {")]),
    ("m3", "a custom key is refused", [
        (C + "types/vocab.rs", "    if let Some(value) = map.get(SourceMechanism::KEY) {", "    if map.keys().any(|k| !k.starts_with(\"waybill:\")) {\n        return Err(serde::de::Error::custom(\"unknown key\"));\n    }\n    if let Some(value) = map.get(SourceMechanism::KEY) {")]),
    # Category methods and mappings.
    ("c1", "is_binary: cargo-auditable moved to non-binary", [
        (C + "types/vocab.rs", "    pub const fn is_binary(self) -> bool {\n        match self {\n            EvidenceKind::CargoAuditable\n            | EvidenceKind::DynamicLinkage",
         "    pub const fn is_binary(self) -> bool {\n        match self {\n            EvidenceKind::CargoAuditable => false,\n            EvidenceKind::DynamicLinkage")]),
    ("c2", "is_archive_file: ipk-file moved to installed", [
        (C + "types/vocab.rs", "            EvidenceKind::RpmFile | EvidenceKind::IpkFile => true,", "            EvidenceKind::RpmFile => true,\n            EvidenceKind::IpkFile => false,")]),
    ("c3", "binary_kind_technique: dynamic-linkage given manifest analysis", [
        (S + "scan_fs/binary/mod.rs", "        EmbeddedVersionString | SymbolFingerprint | DynamicLinkage | EmbeddedSourcePath => Some(BinaryAnalysis),\n        CargoAuditable",
         "        EmbeddedVersionString | SymbolFingerprint | EmbeddedSourcePath => Some(BinaryAnalysis),\n        DynamicLinkage | CargoAuditable")]),
    ("c4", "cdx_phase: deployed gives post-build", [
        (C + "types/vocab.rs", '            SbomTier::Deployed => Some("operations"),', '            SbomTier::Deployed => Some("post-build"),')]),
    ("c5", "spdx3_sbom_type: build gives none", [
        (C + "types/vocab.rs", '''        match self {
            SbomTier::Design => Some("design"),
            SbomTier::Source => Some("source"),
            SbomTier::Build => Some("build"),''', '''        match self {
            SbomTier::Design => Some("design"),
            SbomTier::Source => Some("source"),
            SbomTier::Build => None,''')]),
    ("c6", "sbom edit's text form loses its runtime arm", [
        (S + "generate/lifecycle_phases.rs", '    if tier == "runtime" {\n        return Some("runtime");\n    }\n', "")]),
    ("t1", "--tier=source-and-binary also keeps analyzed", [
        (S + "cli/scan_cmd.rs", f"        TierMode::SourceAndBinary => tier == Some({V}::SbomTier::Source),",
         f"        TierMode::SourceAndBinary => tier == Some({V}::SbomTier::Source) || tier == Some({V}::SbomTier::Analyzed),")]),
    # The catalog test, both directions (FR-007).
    ("k1", "a value added to a type alone", [
        (C + "types/vocab.rs", '        Upx => "upx",', '        Upx => "upx",\n        Upx2 => "waybill-fixture-upx2",')]),
    ("k2", "a value removed from a row alone (C15 `none`)", [
        ("docs/reference/sbom-format-mapping.md", "No native field. **Values:** `upx`, `none`.", "No native field. **Values:** `upx`.")]),
    # The setter guard.
    ("g1", "a reader writes the key raw", [
        (S + "scan_fs/package_db/bazel.rs", '    waybill_common::types::vocab::set_source_mechanism(&mut extra_annotations, waybill_common::types::vocab::SourceMechanism::BazelHttpArchive);', '    extra_annotations.insert("waybill:source-mechanism".to_string(), serde_json::json!("bazel-http-archive"));')]),
    # Conversions whose shape changed.
    ("s1", "compile candidates: externalproject ranked with fetchcontent", [
        (S + "scan_fs/package_db/cmake.rs", f"                Some({V}::SourceMechanism::CmakeExternalproject) => (1, RuleKind::Fetch),",
         f"                Some({V}::SourceMechanism::CmakeExternalproject) => (0, RuleKind::Fetch),")]),
    ("s2", "fetch attach: plain cmake-fetchcontent not a declaration", [
        (S + "scan_fs/cmake_fetch_attach.rs", f"            {V}::SourceMechanism::CmakeFetchcontent\n                | ", "            ")]),
    ("s3", "CMake fetches: externalproject not a fetch", [
        (S + "scan_fs/package_db/cmake/fetches.rs", f"                    | {V}::SourceMechanism::CmakeFetchcontentUrl\n                    | {V}::SourceMechanism::CmakeExternalproject",
         f"                    | {V}::SourceMechanism::CmakeFetchcontentUrl")]),
    ("s4", "test scope: a package config is not an installed library", [
        (S + "scan_fs/test_scope.rs", f"        Some({V}::SourceMechanism::PkgConfig | {V}::SourceMechanism::CmakePackageVersion | {V}::SourceMechanism::CmakePackageConfig)",
         f"        Some({V}::SourceMechanism::PkgConfig | {V}::SourceMechanism::CmakePackageVersion)")]),
    ("s5", "library identity: the record mechanism no longer filtered", [
        (S + "scan_fs/library_identity.rs", ".filter(|m| RECORD_MECHANISMS.contains(m)).map(", ".map(")]),
]


def subset():
    keys = ["cmake", "installed_lib", "library_identity", "tier_filter", "mapping_doc", "lifecycle", "sbom_edit", "therock",
            "test_scope", "bazel", "listed_binary", "llvm_runtime"]
    stems = set()
    for f in glob.glob("waybill-cli/tests/*.rs"):
        stem = os.path.basename(f)[:-3]
        if any(k in stem for k in keys):
            stems.add(stem)
    stems |= {"cdx_regression", "spdx_regression", "spdx3_regression"}
    return "kind(bin) | kind(lib) | binary(/^(" + "|".join(sorted(stems)) + ")$/)"


SUBSET = subset()


def run_suite(full=False):
    cmd = ["cargo", "nextest", "run", "--workspace", "--no-fail-fast", "--color", "never"]
    if not full:
        cmd += ["-E", SUBSET]
    p = subprocess.run(cmd, capture_output=True, text=True)
    out = p.stdout + p.stderr
    failed = sorted(set(re.findall(r"^\s+(?:FAIL|SIGABRT|SIGSEGV) \[[^\]]+\] \([^)]*\) (\S+ \S+)\s*$", out, re.M)))
    summary = [l.strip() for l in out.splitlines() if l.strip().startswith("Summary [")]
    counts = re.findall(r"tests? run: (\d+) passed(?: \(\d+ slow\))?, (\d+) failed", out)
    compiled = "error[" not in out and "could not compile" not in out
    return compiled, failed, (summary[-1] if summary else ""), (int(counts[-1][1]) if counts else 0)


def main():
    wanted = set(sys.argv[1:])
    all_mutations = MUTATIONS
    backup_dir = tempfile.mkdtemp(prefix="s1723-mutate-")
    print("subset:", SUBSET, flush=True)
    rows = []
    for mid, what, edits in all_mutations:
        if wanted and mid not in wanted:
            continue
        files = sorted({f for f, _, _ in edits})
        sources = {f: open(f).read() for f in files}
        if any(sources[f].count(old) != 1 for f, old, _ in edits):
            print(f"({mid}) {what}: ANCHOR NOT UNIQUE", flush=True)
            rows.append((mid, "ANCHOR NOT UNIQUE"))
            continue
        backups = {}
        for f in files:
            backups[f] = os.path.join(backup_dir, f.replace("/", "_"))
            shutil.copyfile(f, backups[f])
        mutated = dict(sources)
        for f, old, new in edits:
            mutated[f] = mutated[f].replace(old, new)
        for f in files:
            open(f, "w").write(mutated[f])
        try:
            compiled, failed, summary, n_failed = run_suite()
            if n_failed == 0 and compiled:
                print(f"({mid}) survived the subset; running the whole workspace", flush=True)
                compiled, failed, summary, n_failed = run_suite(full=True)
        finally:
            for f in files:
                shutil.copyfile(backups[f], f)
                assert filecmp.cmp(backups[f], f, shallow=False), f"{f} not restored"
        verdict = "killed" if n_failed > 0 else ("killed (did not compile)" if not compiled else "SURVIVED")
        rows.append((mid, verdict))
        print(f"({mid}) {what}: {verdict}; {summary}", flush=True)
        for t in failed[:15]:
            print("     ", t, flush=True)
    compiled, failed, summary, n_failed = run_suite()
    print(f"restored tree: {summary} (failed {n_failed})")
    survivors = [r for r in rows if not r[1].startswith("killed")]
    print(f"{len(rows) - len(survivors)} of {len(rows)} mutations killed")
    return 1 if survivors or n_failed else 0


if __name__ == "__main__":
    sys.exit(main())
