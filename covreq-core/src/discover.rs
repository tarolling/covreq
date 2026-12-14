//! Locating `requirements.toml`.

use std::path::{Path, PathBuf};

/// Default file name (SPEC rule 20).
pub const FILE_NAME: &str = "requirements.toml";

/// Environment variable that overrides discovery. Relative paths resolve against the current
/// working directory, so an absolute path is recommended.
pub const ENV_VAR: &str = "COVREQ_FILE";

/// Returns the file named by `COVREQ_FILE`, or the first `requirements.toml` found walking up
/// from `start`. The returned path may not exist when it comes from the environment variable.
#[cfg_attr(any(), covreq::req("CR-2.5"))]
pub fn locate(start: &Path) -> Option<PathBuf> {
    match std::env::var_os(ENV_VAR) {
        Some(v) if !v.is_empty() => Some(PathBuf::from(v)),
        _ => find_upward(start),
    }
}

/// Walks up from `start` looking for `requirements.toml`.
#[cfg_attr(any(), covreq::req("CR-2.5"))]
pub fn find_upward(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .map(|dir| dir.join(FILE_NAME))
        .find(|p| p.is_file())
}
