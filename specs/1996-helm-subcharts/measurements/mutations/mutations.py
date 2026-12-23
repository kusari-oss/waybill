"""Spec 1996 (T019): the decision points, one mutation each. (id, file, old, new, nextest args)."""
W = "waybill-cli/src/scan_fs/mod.rs"
F = "waybill-cli/src/scan_fs/file_tier/walker.rs"
H = "waybill-cli/src/scan_fs/package_db/helm.rs"
T = ["--bins", "--test", "helm_subcharts", "--test", "last_four_readers", "--test", "archives"]
M = [
    ("N1 the artifact walk takes a subchart for npm", W, "        if package_db::helm::is_subchart_archive(&artifact.path) {", "        if false {", T),
    ("N2 the file tier reports a subchart archive", F, "        if crate::scan_fs::package_db::helm::is_subchart_archive(abs_path) {", "        if false {", T),
    ("P1 files are named from the unpacked directory", H, '    let chart_yaml_path = root.join(format!("{origin}Chart.yaml")).to_string_lossy().into_owned();', '    let chart_yaml_path = chart_dir.join("Chart.yaml").to_string_lossy().into_owned();', T),
    ("D1 a directory subchart is not read", H, '                    if path.is_dir() && path.join("Chart.yaml").is_file() {', "                    if false {", T),
    ("I1 subchart images are dropped", H, '            let mut refs = extract_image_refs_unrendered(rootfs, "", &mut lost);\n            refs.append(&mut subchart_images);\n            (refs, HelmExtractionMode::Unrendered)\n        }', '            let refs = extract_image_refs_unrendered(rootfs, "", &mut lost);\n            (refs, HelmExtractionMode::Unrendered)\n        }', T),
    ("I2 a subchart image loses its directory", H, "        images.extend(extract_image_refs_unrendered(chart_dir, origin, lost));", '        images.extend(extract_image_refs_unrendered(chart_dir, "", lost));', T),
    ("T1 an unreadable template is not recorded", H, "                lost.push(HelmLoss::UnreadableEntry(rel));", "                let _ = rel;", T),
]
