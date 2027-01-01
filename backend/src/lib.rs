#![forbid(unsafe_code)]
#![deny(
    clippy::float_arithmetic,
    clippy::float_cmp,
    clippy::float_equality_without_abs
)]

pub mod db;
pub mod domain;
pub mod error;
pub mod ledger;
