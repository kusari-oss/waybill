//! Spec 2005 (#2156): the parts of an input a reader skipped, recorded where
//! it skips them, and attached to its cataloger's results once the pilot's
//! walk and finalize are done ([`super::dispatch::CatalogOutputs::attach`]).
//!
//! A reader parses during the shared walk (its `on_file`) or in its
//! `finalize`, so the sink covers both: [`during`] opens one around the
//! pilot. The walk and every finalize run on one thread, and an archive
//! member's scan nests its own pilot on it, so a thread-local stack is exact.
//! A record made with no sink open (a reader's legacy `read()` shim, called
//! directly by tests) is dropped: there is no document to put it in.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use crate::scan_fs::walk_registry::ReaderId;

/// What the readers recorded while one sink was open.
#[derive(Debug, Default)]
pub(crate) struct Sink {
    /// An input, or an entry of one, the reader could not read: C255
    /// `unreadable-entry` naming the file.
    pub(crate) unreadable: Vec<(ReaderId, PathBuf)>,
    /// A declaration whose name or coordinate cannot be a package URL, as
    /// written, with its file: a C341 `name-not-a-purl` item.
    pub(crate) unnamed: Vec<(ReaderId, String, PathBuf)>,
}

thread_local! {
    static SINKS: RefCell<Vec<Sink>> = const { RefCell::new(Vec::new()) };
}

fn with_open(f: impl FnOnce(&mut Sink)) {
    SINKS.with(|s| match s.borrow_mut().last_mut() {
        Some(sink) => f(sink),
        None => tracing::debug!("a reader recorded a loss with no sink open; there is no document to put it in"),
    });
}

/// `reader` could not read `file`, or an entry of it.
pub(crate) fn unreadable(reader: ReaderId, file: &Path) {
    with_open(|s| s.unreadable.push((reader, file.to_path_buf())));
}

/// `reader` could not name `declaration`, declared in `file`.
pub(crate) fn unnamed(reader: ReaderId, declaration: &str, file: &Path) {
    with_open(|s| s.unnamed.push((reader, declaration.to_string(), file.to_path_buf())));
}

/// Pops the sink [`during`] pushed, even when `f` panics.
struct Open;

impl Drop for Open {
    fn drop(&mut self) {
        SINKS.with(|s| {
            s.borrow_mut().pop();
        });
    }
}

/// Runs `f` with a sink open, and returns what was recorded in it.
pub(crate) fn during<R>(f: impl FnOnce() -> R) -> (R, Sink) {
    SINKS.with(|s| s.borrow_mut().push(Sink::default()));
    let open = Open;
    let r = f();
    let sink = SINKS.with(|s| s.borrow_mut().last_mut().map(std::mem::take).unwrap_or_default());
    drop(open);
    (r, sink)
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    /// A record goes to the innermost open sink; none is kept outside one.
    #[test]
    fn s2005_records_go_to_the_innermost_sink() {
        unreadable(ReaderId::NPM, Path::new("/nowhere"));
        let ((_, inner), outer) = during(|| {
            unreadable(ReaderId::NPM, Path::new("/a/bun.lock"));
            let nested = during(|| unnamed(ReaderId::PIP, "x y", Path::new("/a/m/uv.lock")));
            unreadable(ReaderId::NPM, Path::new("/a/pnpm-lock.yaml"));
            nested
        });
        assert_eq!(inner.unnamed.len(), 1);
        assert!(inner.unreadable.is_empty());
        assert_eq!(outer.unreadable.len(), 2);
        assert!(outer.unnamed.is_empty());
        let (_, after) = during(|| ());
        assert!(after.unreadable.is_empty(), "nothing leaks from an earlier sink");
    }

    /// The stack is popped when the closure panics.
    #[test]
    fn s2005_a_panic_does_not_leave_a_sink_open() {
        let _ = std::panic::catch_unwind(|| during(|| panic!("in a reader")));
        unreadable(ReaderId::NPM, Path::new("/nowhere"));
        SINKS.with(|s| assert!(s.borrow().is_empty()));
    }
}
