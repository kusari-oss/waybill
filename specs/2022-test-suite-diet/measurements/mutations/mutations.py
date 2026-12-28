"""Spec 2022's mutations: (id, file, old, new, nextest args). Each `old`
occurs exactly once in its file (scripts/verify/mutate.py checks). FR-002:
the reduced tests still fail when the behaviour they pin breaks."""
B = "waybill-cli/src/generate/cyclonedx/builder.rs"
P = "waybill-cli/src/scan_fs/package_db/nix/closure/patches.rs"
R = "waybill-cli/src/report/mod.rs"
S = "waybill-cli/src/generate/spdx/packages.rs"
H = "scripts/check-test-hygiene.py"
T = "scripts/verify/scan-budget.py"
C = "waybill-cli/tests/cataloger_reachability.rs"
L = "scripts/verify/record-failures.py"
IT = ["--test", "it", "-E"]
# Selects #[ignore]d tests too: the nightly-only cases a mutation must still fail.
ITI = ["--test", "it", "--run-ignored", "all", "-E"]
M = [
    # D1/D2: a scan's output varies between runs: the first component's name
    # carries the clock's nanoseconds. Every kept repeat check (W-7, L-9, the
    # D1(b) files' 3-scan cases, scan_determinism) must fail, and so must a
    # golden helper that now scans once (D2: the baseline is the repeat check).
    ("D1 nondeterministic content", B, '            "components": cdx_components,',
     '            "components": ({ let mut c = cdx_components.clone(); if let Some(first) = c.as_array_mut().and_then(|a| a.first_mut()) { let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos()); let name = first["name"].as_str().unwrap_or_default().to_string(); first["name"] = serde_json::json!(format!("{name}-{n}")); } c }),',
     ITI + ["test(/^scan_therock_last_orphans::(w7|l9)_/) | test(/^(cmake_conditional_scope|declared_url_credentials|requirements_owner|also_detected_via|scan_determinism|os_readers_on_trait)::/)"]),
    # D3: the merged real-nix test still checks the evidence grade.
    ("D3 nix grade renamed", P, '            Self::FilenameDerived => "filename-derived",', '            Self::FilenameDerived => "filename-guess",',
     ITI + ["test(/^nixpkgs_declarations::/)"]),
    # D4: the synthetic repository still catches a marker rule broken (the
    # old whole-checkout test failed under it too; after.md).
    ("D4a ambiguity marker rule", R, "    if own_filenames.iter().any(|f| significance::is_marker(f)) {", "    if !own_filenames.is_empty() {",
     IT + ["test(/^repo_report_ambiguity::/)"]),
    # D4: the parity-size image still catches a format disagreement.
    ("D4b SPDX 2.3 version differs", S, "        c.version.clone()\n    };\n    let pkg = SpdxPackage {", '        format!("{}-x", c.version)\n    };\n    let pkg = SpdxPackage {',
     IT + ["test(/^holistic_parity::parity_synthetic_container_image$/)"]),
    # US3: the guards fail when their allowlist lookup does not hold.
    ("G1 hygiene allows everything", H, "        e = allow.get((rule, rel))\n        if e is None:\n            return False", "        e = allow.get((rule, rel))\n        if e is None:\n            return True",
     IT + ["test(/^test_hygiene::/)"]),
    ("G2 budget never breached", T, "        if n > cap:\n            out.append(f\"over", "        if False:\n            out.append(f\"over",
     IT + ["test(/^scan_budget::/)"]),
    # T006: the one-pass search still finds a direct call.
    ("R1 search finds nothing", C, "                    if modules.contains(module) && !in_module(path, module) {", "                    if modules.contains(module) && !in_module(path, module) && false {",
     IT + ["test(/^cataloger_reachability::/)"]),
    # The ledger records a failure once, though nextest prints it twice.
    ("L1 ledger records duplicates", L, "            if key not in seen:", "            if True:",
     IT + ["test(/^test_ledger::/)"]),
]
