"""Spec 1994 (T033): the decision points, one mutation each. (id, file, old, new, nextest args)."""
R = "waybill-cli/src/scan_fs/package_db/rpm.rs"
B = "waybill-cli/src/scan_fs/package_db/brew.rs"
A = "waybill-cli/src/scan_fs/package_db/alpm.rs"
H = "waybill-cli/src/scan_fs/package_db/helm.rs"
D = "waybill-cli/src/scan_fs/catalog/dispatch.rs"
F = "waybill-cli/src/scan_fs/catalog/failures.rs"
G = "waybill-cli/src/generate/graph_completeness/mod.rs"
C = "waybill-cli/src/generate/cyclonedx/compositions.rs"
K = "waybill-cli/src/scan_fs/package_db/haskell.rs"
CB = "waybill-cli/src/generate/cyclonedx/builder.rs"
O = "waybill-cli/src/scan_fs/package_db/mod.rs"
V3 = "waybill-cli/src/generate/spdx/v3_annotations.rs"
SC = "waybill-cli/src/cli/scan_cmd.rs"
MN = "waybill-cli/src/main.rs"
T = ["--bins", "--test", "truthful_claims"]
SPLIT = T + ["--test", "scan_split_basic", "--test", "split_modes", "--test", "project_discovery_scope", "--test", "pants_namespace_split"]
M = [
    ("R1 an empty WAL is unread", R, "is_ok_and(|m| m.len() > 0)", "is_ok()", T),
    ("R2 an incomplete read is not recorded", R, "    if cut || iter_result.is_err() {", "    if false {", T),
    ("R3 the budget is ignored", R, "        if cut || start.elapsed() > budget {", "        if cut {", T),
    ("R4 an unread WAL gets the wrong reason", R, "PartialLoss::WAL_UNREAD, path)", "PartialLoss::ITERATION_INCOMPLETE, path)", T),
    ("B1 an unparseable receipt is not recorded", B, '"brew: failed to parse INSTALL_RECEIPT.json, skipping formula",\n                );\n                lost.push(receipt_path);', '"brew: failed to parse INSTALL_RECEIPT.json, skipping formula",\n                );', T),
    ("B2 brew's losses are dropped", B, "out = out.with_partial_loss(crate::scan_fs::catalog::PartialLoss::UNREADABLE_ENTRY, file);", "let _ = file;", T),
    ("A1 a desc without its fields is not recorded", A, '"pacman: desc missing required %NAME%/%VERSION%/%ARCH%, skipping package",\n            );\n            lost.push(desc_path);', '"pacman: desc missing required %NAME%/%VERSION%/%ARCH%, skipping package",\n            );', T),
    ("H1 an unreadable Chart.lock is not recorded", H, '        lost.push(HelmLoss::UnreadableEntry(format!("{origin}Chart.lock")));\n', "", T + ["--test", "last_four_readers"]),
    ("H2 a subchart is recorded at the wrong path", H, '"{origin}charts/{}",', '"{origin}{}",', T + ["--test", "last_four_readers"]),
    ("H3 a failed render is not recorded", H, "                    lost.push(HelmLoss::RenderFailed);\n", "", T + ["--test", "last_four_readers", "--test", "helm_reader"]),
    ("D1 the dispatcher drops partial losses", D, "for (loss, file) in std::mem::take(&mut output.partial_losses) {", "for (loss, file) in std::mem::take(&mut output.partial_losses).into_iter().take(0) {", T),
    ("L1 a partial loss is an operator's choice", F, "                Loss::Partial\n            }", "                Loss::InputChosen\n            }", T),
    ("C1 a partial loss leaves C104 complete", G, "            ecosystems: ecosystems_of(failures, Loss::Partial),\n        });\n        if result.value == GraphCompletenessValue::Complete {", "            ecosystems: ecosystems_of(failures, Loss::Partial),\n        });\n        if false {", T),
    ("C2 a partial loss leaves the root complete", C, "            Loss::KnownGap | Loss::Chosen | Loss::Partial => loss = Some(Aggregate::Incomplete),", "            Loss::KnownGap | Loss::Chosen => loss = Some(Aggregate::Incomplete),\n            Loss::Partial => {}", T),
    ("E1 a partial loss does not set the exit status", SC, "        Loss::Failure | Loss::KnownGap | Loss::Partial => true,", "        Loss::Partial => false,\n        Loss::Failure | Loss::KnownGap => true,", T),
    ("M1 a partly read manifest's project is not marked", K, "            if manifest.partly_read {", "            if false {", T),
    ("M2 CycloneDX counts no partly read manifest", CB, '.map(|s| vec![("haskell", s.hpack_partial)])', '.map(|s| vec![("haskell", s.hpack_partial * 0)])', T),
    ("M3 a partly read manifest leaves C104 complete", G, "        count: named.iter().map(|(_, n)| *n).sum(),\n    });\n    if result.value == GraphCompletenessValue::Complete {", "        count: named.iter().map(|(_, n)| *n).sum(),\n    });\n    if false {", T),
    ("S1 the scan ambiguity is not a document fact", O, "        document_facts.insert(&opkg::SCAN_AMBIGUITY_DOC, reason);", "        let _ = reason;", T),
    ("S2 SPDX 3 does not write the scan ambiguity", V3, "    for row in scan.document_facts.rows(&crate::scan_fs::package_db::opkg::SCAN_AMBIGUITY_DOC) {", "    for row in scan.document_facts.rows(&crate::scan_fs::package_db::opkg::SCAN_AMBIGUITY_DOC).into_iter().take(0) {", T),
    ("T1 source-and-binary drops analyzed", SC, "Some(waybill_common::types::vocab::SbomTier::Source | waybill_common::types::vocab::SbomTier::Analyzed)", "Some(waybill_common::types::vocab::SbomTier::Source)", T + ["--test", "tier_filter_flag"]),
    ("F1 the split fallback writes to the working directory", SC, "        split_fallback_dir = Some(output_dir.clone());", "        let _ = output_dir;", SPLIT),
    ("X1 the removed flag is accepted", MN, "    if cli.include_legacy_rpmdb {", "    if false {", T + ["--test", "last_four_readers"]),
    ("X2 the ignored variable is silent", SC, '    if std::env::var_os("WAYBILL_INCLUDE_LEGACY_RPMDB").is_some() {', "    if false {", T + ["--test", "last_four_readers"]),
]
