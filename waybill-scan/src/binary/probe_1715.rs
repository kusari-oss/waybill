//! Spec 1715 (FR-011): which tree files a list of binaries names, and their
//! compiled-source directories.
//!
//! A measurement aid, not a test of behaviour, so it is ignored by default:
//!
//! ```sh
//! S1715_ROOT=<tree> S1715_ALL=<file of every binary path> \
//!   S1715_PROGRAMS=<file of paths> S1715_OUT=<out.tsv> \
//!   cargo nextest run -p waybill --run-ignored only -E 'test(/s1715_probe/)'
//! ```
//!
//! It runs the reader's own `scan_binary`, `file_names::named` and
//! `extract_with` on each file, so its output is what a scan sees, with
//! nothing re-implemented. `measurements/predict_reach.py` reads it. Paths
//! are relative to `S1715_ROOT`.

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use std::collections::{BTreeSet, HashSet};
    use std::fmt::Write as _;

    use super::super::embedded_paths::{extract_with, Lookup};
    use super::super::file_names::named;
    use super::super::scan::scan_binary;

    #[test]
    #[ignore = "measurement aid: run with S1715_ROOT, S1715_ALL, S1715_PROGRAMS and S1715_OUT"]
    fn s1715_probe() {
        let root = std::path::PathBuf::from(std::env::var("S1715_ROOT").unwrap());
        let all = std::fs::read_to_string(std::env::var("S1715_ALL").unwrap()).unwrap();
        let tree_names: HashSet<String> =
            all.lines().filter(|l| !l.is_empty()).filter_map(|l| l.rsplit('/').next()).map(str::to_string).collect();
        let programs = std::fs::read_to_string(std::env::var("S1715_PROGRAMS").unwrap()).unwrap();
        let none = BTreeSet::new();
        let mut out = String::from("program\tnamed\tsegs\tneeded\n");
        for rel in programs.lines().filter(|l| !l.is_empty()) {
            let path = root.join(rel);
            let Ok(bytes) = std::fs::read(&path) else {
                writeln!(out, "{rel}\tNOSCAN\t\t").unwrap();
                continue;
            };
            let Some(scan) = scan_binary(&path, &bytes) else {
                writeln!(out, "{rel}\tNOSCAN\t\t").unwrap();
                continue;
            };
            let own = rel.rsplit('/').next().unwrap_or("");
            let names: Vec<String> =
                named(&scan.string_region, &tree_names, own).into_iter().map(|(n, s)| format!("{n}:{}", s.wire())).collect();
            let segs = extract_with(&scan.string_region, Lookup { names: &none, submodules: &none }).compiled_source_dirs;
            writeln!(
                out,
                "{rel}\t{}\t{}\t{}",
                names.join(","),
                segs.into_iter().collect::<Vec<_>>().join(","),
                scan.imports.join(",")
            )
            .unwrap();
        }
        std::fs::write(std::env::var("S1715_OUT").unwrap(), out).unwrap();
    }
}
