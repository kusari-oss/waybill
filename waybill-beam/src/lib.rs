//! waybill's BEAM readers (spec 2025, phase 3j): Erlang's `rebar.config`,
//! `rebar.lock` and `.app.src` files, and Elixir's `mix.exs` and `mix.lock`.

#![deny(clippy::unwrap_used)]

pub mod elixir;
pub mod erlang;
