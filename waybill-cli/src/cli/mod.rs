pub mod attestation_cmd;
pub mod catalogers_cmd;
pub mod corpus_cmd;
pub mod fingerprints_cmd;
pub mod sbom_cmd;
pub mod trace_cmd;

// Subcommand implementations
pub mod auto_dirs;
pub mod edit;
pub mod enrich;
pub mod generate;
pub mod parity_cmd;
pub mod policy;
pub mod run;
pub mod scan;
pub mod scan_cmd;
// Spec 1719: the scan command's passes after the closure join.
pub(crate) mod command_passes;
pub(crate) mod pre_join_passes;
pub mod trace_binding_cmd;
pub mod verify;
pub mod verify_binding_cmd;
pub mod verify_chain;
pub mod debug_cmd;
pub mod report_cmd;
