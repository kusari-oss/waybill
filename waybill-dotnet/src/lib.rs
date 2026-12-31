//! waybill's NuGet reader (spec 2025, phase 3h): `*.csproj` and the other
//! MSBuild project files, `Directory.Build.props` and
//! `Directory.Packages.props`, `packages.lock.json`, `*.deps.json`, and the
//! CLR metadata of .NET assemblies.

#![deny(clippy::unwrap_used)]

pub mod nuget;
