// Loco's Error is large and returned by nearly every function, and axum
// handlers take one argument per extractor: these lints would only add noise.
#![allow(clippy::result_large_err, clippy::too_many_arguments)]
// Clippy (seen with Rust 1.100, not 1.97) reports the code derive_more's
// `Constructor` generates (`Self { field: field }`) at every such struct;
// derive_more 2.1.1 still generates it.
#![allow(clippy::redundant_field_names)]

// Linked for its `vendored` OpenSSL only (see Cargo.toml), never called.
#[cfg(target_env = "musl")]
use openssl as _;

pub mod app;
pub mod controllers;
pub mod data;
pub mod domain;
pub mod initializers;
pub mod mailers;
pub mod middleware;
pub mod models;
pub mod service;
pub mod tasks;
pub mod views;
pub mod workers;
