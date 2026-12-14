//! Core model for [covreq](https://github.com/tarolling/covreq): requirement IDs, the
//! `requirements.toml` registry, and file discovery.
//!
//! Most users want the `covreq` crate (for the `#[req]` attribute) or the `cargo-covreq`
//! command. This crate is shared by both and kept dependency-light because the attribute
//! macro uses it at compile time.

// `#[cfg_attr(any(), covreq::req(...))]` links items to covreq's own requirements. The
// predicate is always false, so it never expands (covreq depends on this crate), but
// `cargo covreq` still reads it.

pub mod discover;
pub mod gap;
pub mod id;
pub mod registry;

pub use gap::GapKind;
pub use id::{IdError, IdErrorKind, ReqId};
pub use registry::{
    CheckSettings, Issue, LoadError, Registry, Requirement, Settings, Status, TargetKind,
};

/// Version of `SPEC.md` implemented by this crate.
pub const SPEC_VERSION: &str = "1.0.0";
