//! waybill's document layer (spec 2025, Constitution Principle VI, layer 3).
//! It is filled a step at a time, each step measured. So far it holds the
//! cross-tier document binding (`binding`) and the format-parity catalog and
//! extractors (`parity`), which the document writers use and which the
//! writers join next. `waybill-cli` re-exports each at its old path.

pub mod binding;
pub mod parity;
