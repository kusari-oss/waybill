//! waybill's readers for the JVM family (spec 2025, Constitution Principle
//! VI, layer 5): Maven (POMs, JARs and the Debian and Fedora sidecars),
//! Gradle (its Groovy and Kotlin DSL builds, lockfiles, cache and
//! subprocess tiers), Scala's sbt, and Bazel (`MODULE.bazel`, `WORKSPACE` and
//! `maven_install.json`).
//! `waybill-cli` re-exports each at its old path, `scan_fs::package_db::*`.

#![deny(clippy::unwrap_used)]

pub mod bazel;
pub mod gradle;
pub mod kotlin_dsl;
pub mod maven;
pub mod maven_install;
pub mod maven_requirements;
pub mod maven_sidecar;
pub mod scala;
