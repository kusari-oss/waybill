//! waybill's CMake reader (spec 2025, phase 3f).
//!
//! `cmake_version` is the CMake command tokenizer. The installed-library
//! reader, which stays in the scanner because it reads the binary tier,
//! uses it for `*ConfigVersion.cmake` files and `CTestTestfile.cmake`.

#![deny(clippy::unwrap_used)]

pub mod cmake;
pub mod cmake_download;
pub mod cmake_version;
