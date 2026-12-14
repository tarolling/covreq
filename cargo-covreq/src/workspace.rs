//! Loading a Cargo workspace and its requirements file into an [`Analysis`].

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow};
use cargo_metadata::{Metadata, MetadataCommand};
use covreq_core::{Registry, discover};

use crate::analysis::{Analysis, AnalysisOptions};
use crate::scan;

/// Where to find the workspace and what to scan.
#[derive(Debug, Clone, Default)]
pub struct LoadOptions {
    pub manifest_path: Option<PathBuf>,
    /// Overrides `COVREQ_FILE` and discovery.
    pub requirements: Option<PathBuf>,
    /// Workspace members to scan; empty means all.
    pub packages: Vec<String>,
    /// Suppresses `unannotated-test` gaps.
    pub no_unannotated: bool,
}

pub fn metadata(manifest_path: Option<&Path>) -> Result<Metadata> {
    let mut cmd = MetadataCommand::new();
    cmd.no_deps();
    if let Some(p) = manifest_path {
        cmd.manifest_path(p);
    }
    cmd.exec().context("cannot read cargo metadata")
}

/// The requirements file: `explicit`, else `COVREQ_FILE`, else the first one found walking up
/// from `start`.
pub fn requirements_path(explicit: Option<&Path>, start: &Path) -> Result<PathBuf> {
    let path = match explicit {
        Some(p) => p.to_owned(),
        None => discover::locate(start).ok_or_else(|| {
            anyhow!(
                "no {} found in {} or its parent directories; run `cargo covreq init` to create one",
                discover::FILE_NAME,
                start.display()
            )
        })?,
    };
    Ok(std::path::absolute(&path).unwrap_or(path))
}

/// `path` relative to `base` when inside it, with `/` separators.
pub fn display_path(path: &Path, base: &Path) -> String {
    let path = path.canonicalize().unwrap_or_else(|_| path.to_owned());
    let base = base.canonicalize().unwrap_or_else(|_| base.to_owned());
    path.strip_prefix(&base)
        .unwrap_or(&path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Scans the workspace and analyzes it against its requirements file.
pub fn analyze(opts: &LoadOptions) -> Result<Analysis> {
    let meta = metadata(opts.manifest_path.as_deref())?;
    let root = meta.workspace_root.as_std_path();
    let path = requirements_path(opts.requirements.as_deref(), root)?;
    let registry = Registry::load(&path)?;
    let settings = &registry.settings;
    let targets = scan::targets(&meta, &opts.packages, &settings.targets)?;
    let exclude = scan::exclude_set(&settings.exclude)?;
    let out = scan::scan(root, &targets, settings, &exclude);
    let analysis_opts = AnalysisOptions {
        report_unannotated_tests: settings.report_unannotated_tests && !opts.no_unannotated,
    };
    Ok(Analysis::build(
        &registry,
        display_path(&path, root),
        out,
        analysis_opts,
    ))
}
