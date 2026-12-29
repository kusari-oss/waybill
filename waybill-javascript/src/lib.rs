//! waybill's readers for the JavaScript family (spec 2025, Constitution
//! Principle VI, layer 5): npm, with its package-lock, yarn, pnpm and bun
//! lockfiles and `node_modules`, and Deno, which reuses npm's. `waybill-cli`
//! re-exports both at their old paths, `scan_fs::package_db::{npm, deno}`.

#![deny(clippy::unwrap_used)]

pub mod deno;
pub mod npm;
