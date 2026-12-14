//! Requirements traceability for Rust.
//!
//! Link code and tests to requirements declared in `requirements.toml`, then run
//! `cargo covreq` to see the requirement tree and where the gaps are.
//!
//! ```ignore
//! use covreq::req;
//!
//! #[req("SW-1.1")]
//! pub fn parse_config(src: &str) -> Config { /* ... */ }
//!
//! #[cfg(test)]
//! mod tests {
//!     #[test]
//!     #[covreq::req("SW-1.1")]
//!     fn parses_minimal_config() { /* ... */ }
//! }
//! ```
//!
//! # Features
//!
//! - `validate` (default): `#[req]` fails compilation when an ID is not declared in
//!   `requirements.toml` or is retired. The file is found through the `COVREQ_FILE`
//!   environment variable or by walking up from the crate's directory. Validation is skipped
//!   for packaged sources (registry dependencies, `cargo install`), which do not ship the file.
//!
//! IDs follow the covreq ID specification (`SPEC.md`): `PREFIX-N[.N]*`, for example `SW-1.2`.
#![no_std]

pub use covreq_macros::req;
