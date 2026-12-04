// Loco's Error is large and returned by nearly every function, and axum
// handlers take one argument per extractor: these lints would only add noise.
#![allow(clippy::result_large_err, clippy::too_many_arguments)]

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
