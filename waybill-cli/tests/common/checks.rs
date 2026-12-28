//! Spec 2022: several checks of one scan, run as one test.
//!
//! Tests that each ran the same scan to assert one property each become
//! checks, `fn(&T)`, run by one test against a single scan. Every check
//! runs even when an earlier one fails, and the test fails naming each check
//! that did, with its message, so a failure still says what broke.

use std::panic::{catch_unwind, AssertUnwindSafe};

/// A named check of a `T`.
pub type Check<'a, T> = (&'a str, fn(&T));

/// Run each `(name, check)` against `subject`; panic naming every check that
/// failed, with its panic message.
pub fn run<T>(subject: &T, checks: &[Check<'_, T>]) {
    let mut failed = Vec::new();
    for (name, check) in checks {
        if let Err(e) = catch_unwind(AssertUnwindSafe(|| check(subject))) {
            let msg = e
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_else(|| "a panic with no message".to_string());
            failed.push(format!("{name}: {msg}"));
        }
    }
    assert!(failed.is_empty(), "{} of {} checks failed:\n{}", failed.len(), checks.len(), failed.join("\n\n"));
}

/// Control: a failing check is named with its message, the checks after it
/// still run, and a run with no failure passes.
#[test]
fn a_failing_check_is_named_and_the_others_still_run() {
    static RAN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    fn ok(_: &u8) {
        RAN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }
    fn bad(n: &u8) {
        assert_eq!(*n, 2, "the subject is not two");
    }
    run(&1u8, &[("first", ok), ("second", ok)]);
    let e = catch_unwind(|| run(&1u8, &[("fails", bad), ("after", ok)])).unwrap_err();
    let msg = e.downcast_ref::<String>().cloned().unwrap_or_default();
    assert!(msg.contains("1 of 2 checks failed") && msg.contains("fails: ") && msg.contains("the subject is not two"), "{msg}");
    assert_eq!(RAN.load(std::sync::atomic::Ordering::SeqCst), 3, "the check after the failure ran");
}
