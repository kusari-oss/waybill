//! waybill's readers for OS package databases (Constitution Principle VI,
//! layer 5, `docs/architecture/crates.md`): dpkg, opkg and ipk, rpm (the
//! database, the sqlite form and loose `.rpm` files), apk, alpm, Homebrew
//! and Yocto. Each is a module; they share `control_file`. They depend only
//! on `waybill-catalog` and `waybill-common`, never on the scanner, the
//! document writers or the command line.
#![deny(clippy::unwrap_used)]

pub mod alpm;
pub mod apk;
pub mod brew;
pub mod brew_licence;
pub mod control_file;
pub mod dpkg;
pub mod ipk_file;
pub mod opkg;
pub mod rpm;
pub mod rpm_file;
pub mod rpmdb_sqlite;
pub mod yocto;
