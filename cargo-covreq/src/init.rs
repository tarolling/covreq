//! `cargo covreq init`: a starter requirements file.

use std::path::Path;

use anyhow::{Result, bail};
use covreq_core::ReqId;

/// Returns the starter file for a prefix.
#[covreq::req("CR-7.4")]
pub fn template(prefix: &str, title: &str) -> String {
    let title = title.replace('\\', "\\\\").replace('"', "\\\"");
    format!(
        r#"# Requirements traced by covreq: https://github.com/tarolling/covreq
# IDs follow covreq ID Spec {spec}: a prefix and dot-separated numbers ({prefix}-1, {prefix}-1.2).
# Every ancestor must be declared. Never renumber or reuse IDs; set status = "retired" instead.
# Annotate code and tests with #[covreq::req("{prefix}-1")], then run `cargo covreq`.

[covreq]
spec = "{spec}"
# report_unannotated_tests = true
# targets = ["lib", "bin", "test"]
# exclude = ["src/generated/**"]

[covreq.prefixes]
{prefix} = "{title}"

# [covreq.check]                  # `cargo covreq check` denies every gap kind by default
# deny = ["malformed-id", "unknown-id", "missing-ancestor", "duplicate-id",
#         "status-conflict", "retired-reference"]
# min_coverage = 100.0

[[requirement]]
id = "{prefix}-1"
title = "Example requirement"
description = "Replace this with a real requirement. Draft requirements are not counted."
status = "draft"
"#,
        spec = covreq_core::SPEC_VERSION,
    )
}

/// Writes the starter file to `path`.
#[covreq::req("CR-7.4")]
pub fn init(path: &Path, prefix: &str, title: &str, force: bool) -> Result<()> {
    if let Err(e) = ReqId::parse(&format!("{prefix}-1")) {
        bail!(
            "`{prefix}` is not a valid prefix: {} (SPEC rule {})",
            e.reason(),
            e.rule()
        );
    }
    if path.exists() && !force {
        bail!(
            "{} already exists; use --force to overwrite it",
            path.display()
        );
    }
    std::fs::write(path, template(prefix, title))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use covreq_core::Registry;

    use super::*;

    #[covreq::req("CR-7.4")]
    #[test]
    fn template_is_valid() {
        let reg = Registry::parse(&template("APP", "My \"app\"")).unwrap();
        assert!(reg.issues.is_empty());
        assert_eq!(reg.settings.prefixes["APP"], "My \"app\"");
        assert_eq!(reg.requirements.len(), 1);
    }
}
