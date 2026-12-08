//! Spec 1706 (#1896): what identifies a test or benchmark framework's
//! runner inside a binary, measured on the ROCm SDK, five GLib-based
//! projects, four frameworks' own builds and their control trees
//! (`specs/1706-test-runner-evidence/measurements/rule.md`).
//!
//! The evidence is what is inside the file:
//! - a framework's **runner** symbol, imported or defined (`.dynsym`,
//!   `.symtab`): what runs the tests. An init or helper function is not
//!   evidence (GTK's `gtk4-encode-symbolic-svg` imports `g_test_init`);
//! - a **framework string** the framework compiles into every program that
//!   links it, which survives stripping;
//! - googletest's **own `main`** string.
//!
//! Never a file's name, path, directory, project or vendor (FR-005). Whether
//! a file carrying evidence is test payload is decided in
//! `test_scope::apply`: only a program, never a library.

use std::collections::{BTreeMap, BTreeSet};

/// What a framework's programs are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FrameworkKind {
    Test,
    Benchmark,
}

/// One framework: its runner symbols (exact C names, or C++ mangled-name
/// prefixes starting `_Z`), and the strings it compiles into a program.
pub(crate) struct Framework {
    pub(crate) name: &'static str,
    pub(crate) kind: FrameworkKind,
    pub(crate) runners: &'static [&'static str],
    pub(crate) strings: &'static [&'static [u8]],
    /// The framework's own `main`, when it prints one.
    pub(crate) main_strings: &'static [&'static [u8]],
}

/// The census's table. A row whose evidence was not measured in a real or
/// framework-built program keeps its runner symbols only.
pub(crate) const FRAMEWORKS: &[Framework] = &[
    Framework {
        name: "googletest",
        kind: FrameworkKind::Test,
        runners: &["_ZN7testing8UnitTest3RunEv"],
        strings: &[b"This program contains tests written using Google Test"],
        main_strings: &[b"Running main() from "],
    },
    Framework {
        name: "google-benchmark",
        kind: FrameworkKind::Benchmark,
        runners: &["_ZN9benchmark22RunSpecifiedBenchmarks"],
        strings: &[b"benchmark_list_tests"],
        main_strings: &[],
    },
    Framework {
        name: "catch2",
        kind: FrameworkKind::Test,
        runners: &["_ZN5Catch7Session3run"],
        strings: &[b"Catch2 v"],
        main_strings: &[],
    },
    Framework {
        name: "doctest",
        kind: FrameworkKind::Test,
        runners: &["_ZN7doctest7Context3run"],
        strings: &[],
        main_strings: &[],
    },
    Framework { name: "boost-test", kind: FrameworkKind::Test, runners: &["_ZN5boost9unit_test14unit_test_main"], strings: &[], main_strings: &[] },
    Framework { name: "cmocka", kind: FrameworkKind::Test, runners: &["_cmocka_run_group_tests"], strings: &[], main_strings: &[] },
    Framework { name: "unity", kind: FrameworkKind::Test, runners: &["UnityEnd"], strings: &[], main_strings: &[] },
    Framework { name: "glib-test", kind: FrameworkKind::Test, runners: &["g_test_run"], strings: &[], main_strings: &[] },
    Framework { name: "check", kind: FrameworkKind::Test, runners: &["srunner_run_all"], strings: &[], main_strings: &[] },
    Framework {
        name: "cppunit",
        kind: FrameworkKind::Test,
        runners: &["_ZN7CppUnit10TextRunner3run", "_ZN7CppUnit8TestRunner3run"],
        strings: &[],
        main_strings: &[],
    },
];

/// Internal annotation carrying a binary's evidence to the test-scope pass.
/// Never emitted (`root_selector::is_internal_emission_key`).
pub(crate) const EVIDENCE_KEY: &str = "waybill:test-runner-evidence";

/// How a framework was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum How {
    ImportedRunner,
    DefinedRunner,
    FrameworkString,
    FrameworkMain,
}

impl How {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            How::ImportedRunner => "imported-runner",
            How::DefinedRunner => "defined-runner",
            How::FrameworkString => "framework-string",
            How::FrameworkMain => "framework-main",
        }
    }
}

/// The framework `name` is one of its runner symbols, if any.
pub(crate) fn runner_of(name: &str) -> Option<&'static str> {
    FRAMEWORKS.iter().find_map(|f| {
        f.runners
            .iter()
            .any(|r| name == *r || (r.starts_with("_Z") && name.starts_with(r)))
            .then_some(f.name)
    })
}

/// Whether a `.strtab` could hold a runner symbol: one substring search per
/// runner, so a `.symtab` without one is not walked.
pub(crate) fn strtab_may_hold_runner(strtab: &[u8]) -> bool {
    FRAMEWORKS.iter().flat_map(|f| f.runners).any(|r| memchr::memmem::find(strtab, r.as_bytes()).is_some())
}

/// A binary's evidence, per framework.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Evidence(pub(crate) BTreeMap<&'static str, BTreeSet<How>>);

impl Evidence {
    /// From what the binary scan kept: runner symbols it imports, runner
    /// symbols it defines, and its read-only strings.
    pub(crate) fn of(imported: &[String], defined: &[String], strings: &[u8]) -> Option<Evidence> {
        let mut e = Evidence::default();
        for (names, how) in [(imported, How::ImportedRunner), (defined, How::DefinedRunner)] {
            for n in names {
                if let Some(fw) = runner_of(n) {
                    e.0.entry(fw).or_default().insert(how);
                }
            }
        }
        for f in FRAMEWORKS {
            if f.strings.iter().any(|s| memchr::memmem::find(strings, s).is_some()) {
                e.0.entry(f.name).or_default().insert(How::FrameworkString);
            }
            if f.main_strings.iter().any(|s| memchr::memmem::find(strings, s).is_some()) {
                e.0.entry(f.name).or_default().insert(How::FrameworkMain);
            }
        }
        (!e.0.is_empty()).then_some(e)
    }

    pub(crate) fn wire(&self) -> serde_json::Value {
        serde_json::Value::Object(
            self.0
                .iter()
                .map(|(fw, how)| (fw.to_string(), serde_json::json!(how.iter().map(|h| h.as_str()).collect::<Vec<_>>())))
                .collect(),
        )
    }

    /// The frameworks named in an annotation written by [`Evidence::wire`].
    pub(crate) fn frameworks_in(v: &serde_json::Value) -> Vec<&'static str> {
        v.as_object()
            .map(|o| o.keys().filter_map(|k| FRAMEWORKS.iter().find(|f| f.name == k).map(|f| f.name)).collect())
            .unwrap_or_default()
    }
}

/// The kind of a set of frameworks: test if any is a test framework.
pub(crate) fn kind_of(frameworks: &[&str]) -> Option<FrameworkKind> {
    let kinds: Vec<FrameworkKind> =
        frameworks.iter().filter_map(|n| FRAMEWORKS.iter().find(|f| f.name == *n).map(|f| f.kind)).collect();
    if kinds.contains(&FrameworkKind::Test) {
        Some(FrameworkKind::Test)
    } else if kinds.contains(&FrameworkKind::Benchmark) {
        Some(FrameworkKind::Benchmark)
    } else {
        None
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    fn v(s: &[&str]) -> Vec<String> {
        s.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn s1706_runner_symbols_match_exactly_or_by_mangled_prefix() {
        assert_eq!(runner_of("_ZN7testing8UnitTest3RunEv"), Some("googletest"));
        assert_eq!(runner_of("_ZN9benchmark22RunSpecifiedBenchmarksEv"), Some("google-benchmark"));
        assert_eq!(runner_of("_ZN9benchmark22RunSpecifiedBenchmarksEPNS_17BenchmarkReporterE"), Some("google-benchmark"));
        assert_eq!(runner_of("g_test_run"), Some("glib-test"));
        assert_eq!(runner_of("g_test_run_suite"), None, "C names match exactly");
        assert_eq!(runner_of("g_test_init"), None, "an init function is not a runner");
        assert_eq!(runner_of("_ZN7testing14InitGoogleTestEPiPPc"), None);
    }

    #[test]
    fn s1706_evidence_from_imports_definitions_and_strings() {
        let e = Evidence::of(&v(&["g_test_run"]), &[], b"").unwrap();
        assert_eq!(e.0["glib-test"], BTreeSet::from([How::ImportedRunner]));
        let e = Evidence::of(&[], &v(&["_ZN7testing8UnitTest3RunEv"]), b"..This program contains tests written using Google Test. You..").unwrap();
        assert_eq!(e.0["googletest"], BTreeSet::from([How::DefinedRunner, How::FrameworkString]));
        let e = Evidence::of(&[], &[], b"\0Running main() from gtest_main.cc\0").unwrap();
        assert_eq!(e.0["googletest"], BTreeSet::from([How::FrameworkMain]));
        assert!(Evidence::of(&v(&["g_test_init", "puts"]), &v(&["main"]), b"hello").is_none());
    }

    #[test]
    fn s1706_test_frameworks_outrank_benchmark_ones() {
        assert_eq!(kind_of(&["google-benchmark"]), Some(FrameworkKind::Benchmark));
        assert_eq!(kind_of(&["google-benchmark", "googletest"]), Some(FrameworkKind::Test));
        assert_eq!(kind_of(&[]), None);
    }

    #[test]
    fn s1706_every_framework_name_is_unique() {
        let mut names: Vec<&str> = FRAMEWORKS.iter().map(|f| f.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), FRAMEWORKS.len());
    }
}
