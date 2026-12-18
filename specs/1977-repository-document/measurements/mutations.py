#!/usr/bin/env python3
"""Spec 1977 (T042): each decision point, broken one at a time, must fail a
test. Run from the repository root with `python3 -I -B`; it edits one file,
runs the named tests (the unit tests and `repository_document`), then
restores the file byte for byte (plain copy, mtime touched so cargo
rebuilds).

    mutations.py <log> [ids...]
"""
import os
import re
import shutil
import subprocess
import sys
import time

SEL = "waybill-cli/src/generate/root_selector.rs"
REPO = "waybill-cli/src/scan_fs/repository/mod.rs"
CLEAN = "waybill-cli/src/scan_fs/repository/clean.rs"
KNOWN = "waybill-cli/src/scan_fs/package_db/licence_files/known.rs"
CHECKOUT = "waybill-cli/src/scan_fs/package_db/cargo/git_checkout.rs"
CARGO = "waybill-cli/src/scan_fs/package_db/cargo.rs"
CONTAIN = "waybill-cli/src/scan_fs/package_db/git_submodule/contain.rs"
DOCS = "waybill-cli/src/scan_fs/archive/documents.rs"
DETECT = "waybill-cli/src/scan_fs/archive/detect.rs"
PASSES = "waybill-cli/src/cli/command_passes.rs"

M = [
    # The subject: the placeholder's place, and only it.
    ("m01", SEL, "        result.subject = ResolvedRootSubject::Repository(Box::new(repo.clone()));", "        let _ = repo;", "test(us1_)"),
    ("m02", SEL, "            result.heuristic = Some(RootSelectionHeuristic::RepositoryCheckout);", "", "test(us1_a_clean)"),
    ("m03", REPO, "    if !matches!(selection.subject, ResolvedRootSubject::SyntheticPlaceholder { .. }) {\n        return None;\n    }", "", "test(us1_the_rule) | test(us2_a_project)"),
    ("m04", REPO, "        Ok(Some(top)) if top == canonical => {}", "        Ok(Some(_)) => {}", "test(us1_the_rule)"),
    ("m05", REPO, "        Ok(()) if differences.is_empty() => CheckoutState::Clean { commit },", "        Ok(()) => CheckoutState::Clean { commit },", "test(us1_a_modified) | test(us1_an_untracked)"),
    ("m06", REPO, "        (Some(url), Some(reference)) => (RepositorySubject::new(Some(url), i.root, reference), SourceCheckout::Operator),",
     "        (Some(_url), Some(_reference)) => (None, SourceCheckout::Operator),", "test(us1_repo_and_git_ref)"),
    # The clean verdict.
    ("m07", CLEAN, "            if hashes.get(i).map(|h| *h != e.oid.as_bytes()).unwrap_or(true) {", "            if hashes.get(i).map(|_| false).unwrap_or(true) {", "test(s1977_the_controls) | test(us1_a_modified)"),
    ("m08", CLEAN, "            if ignored.contains(c.as_slice()) {\n                continue;\n            }", "", "test(s1977_the_controls) | test(us1_an_untracked)"),
    ("m09", CLEAN, "        if head.as_deref().ok() != Some(e.oid.as_str()) {", "        if false {", "test(s1977_the_controls)"),
    ("m10", CLEAN, "            if mode_matters && (e.mode == \"100755\") != is_executable(&meta) {", "            if false {", "test(s1977_mode_and_symlink)"),
    ("m11", CLEAN, "        if target != blob {", "        if false {", "test(s1977_mode_and_symlink)"),
    # The licence.
    ("m12", REPO, "        if let [only] = i.root_licences {", "        if let [only, ..] = i.root_licences {", "test(us2_several)"),
    ("m13", KNOWN, "        if hex(&Sha256::digest(body.as_bytes())) != *hash {", "        if hex(&Sha256::digest(body.as_bytes())).is_empty() {", "test(known::) | test(us2_a_text)"),
    ("m14", KNOWN, "        if !after.is_empty() && !(*id == \"Apache-2.0\" && after.starts_with(APACHE_APPENDIX)) {", "        if false {", "test(known::)"),
    ("m15", KNOWN, "        preamble_ok(text, start)\n", "        true\n", "test(known::)"),
    # The checkout and its commit.
    ("m16", CHECKOUT, "            if dir.join(\".cargo-ok\").exists() && resolve_head(&dir).as_deref() == Some(commit) {",
     "            if dir.join(\".cargo-ok\").exists() {", "test(us5_)"),
    ("m17", CHECKOUT, "            if dir.join(\".cargo-ok\").exists() && resolve_head(&dir).as_deref() == Some(commit) {",
     "            if resolve_head(&dir).as_deref() == Some(commit) {", "test(us5_)"),
    ("m18", CARGO, "                if ctx.scan_mode == crate::scan_fs::ScanMode::Path {", "                if true {", "test(us5_)"),
    # Submodule containment.
    ("m19", CONTAIN, "            if os.is_empty() {\n                every_path_owned = false;\n                break;\n            }", "            if os.is_empty() {\n                continue;\n            }", "test(us3_)"),
    ("m20", PASSES, "    Step::Pass(&SUBMODULE_FILES),\n", "", "test(us3_)"),
    # The document rule.
    ("m21", DOCS, "    if names.contains(\"[Content_Types].xml\") && OOXML_MAIN_PARTS.iter().any(|p| names.contains(p)) {",
     "    if names.contains(\"[Content_Types].xml\") {", "test(us4_) | test(archive::documents)"),
    ("m22", DOCS, "    if first.name() != \"mimetype\" || first.compression() != zip::CompressionMethod::Stored {", "    if first.name() != \"mimetype\" {", "test(archive::documents)"),
    ("m23", DOCS, "    head.starts_with(ODF_MIMETYPE_PREFIX)", "    true", "test(us4_) | test(archive::documents)"),
    ("m24", DETECT, "        ArchiveKind::Zip if super::documents::is_document(path) => None,\n", "", "test(us4_)"),
]

SUMMARY = re.compile(r"^ +Summary \[.*\] (\d+) tests? run: (\d+) passed(?: \(\d+ (?:slow|leaky)\))*(?:, (\d+) failed)?", re.M)


def run(log, mid, path, old, new, filt):
    src = open(path).read()
    if src.count(old) != 1:
        return f"{mid} SKIP old text found {src.count(old)} times"
    backup = path + ".mutation-backup"
    shutil.copyfile(path, backup)
    try:
        open(path, "w").write(src.replace(old, new))
        r = subprocess.run(
            ["cargo", "nextest", "run", "-p", "waybill", "--bins", "--test", "repository_document",
             "--no-fail-fast", "--color", "never", "-E", filt],
            capture_output=True, text=True,
        )
        out = r.stdout + r.stderr
        log.write(f"===== {mid} {path}\n{out[-3000:]}\n")
        if "error[E" in out or "could not compile" in out:
            return f"{mid} COMPILE-ERROR"
        m = SUMMARY.search(out)
        if not m:
            return f"{mid} NO-SUMMARY"
        ran, failed = int(m.group(1)), int(m.group(3) or 0)
        if ran == 0:
            return f"{mid} RAN-NOTHING"
        return f"{mid} {'KILLED' if failed else 'SURVIVED'} ({failed} of {ran} failed)"
    finally:
        shutil.copyfile(backup, path)
        os.remove(backup)
        os.utime(path, None)


def main(log_path, only):
    with open(log_path, "w") as log:
        for mid, path, old, new, filt in M:
            if only and mid not in only:
                continue
            print(run(log, mid, path, old, new, filt), flush=True)
            time.sleep(1)


if __name__ == "__main__":
    main(sys.argv[1], set(sys.argv[2:]))
