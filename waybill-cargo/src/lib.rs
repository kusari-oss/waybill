//! waybill's Cargo reader (spec 2025, phase 3g): `Cargo.lock` and
//! `Cargo.toml`, the configured-build tier, git checkouts and the host's
//! registry sources.

#![deny(clippy::unwrap_used)]

pub mod cargo;
