//! waybill's readers for the Go family (spec 2025, Constitution Principle
//! VI, layer 5): Go modules (`golang`: `go.mod`, `go.sum`, `go.work`, the
//! module graph, the module proxy and `go mod why`), the build info Go
//! binaries embed (`go_binary`), and the crypto modules a Go binary links
//! (`go_crypto`). `waybill-cli` re-exports each at its old path,
//! `scan_fs::package_db::*`.

#![deny(clippy::unwrap_used)]

pub mod go_binary;
pub mod go_crypto;
pub mod golang;
