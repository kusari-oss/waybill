"""Spec 1696 mutations. Each: back up, mutate, run the named tests, record
which failed, restore with cp, confirm with cmp.

Usage: python3 -I -B mutate.py <out file> [M<n> ...]

Unit-test name filters run against the binary's own tests (`--bins`) and
each integration test file runs as its own command (a name filter and a
`--test` selector in one command are ANDed and can match nothing). A
mutation for which no test ran, or which does not compile, is an error.
An edit is `(old, new)` or a list of them, all in one file.
"""
import filecmp
import os
import shutil
import subprocess
import sys

R = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", "..")) + "/"
S = R + "waybill-cli/src/scan_fs/"
CAT = S + "catalog/"
PDB = S + "package_db/"
U = ["scan_fs::catalog::", "catalog_tests"]
T = ["--test", "os_readers_on_trait"]
ALL = U + T

READS = "    fn reads_claims(&self) -> bool {\n        true\n    }"
NO_READS = "    fn reads_claims(&self) -> bool {\n        false\n    }"
OS_OUT = "Ok(crate::scan_fs::catalog::CatalogOutput::from_entries(entries).with_os_claims(claims))"
NO_OUT = "{ let _ = claims; Ok(crate::scan_fs::catalog::CatalogOutput::from_entries(entries)) }"


def unreadable(message, at):
    return (
        "                return Err(crate::scan_fs::catalog::CatalogError::recoverable(\n"
        "                    crate::scan_fs::catalog::Reason::UnreadableInput,\n"
        f"                    {message},\n"
        "                )\n"
        f"                .at({at}));"
    )


SWALLOW = "                let _ = e;\n                return Ok(crate::scan_fs::catalog::CatalogOutput::default());"

M = [
    ("M1 maven does not read claims", PDB + "maven.rs", READS, NO_READS, ALL),
    ("M2 go_binary does not read claims", PDB + "go_binary.rs", READS, NO_READS, ALL),
    ("M3 a claims reader is admitted with a claiming cataloger after it", CAT + "inputs.rs",
     ".then(|| catalogers[position + 1..].iter().find(|c| c.claims() != ClaimKind::None))",
     ".then(|| catalogers[position + 1..].iter().find(|c| c.claims() != ClaimKind::None && false))", ALL),
    ("M4 OS claims do not reach the OS set", CAT + "dispatch.rs",
     "claims.os.extend(std::mem::take(&mut output.os_claims));",
     "let _ = std::mem::take(&mut output.os_claims);", ALL),
    ("M5 other claims reach the OS set too", CAT + "dispatch.rs",
     "claims.all.extend(std::mem::take(&mut output.claims));",
     "claims.os.extend_from(&output.claims);\n                claims.all.extend(std::mem::take(&mut output.claims));", ALL),
    ("M6 OS claims do not reach the shared set", CAT + "dispatch.rs",
     "claims.all.extend_from(&output.os_claims);", "", ALL),
    ("M7 a lost claiming cataloger is not recorded against a reader", CAT + "dispatch.rs",
     "if producer.claims() != ClaimKind::None && without_it && !without.contains(&producer_id) {",
     "if false && producer.claims() != ClaimKind::None && without_it && !without.contains(&producer_id) {", ALL),
    ("M8 a lost cataloger that does not claim is recorded against a reader", CAT + "dispatch.rs",
     "if producer.claims() != ClaimKind::None && without_it && !without.contains(&producer_id) {",
     "if without_it && !without.contains(&producer_id) {", ALL),
    ("M9 undeclared claims are accepted", CAT + "dispatch.rs",
     "if output.undeclared_claims(cataloger.claims()) {",
     "if false && output.undeclared_claims(cataloger.claims()) {", U),
    ("M10 a cataloger that does not read claims is handed them", CAT + "dispatch.rs",
     "let seen: &PathClaims = if cataloger.reads_claims() { &claims.all } else { PathClaims::none() };",
     "let seen: &PathClaims = &claims.all;", U),
    ("M11 a claims reader is handed the OS claims only", CAT + "dispatch.rs",
     "let seen: &PathClaims = if cataloger.reads_claims() { &claims.all } else { PathClaims::none() };",
     "let seen: &PathClaims = if cataloger.reads_claims() { &claims.os } else { PathClaims::none() };", ALL),
    ("M12 dpkg returns no claims", PDB + "dpkg.rs", OS_OUT, NO_OUT, T),
    ("M13 apk returns no claims", PDB + "apk.rs", OS_OUT, NO_OUT, T),
    ("M14 pacman returns no claims", PDB + "alpm.rs", OS_OUT, NO_OUT, T),
    ("M15 rpm returns no claims", PDB + "rpm.rs", OS_OUT, NO_OUT, T),
    ("M16 opkg returns no claims", PDB + "opkg.rs",
     "crate::scan_fs::catalog::CatalogOutput::from_entries(entries).with_os_claims(claims);",
     "{ let _ = claims; crate::scan_fs::catalog::CatalogOutput::from_entries(entries) };", T),
    ("M17 the ipk reader returns no claims", PDB + "ipk_file.rs",
     "Ok(crate::scan_fs::catalog::CatalogOutput::default().with_claims(claims))",
     "{ let _ = claims; Ok(crate::scan_fs::catalog::CatalogOutput::default()) }", T),
    ("M18 the ipk reader's claims are OS claims", PDB + "ipk_file.rs",
     [("        crate::scan_fs::catalog::ClaimKind::Other", "        crate::scan_fs::catalog::ClaimKind::Os"),
      ("CatalogOutput::default().with_claims(claims))", "CatalogOutput::default().with_os_claims(claims))")], None, ALL),
    ("M19 an unreadable database is a known gap", CAT + "failures.rs",
     "            Reason::UnsupportedLockfileVersion | Reason::UnsupportedDatabaseFormat => Loss::KnownGap,\n            Reason::UndeclaredFact | Reason::RegistrationFailed | Reason::UnreadableInput => Loss::Failure,",
     "            Reason::UnsupportedLockfileVersion | Reason::UnsupportedDatabaseFormat | Reason::UnreadableInput => Loss::KnownGap,\n            Reason::UndeclaredFact | Reason::RegistrationFailed => Loss::Failure,", ALL),
    ("M20 an unsupported database format is a failure", CAT + "failures.rs",
     "            Reason::UnsupportedLockfileVersion | Reason::UnsupportedDatabaseFormat => Loss::KnownGap,\n            Reason::UndeclaredFact | Reason::RegistrationFailed | Reason::UnreadableInput => Loss::Failure,",
     "            Reason::UnsupportedLockfileVersion => Loss::KnownGap,\n            Reason::UndeclaredFact | Reason::RegistrationFailed | Reason::UnreadableInput | Reason::UnsupportedDatabaseFormat => Loss::Failure,", ALL),
    ("M21 dpkg swallows a read error", PDB + "dpkg.rs",
     unreadable('format!("the dpkg status file could not be read: {e:#}")', "ctx.root.join(DPKG_STATUS_PATH)"), SWALLOW, T),
    ("M22 apk swallows a read error", PDB + "apk.rs",
     unreadable('format!("the apk installed file could not be read: {e:#}")', "ctx.root.join(APK_INSTALLED_PATH)"), SWALLOW, T),
    ("M23 pacman swallows a read error", PDB + "alpm.rs",
     unreadable('format!("the pacman local database could not be read: {e}")', "path"), SWALLOW, T),
    ("M24 opkg swallows a read error", PDB + "opkg.rs",
     "        Err(error) => return Err(UnreadableStatus { path: status_path, error }),",
     "        Err(_) => return Ok((Vec::new(), ctx)),", T),
    ("M25 rpm swallows an unreadable sqlite file", PDB + "rpm.rs",
     "            return Err(RpmDbLoss::Unreadable(sqlite_path, e.to_string()));", "            return Ok(());", T),
    ("M26 rpm swallows a Berkeley DB database", PDB + "rpm.rs",
     "                return Err(RpmDbLoss::UnsupportedFormat(bdb_path));", "                return Ok(());", T),
    ("M27 the dpkg record names no file", PDB + "dpkg.rs",
     "                .at(ctx.root.join(DPKG_STATUS_PATH)));", "                );", T),
    ("M28 a registry that cannot be built records nothing", PDB + "mod.rs",
     "                    .collect(),\n            );\n            return Ok(SharedPilotOutput { catalog });",
     "                    .take(0)\n                    .collect(),\n            );\n            return Ok(SharedPilotOutput { catalog });", U),
    ("M29 the os-release identifier does not reach the readers", PDB + "mod.rs",
     "        os_id: os_id.as_deref(),", "        os_id: None,", T),
    ("M30 the pip cataloger returns no record owners", PDB + "pip/mod.rs",
     "        ))\n        .with_fact(&RECORD_OWNERS, collect_record_owners(ctx.root)))", "        )))", T),
    ("M31 go_binary ignores the record owners", PDB + "go_binary.rs",
     "crate::scan_fs::catalog::inputs::Input::Present(owners) => owners,",
     "crate::scan_fs::catalog::inputs::Input::Present(_) => &no_owners,", T),
    ("M32 the opkg ambiguity is not returned", PDB + "opkg.rs",
     "            output = output.with_fact(&SCAN_AMBIGUITY, reason.to_string());",
     "            let _ = reason;", ["catalog_tests", "--test", "scan_opkg"]),
    ("M33 the maven scan-target coordinate is not returned", PDB + "maven.rs",
     "            Some(coord) => output.with_fact(&SCAN_TARGET_COORD, coord),", "            Some(_) => output,",
     ["catalog_tests", "--test", "scan_maven_executable_jar"]),
    ("M34 go_binary returns no main modules", PDB + "go_binary.rs",
     ".with_fact(&MAIN_MODULES, main_modules))", ".with_fact(&MAIN_MODULES, { let _ = main_modules; Default::default() }))",
     ["go_binary", "--test", "scan_go", "--test", "os_readers_on_trait"]),
    ("M35 the OS-package entries are not taken first", PDB + "mod.rs",
     "        for id in [ReaderId::DPKG, ReaderId::APK, ReaderId::ALPM, ReaderId::BREW, ReaderId::OPKG] {",
     "        for id in [ReaderId::OPKG, ReaderId::BREW, ReaderId::ALPM, ReaderId::APK, ReaderId::DPKG] {", ALL),
]
out = open(sys.argv[1], "a")
ONLY = sys.argv[2:]
for name, f, old, new, tests in M:
    if ONLY and name.split()[0] not in ONLY:
        continue
    edits = old if isinstance(old, list) else [(old, new)]
    bak = f + ".mutbak"
    shutil.copyfile(f, bak)
    t = open(f).read()
    for a, b in edits:
        assert t.count(a) == 1, (name, a[:50], t.count(a))
        t = t.replace(a, b)
    open(f, "w").write(t)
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
