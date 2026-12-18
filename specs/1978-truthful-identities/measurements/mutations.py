#!/usr/bin/env python3
"""Spec 1978 (T042): each decision point, broken one at a time, must fail a
test. Run from the repository root with `python3 -I -B`; it edits one file,
runs the named tests (the unit tests and `truthful_identities`), then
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

PDB = "waybill-cli/src/scan_fs/package_db"
GATE = "waybill-cli/src/scan_fs/registry.rs"
DR = f"{PDB}/pip/direct_reference.rs"
REQ = f"{PDB}/pip/requirements_txt.rs"
PIP = f"{PDB}/pip/mod.rs"
VARS = f"{PDB}/gradle/variables.rs"
STATIC = f"{PDB}/gradle/static_parser.rs"
KTS = f"{PDB}/kotlin_dsl/build_script.rs"
DART = f"{PDB}/dart.rs"
NPM = f"{PDB}/npm/source.rs"
NAMES = f"{PDB}/name_validation.rs"
TPL = f"{PDB}/templates.rs"

M = [
    # The registry check.
    ("g1", GATE, "        && !NON_REGISTRY_QUALIFIERS.iter().any(|q| purl.qualifier(q).is_some())\n", "",
     "test(registry::) | test(us1_archive) | test(us2_a_git)"),
    ("g2", GATE, '        "npm" | "pypi" | "pub" => from_public_registry(purl, source_type),', '        "npm" | "pypi" | "pub" => true,',
     "test(registry::) | test(us1_) | test(us2_)"),
    # pip: the name and its fallback.
    ("p1", DR, "        return Some(Reference::Archive(raw.to_string()));", "        return None;",
     "test(direct_reference::) | test(us1_)"),
    ("p2", DR, "            return Some((parts[0].to_string(), parts[1].to_string()));", "            return None;",
     "test(direct_reference::) | test(us1_archive)"),
    ("p3", DR, '    pypi_with(name, None, "vcs_url", &location)', '    pypi_with(name, rev, "vcs_url", url)',
     "test(direct_reference::) | test(us1_a_named_vcs)"),
    ("p4", DR, "        if let Some(kind) = forge::forge_type(&host.to_ascii_lowercase()) {",
     "        if let Some(kind) = forge::forge_type(&host.to_ascii_lowercase()).filter(|_| false) {",
     "test(direct_reference::) | test(us1_an_unnamed_vcs)"),
    ("p5", REQ, "    if own_project(&base, &root).as_deref() == Some(target.as_path()) {\n        return PathTarget::OwnProject;\n    }\n", "",
     "test(us1_)"),
    ("p6", PIP, "                main.depends.push(link.target.clone());", "",
     "test(us1_a_path_line)"),
    # Gradle: the resolution order and the unresolved fallback.
    ("v1", VARS, '        let mut layers = vec![definitions(&read(build_file)), properties(&read(&project.join("gradle.properties")))];',
     '        let mut layers = vec![properties(&read(&project.join("gradle.properties"))), definitions(&read(build_file))];',
     "test(variables::) | test(us3_)"),
    ("v2", STATIC, "            Err(var) => (String::new(), Some(var)),", "            Err(_) => (v.trim().to_string(), None),",
     "test(us3_)"),
    ("v3", KTS, "                        Err(var) => {\n                            version.clear();\n                            entry.unresolved_version = Some(var);\n                        }",
     "                        Err(_) => {}", "test(us3_) | test(kotlin_dsl::)"),
    ("v4", STATIC, "        let (group, artifact) = match (scope.expand(g.trim()), scope.expand(a.trim())) {",
     "        let (group, artifact) = match (Ok::<String, String>(g.trim().to_string()), Ok::<String, String>(a.trim().to_string())) {",
     "test(us3_)"),
    ("v5", STATIC, 'Regex::new(r#"(?m)(?:^|[{;])\\s*(implementation', 'Regex::new(r#"(?m)^\\s*(implementation',
     "test(us3_) | test(static_parser::)"),
    # Dart: the lock's version.
    ("d1", DART, '            let version = if version.is_empty() { "0.0.0".to_string() } else { version };',
     '            let version = if version.is_empty() || true { "0.0.0".to_string() } else { version };',
     "test(us5_) | test(dart::)"),
    ("d2", DART, '            let at = if version.is_empty() { String::new() } else { format!("@{version}") };',
     "            let at = String::new();", "test(us5_) | test(dart::)"),
    # npm: git and local identities.
    ("n1", NPM, '            return Source::Git { url: format!("https://{host}/{repo}.git"), commit: commit_of(commit) };',
     "            return Source::Registry;", "test(npm::source::) | test(us2_)"),
    ("n2", NPM, "    let specifier = v.contains(':') || v.contains('/') || v.contains('#');", "    let specifier = false;",
     "test(npm::source::) | test(us2_)"),
    ("n3", NPM, '            let purl = build(name, version)?.with_qualifier("vcs_url", &location).ok()?;',
     "            let _ = &location;\n            let purl = build(name, version)?;", "test(npm::source::) | test(us2_)"),
    ("n4", NPM, "    entries.retain(|e| !(is_local(e) && projects.contains(&e.name)));\n", "",
     "test(us2_)"),
    # Templates: the marker and what a template takes with it.
    ("t1", NAMES, '    if s.contains("{{") && s.contains("}}") {', "    if false {",
     "test(name_validation::) | test(us4_)"),
    ("t2", TPL, "                    || (s.parent() == Some(dir.as_path()) && crate::scan_fs::lock_scope::is_lockfile(&s.to_string_lossy()))",
     "                    || false", "test(templates::) | test(us4_)"),
    ("t3", TPL, "            if e.purl.ecosystem() != eco || real_dirs.contains(&(dir.clone(), eco.clone())) {",
     "            if e.purl.ecosystem() != eco {", "test(templates::) | test(us4_)"),
    # Added after the first run (mutations.md): the root order Gradle uses,
    # the template gemspec chosen by its marker, and a marked entry always
    # removed.
    ("v6", VARS, '                layers.push(properties(&read(&root.join("gradle.properties"))));\n                let mut root_defs = HashMap::new();\n                for f in ["build.gradle", "build.gradle.kts"] {\n                    root_defs.extend(definitions(&read(&root.join(f))));\n                }\n                layers.push(root_defs);',
     '                let mut root_defs = HashMap::new();\n                for f in ["build.gradle", "build.gradle.kts"] {\n                    root_defs.extend(definitions(&read(&root.join(f))));\n                }\n                layers.push(root_defs);\n                layers.push(properties(&read(&root.join("gradle.properties"))));',
     "test(variables::) | test(us3_)"),
    ("t4", TPL, "            if let Some(found) = specs.iter().find(|p| holds_marker(p)).or(specs.first()) {",
     "            if let Some(found) = specs.first() {", "test(templates::) | test(us4_)"),
    ("t5", TPL, "        if template_marker(&e.name).is_some() || e.purl.namespace().and_then(template_marker).is_some() {\n            return false;\n        }\n", "",
     "test(templates::) | test(us4_)"),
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
            ["cargo", "nextest", "run", "-p", "waybill", "--lib", "--bins", "--test", "truthful_identities",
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
