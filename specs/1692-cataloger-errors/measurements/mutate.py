"""Spec 1692 mutations. Each: back up, mutate one place, run the named
tests, record which failed, restore with cp, confirm with cmp.

Usage: python3 -I -B mutate.py <out file> [M<n> ...]

Unit-test name filters run against the binary's own tests (`--bins`) and
each integration test file runs as its own command (a name filter and a
`--test` selector in one command are ANDed and can match nothing). A
mutation for which no test ran, or which does not compile, is an error.
"""
import filecmp
import os
import shutil
import subprocess
import sys

R = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", "..")) + "/"
S = R + "waybill-cli/src/"
E2E = ["--test", "cataloger_errors"]
M = [
    ("M1 a recoverable error is not recorded", S + "scan_fs/catalog/dispatch.rs",
     "                failures.push(failure(error.reason(), file));",
     "                let _ = failure(error.reason(), file);",
     ["a_recoverable_error_is_recorded"] + E2E),
    ("M2 a lost cataloger does not lower the root", S + "generate/cyclonedx/compositions.rs",
     "    if let Some(lowered) = coverage.root_lowered {",
     "    if let Some(lowered) = coverage.root_lowered.filter(|_| false) {",
     ["s1692_"] + E2E),
    ("M3 the inventory signal ignores a known gap", S + "generate/cyclonedx/compositions.rs",
     "ReasonCode::CatalogerInputUnsupported { ecosystems, .. } => s.named.extend(ecosystems.iter().cloned()),",
     "ReasonCode::CatalogerInputUnsupported { .. } => {}",
     ["s1692_"]),
    ("M4 the degraded-ecosystem arm is gone", S + "generate/cyclonedx/compositions.rs",
     "ReasonCode::CatalogerInputUnsupported { ecosystems, .. } | ReasonCode::CatalogerFailed { ecosystems, .. } => {\n                degraded.extend(ecosystems.iter().cloned());",
     "ReasonCode::CatalogerInputUnsupported { ecosystems, .. } | ReasonCode::CatalogerFailed { ecosystems, .. } => {\n                let _ = ecosystems;",
     ["s1692_"]),
    ("M5 the dispatcher continues after a fatal error", S + "scan_fs/catalog/dispatch.rs",
     "Err(error) if error.kind() == ErrorKind::Fatal => return Err(error),",
     "Err(error) if false && error.kind() == ErrorKind::Fatal => return Err(error),",
     ["a_fatal_"] + E2E),
    ("M6 cargo drops its divergence fact", S + "scan_fs/package_db/cargo.rs",
     "Ok(if divergences.is_empty() { output } else { output.with_fact(&DIVERGENCES, divergences) })",
     "{\n                    let _ = divergences;\n                    Ok(output)\n                }",
     E2E + ["--test", "divergent_purl_summary"]),
    ("M7 the record carries the error's message", S + "scan_fs/catalog/dispatch.rs",
     "let file = error.file().and_then(|path| relative_file(ctx.root, path));",
     "let file = Some(error.to_string());",
     E2E),
    ("M8 the record carries the absolute path", S + "scan_fs/catalog/dispatch.rs",
     "let file = error.file().and_then(|path| relative_file(ctx.root, path));",
     "let file = error.file().map(|path| path.display().to_string());",
     ["a_recoverable_error_is_recorded"] + E2E),
    ("M9 npm's v1-lockfile error is fatal", S + "scan_fs/package_db/npm/mod.rs",
     "Err(CatalogError::recoverable(Reason::UnsupportedLockfileVersion, error.to_string()).at(path.clone()))",
     "Err(CatalogError::fatal(Reason::UnsupportedLockfileVersion, &error).at(path.clone()))",
     E2E + ["--test", "polyglot_legacy_lockfile_robustness"]),
    ("M10 cargo's unsupported-lockfile error is recoverable", S + "scan_fs/package_db/cargo.rs",
     "Err(CatalogError::fatal(Reason::UnsupportedLockfileVersion, &error).at(path.clone()))",
     "Err(CatalogError::recoverable(Reason::UnsupportedLockfileVersion, error.to_string()).at(path.clone()))",
     E2E),
    ("M11 a failed registration is not recorded", S + "scan_fs/package_db/mod.rs",
     "    Ok((registry, failed.into_inner()))",
     "    let _ = failed;\n    Ok((registry, Vec::new()))",
     ["a_failed_registration_is_recorded"]),
    ("M12 graph completeness ignores a known gap", S + "generate/graph_completeness/mod.rs",
     "    if !gaps.is_empty() {\n        result.reason_codes.push(ReasonCode::CatalogerInputUnsupported {",
     "    if false && !gaps.is_empty() {\n        result.reason_codes.push(ReasonCode::CatalogerInputUnsupported {",
     ["s1692_"] + E2E),
    ("M13 SPDX 3 does not emit the row", S + "generate/spdx/v3_annotations.rs",
     "if let Some(record) = crate::scan_fs::catalog::failures::wire(scan.cataloger_failures) {",
     "if let Some(record) = crate::scan_fs::catalog::failures::wire(&[]) {",
     E2E),
    ("M14 the archive merge keeps the sub-scan's path", S + "scan_fs/archive/merge.rs",
     "        f.file = f.file.map(|file| mount.rel_str(&file));",
     "        f.file = f.file.take();",
     ["merge_applies_each_rule"] + E2E),
    ("M15 an undeclared fact is not recorded", S + "scan_fs/catalog/dispatch.rs",
     "                    failures.push(failure(Reason::UndeclaredFact, None));",
     "                    let _ = failure(Reason::UndeclaredFact, None);",
     ["an_undeclared_fact_is"]),
    ("M16 every loss is treated as a known gap", S + "scan_fs/catalog/mod.rs",
     "            Reason::UndeclaredFact | Reason::RegistrationFailed => false,",
     "            Reason::UndeclaredFact | Reason::RegistrationFailed => true,",
     ["s1692_", "records_are_ordered"]),
    ("M17 the known gap is treated as a failure", S + "scan_fs/catalog/mod.rs",
     "            Reason::UnsupportedLockfileVersion => true,",
     "            Reason::UnsupportedLockfileVersion => false,",
     ["s1692_"] + E2E),
    ("M18 a failure leaves graph completeness partial", S + "generate/graph_completeness/mod.rs",
     "        result.value = GraphCompletenessValue::Unknown;\n    }\n    result\n}\n\n/// Spec 1652 (FR-005, contracts/wire.md)",
     "        result.value = GraphCompletenessValue::Partial;\n    }\n    result\n}\n\n/// Spec 1652 (FR-005, contracts/wire.md)",
     ["s1692_"]),
    ("M19 a failed ecosystem is not made unknown", S + "generate/cyclonedx/compositions.rs",
     "            let assemblies = if signal.failed.contains(&key) {",
     "            let assemblies = if false && signal.failed.contains(&key) {",
     ["s1692_"]),
    ("M20 SPDX 3 keeps a lowered root complete", S + "generate/spdx/v3_relationships.rs",
     "        if root_iri == Some(from) && claims.root_lowered {",
     "        if false && root_iri == Some(from) && claims.root_lowered {",
     ["the_root_follows_its_own_record", "s1692_"] + E2E),
]
out = open(sys.argv[1], "a")
ONLY = sys.argv[2:]
for name, f, old, new, tests in M:
    if ONLY and name.split()[0] not in ONLY:
        continue
    bak = f + ".mutbak"
    shutil.copyfile(f, bak)
    t = open(f).read()
    assert t.count(old) == 1, (name, t.count(old))
    open(f, "w").write(t.replace(old, new))
    names = [x for i, x in enumerate(tests) if x != "--test" and (i == 0 or tests[i - 1] != "--test")]
    files = [tests[i + 1] for i, x in enumerate(tests) if x == "--test"]
    base = ["cargo", "nextest", "run", "-p", "waybill", "--no-fail-fast", "--color", "never"]
    runs = [base + ["--bins", n] for n in names] + [base + ["--test", x] for x in files]
    lines = []
    for cmd in runs:
        r = subprocess.run(cmd, cwd=R, capture_output=True, text=True)
        lines += (r.stdout + r.stderr).splitlines()
    built = not any(l.startswith("error: could not compile") for l in lines)
    ran = sum(int(l.split("]")[1].split()[0]) for l in lines if l.strip().startswith("Summary ["))
    fails = sorted({l.split(") ", 1)[1].strip() for l in lines if l.strip().startswith("FAIL [") and ") " in l})
    summ = [l.strip() for l in lines if l.strip().startswith("Summary [")]
    shutil.copyfile(bak, f)
    assert filecmp.cmp(bak, f, shallow=False)
    os.remove(bak)
    assert built, f"{name}: the mutation does not compile"
    assert ran > 0, f"{name}: no test ran"
    assert len(summ) == len(runs), f"{name}: {len(runs)} commands, {len(summ)} summaries"
    out.write(f"== {name}\n   tests run={ran}; {' | '.join(summ)}\n")
    for x in fails:
        out.write(f"   FAILED: {x}\n")
    if not fails:
        out.write("   SURVIVED\n")
    out.write("   reverted (cp + cmp)\n")
    out.flush()
out.write("done\n")
