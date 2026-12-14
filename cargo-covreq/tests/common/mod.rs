//! Helpers shared by integration tests.
#![allow(dead_code)]

use std::path::{Path, PathBuf};

use cargo_covreq::analysis::Analysis;
use cargo_covreq::workspace::{self, LoadOptions};

pub fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

/// Load options for a fixture, with an explicit requirements file so `COVREQ_FILE` in the
/// environment cannot interfere.
pub fn load_options(name: &str) -> LoadOptions {
    let dir = fixture(name);
    LoadOptions {
        manifest_path: Some(dir.join("Cargo.toml")),
        requirements: Some(dir.join("requirements.toml")),
        ..LoadOptions::default()
    }
}

pub fn analyze(name: &str) -> Analysis {
    workspace::analyze(&load_options(name)).expect("fixture analyzes")
}
