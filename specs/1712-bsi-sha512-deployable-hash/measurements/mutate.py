"""Spec 1712 T024: mutations, each applied alone, each run against the test named.

Run from the repository root: python3 -I -B specs/1712-bsi-sha512-deployable-hash/measurements/mutate.py
Each file is backed up with a copy and restored with a copy (never git), then
compared byte for byte. A mutation is killed when its test fails.
"""
import filecmp, shutil, subprocess, sys

T = "bsi_sha512_deployable_hash"
H = "corpus_harness_self_tests"
MUTATIONS = [
    ("a", "a builder drops the SHA-512", "waybill-cli/src/scan_fs/binary/entry.rs", 0,
     "        hashes: digests.hashes(),\n", "        hashes: digests.hashes()[..1].to_vec(),\n",
     T, "s1712_us1_every_file_component_carries_both_digests"),
    ("b", "the SHA-512 is computed from the hex SHA-256", "waybill-cli/src/scan_fs/binary/entry.rs", 0,
     'sha512: format!("{:x}", Sha512::digest(bytes))', 'sha512: format!("{:x}", Sha512::digest(sha256_hex(bytes).as_bytes()))',
     T, "s1712_us1_every_file_component_carries_both_digests"),
    ("c", "the file tier omits it", "waybill-cli/src/scan_fs/file_tier/mod.rs", 0,
     "self.sha512_hex.as_deref().and_then(", "None::<&str>.and_then(",
     T, "s1712_us1_every_file_component_carries_both_digests"),
    ("d", "the profile is ignored (CycloneDX)", "waybill-cli/src/generate/cyclonedx/mod.rs", 0,
     "bsi: scan.profile == Some(crate::generate::bsi::Profile::BsiTr03183),", "bsi: false,",
     T, "s1712_us2_profile_places_each_file_components_hash"),
    ("e", "placement emitted without the profile", "waybill-cli/src/generate/cyclonedx/builder.rs", 0,
     "let deployable = if self.config.bsi {", "let deployable = if true {",
     T, "s1712_us2_no_profile_no_placement_and_spdx23_unchanged"),
    ("f", "the distribution hash is the SHA-256", "waybill-cli/src/generate/bsi.rs", 0,
     "h.algorithm == HashAlgorithm::Sha512", "h.algorithm == HashAlgorithm::Sha256",
     T, "s1712_us2_profile_places_each_file_components_hash"),
    ("g", "a placement on a non-file component", "waybill-cli/src/generate/bsi.rs", 0,
     "    } else {\n        return None;\n    };", "    } else {\n        DeployableKind::Package\n    };",
     T, "s1712_us2_no_placement_on_lockfile_packages"),
    ("h", "an SPDX 3 file for file-tier components", "waybill-cli/src/generate/spdx/v3_document.rs", 0,
     "if d.kind != crate::generate::bsi::DeployableKind::Package {", "if false {",
     T, "s1712_us2_profile_places_each_file_components_hash"),
    ("i", "`url` not percent-encoded", "waybill-cli/src/generate/bsi.rs", 0,
     "Some(Deployable { url: iri_path(&path), path,", "Some(Deployable { url: path.clone(), path,",
     T, "s1712_us2_profile_places_each_file_components_hash"),
    ("j", "C262 missing (CycloneDX)", "waybill-cli/src/generate/cyclonedx/metadata.rs", 0,
     "if let Some(name) = profile {", "if let Some(name) = None::<&str> {",
     T, "s1712_us2_profile_places_each_file_components_hash"),
    ("k", "I17's SHA-512 check removed", "waybill-cli/tests/corpus_harness_195/invariants/checks/file_hash_present.rs", 0,
     '_ => note(KIND_SHA512_MISSING, format!("{} {} sha512={:?}", f.fmt, f.purl, f.sha512)),', "_ => {}",
     H, "a_missing_repeated_or_differing_sha512_fails"),
]

def run(test_bin, name):
    p = subprocess.run(["cargo", "nextest", "run", "-p", "waybill", "--test", test_bin, "--color", "never",
                        "--no-fail-fast", "-E", f"test(/{name}/)"], capture_output=True, text=True)
    out = p.stdout + p.stderr
    summary = [l.strip() for l in out.splitlines() if "Summary [" in l]
    return p.returncode, summary[-1] if summary else "(no summary: " + "; ".join(l for l in out.splitlines() if "error" in l)[:300] + ")"

only = set(sys.argv[1:])
for mid, what, path, idx, old, new, test_bin, test in MUTATIONS:
    if only and mid not in only:
        continue
    src = open(path).read()
    n = src.count(old)
    assert n >= 1, (mid, "anchor not found")
    backup = path + ".mutate-bak"
    shutil.copyfile(path, backup)
    pos = -1
    for _ in range(idx + 1):
        pos = src.index(old, pos + 1)
    open(path, "w").write(src[:pos] + new + src[pos + len(old):])
    try:
        code, summary = run(test_bin, test)
    finally:
        shutil.copyfile(backup, path)
    assert filecmp.cmp(backup, path, shallow=False), (mid, "restore failed")
    __import__("os").remove(backup)
    print(f"({mid}) {what}: {'KILLED' if code != 0 else 'SURVIVED'} by {test_bin}::{test} | {summary}", flush=True)
