//! waybill's readers for the Nix family (spec 2025, Constitution Principle
//! VI, layer 5): Nix (`nix`: flake lockfiles, the closure and evaluation
//! tiers, and nixpkgs' Haskell package set) and Haskell (`haskell`: Cabal,
//! Stack and hpack files). One crate, because each uses the other's code:
//! Haskell's Stack compiler resolution reads the GHC releases and boot
//! libraries `nix::haskell_packages` holds, and nixpkgs' Haskell overlays are
//! read with `haskell::nix_refs`. `waybill-cli` re-exports each at its old
//! path, `scan_fs::package_db::*`.

#![deny(clippy::unwrap_used)]

pub mod haskell;
pub mod nix;
