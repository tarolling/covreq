//! The `requirements.toml` model: settings, requirements, and structural validation.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::gap::GapKind;
use crate::id::ReqId;

/// Major version of `SPEC.md` this crate implements.
pub const SPEC_MAJOR: u32 = 1;

/// Requirement lifecycle status (SPEC rules 10 to 13). Ordered from least to most active.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Retired,
    Draft,
    #[default]
    Active,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Retired => "retired",
            Status::Draft => "draft",
            Status::Active => "active",
        }
    }
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Cargo target kinds the scanner can visit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TargetKind {
    Lib,
    Bin,
    Test,
    Bench,
    Example,
}

/// The optional `[covreq]` table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    /// Version of `SPEC.md` the file was written against.
    pub spec: Option<String>,
    /// Report test functions that reference no requirement.
    pub report_unannotated_tests: bool,
    /// Attributes that mark a function as a test. Entries without `::` match the last path
    /// segment (so `test` also matches `tokio::test`); entries with `::` match the full path.
    pub test_attributes: Vec<String>,
    /// Cargo target kinds to scan.
    pub targets: Vec<TargetKind>,
    /// Glob patterns, relative to the workspace root, for files to skip.
    pub exclude: Vec<String>,
    /// Display titles for prefix groups.
    pub prefixes: BTreeMap<String, String>,
    pub check: CheckSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            spec: None,
            report_unannotated_tests: true,
            test_attributes: ["test", "rstest", "test_case", "proptest", "quickcheck"]
                .map(String::from)
                .to_vec(),
            targets: vec![TargetKind::Lib, TargetKind::Bin, TargetKind::Test],
            exclude: Vec::new(),
            prefixes: BTreeMap::new(),
            check: CheckSettings::default(),
        }
    }
}

/// The optional `[covreq.check]` table used by `cargo covreq check`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CheckSettings {
    /// Gap kinds that fail the check.
    pub deny: Vec<GapKind>,
    /// Minimum leaf coverage percentage.
    pub min_coverage: f64,
}

impl Default for CheckSettings {
    fn default() -> Self {
        Self {
            deny: GapKind::ALL.to_vec(),
            min_coverage: 100.0,
        }
    }
}

/// A declared requirement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Requirement {
    pub id: ReqId,
    pub title: String,
    pub description: Option<String>,
    pub status: Status,
    /// 1-based line of the `id` key in the file.
    pub line: usize,
}

/// A non-fatal structural problem in the requirements file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub kind: GapKind,
    /// The ID the issue is about, as written.
    pub id: String,
    pub line: usize,
    pub message: String,
}

/// A problem that prevents the requirements file from being used at all.
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error("cannot read {}: {source}", path.display())]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{0}")]
    Invalid(String),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFile {
    #[serde(default)]
    covreq: Settings,
    #[serde(default)]
    requirement: Vec<RawRequirement>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRequirement {
    id: toml::Spanned<String>,
    title: String,
    description: Option<String>,
    #[serde(default)]
    status: Status,
}

/// A parsed requirements file.
#[derive(Debug, Clone)]
pub struct Registry {
    pub path: Option<PathBuf>,
    pub settings: Settings,
    pub requirements: BTreeMap<ReqId, Requirement>,
    pub issues: Vec<Issue>,
}

impl Registry {
    /// Reads and parses a requirements file.
    pub fn load(path: &Path) -> Result<Self, LoadError> {
        let src = std::fs::read_to_string(path).map_err(|source| LoadError::Io {
            path: path.to_owned(),
            source,
        })?;
        let mut reg = Self::parse(&src).map_err(|e| match e {
            LoadError::Invalid(msg) => LoadError::Invalid(format!("{}: {msg}", path.display())),
            other => other,
        })?;
        reg.path = Some(path.to_owned());
        Ok(reg)
    }

    /// Parses requirements file contents. Structural problems are collected in `issues`.
    #[cfg_attr(any(), covreq::req("CR-2.1", "CR-2.2"))]
    pub fn parse(src: &str) -> Result<Self, LoadError> {
        let raw: RawFile = toml::from_str(src).map_err(|e| LoadError::Invalid(e.to_string()))?;
        validate_settings(&raw.covreq)?;

        let mut requirements: BTreeMap<ReqId, Requirement> = BTreeMap::new();
        let mut issues = Vec::new();
        for r in raw.requirement {
            let line = line_of(src, r.id.span().start);
            let raw_id = r.id.into_inner();
            if r.title.trim().is_empty() {
                return Err(LoadError::Invalid(format!(
                    "requirement `{raw_id}` (line {line}): title must not be empty"
                )));
            }
            let id = match ReqId::parse(&raw_id) {
                Ok(id) => id,
                Err(e) => {
                    issues.push(Issue {
                        kind: GapKind::MalformedId,
                        id: raw_id,
                        line,
                        message: e.to_string(),
                    });
                    continue;
                }
            };
            if let Some(first) = requirements.get(&id) {
                issues.push(Issue {
                    kind: GapKind::DuplicateId,
                    id: raw_id,
                    line,
                    message: format!("`{id}` is already declared on line {}", first.line),
                });
                continue;
            }
            requirements.insert(
                id.clone(),
                Requirement {
                    id,
                    title: r.title,
                    description: r.description,
                    status: r.status,
                    line,
                },
            );
        }

        let mut reg = Self {
            path: None,
            settings: raw.covreq,
            requirements,
            issues,
        };
        reg.check_hierarchy();
        Ok(reg)
    }

    /// SPEC rules 7 and 13.
    #[cfg_attr(any(), covreq::req("CR-2.2"))]
    fn check_hierarchy(&mut self) {
        let mut reported = std::collections::BTreeSet::new();
        for req in self.requirements.values() {
            for ancestor in req.id.ancestors() {
                if !self.requirements.contains_key(&ancestor) && reported.insert(ancestor.clone()) {
                    self.issues.push(Issue {
                        kind: GapKind::MissingAncestor,
                        id: ancestor.to_string(),
                        line: req.line,
                        message: format!(
                            "`{ancestor}` is not declared but its descendant `{}` is (SPEC rule 7)",
                            req.id
                        ),
                    });
                }
            }
            if let Some(parent) = req.id.ancestors().find_map(|a| self.requirements.get(&a))
                && req.status > parent.status
            {
                self.issues.push(Issue {
                    kind: GapKind::StatusConflict,
                    id: req.id.to_string(),
                    line: req.line,
                    message: format!(
                        "`{}` is {} but its ancestor `{}` is {} (SPEC rule 13)",
                        req.id, req.status, parent.id, parent.status
                    ),
                });
            }
        }
        self.issues.sort_by_key(|i| i.line);
    }

    pub fn get(&self, id: &ReqId) -> Option<&Requirement> {
        self.requirements.get(id)
    }

    /// Status after applying ancestors: a requirement is never more active than any declared
    /// ancestor, even when the file violates SPEC rule 13.
    #[cfg_attr(any(), covreq::req("CR-2.3"))]
    pub fn effective_status(&self, id: &ReqId) -> Status {
        let own = self.get(id).map_or(Status::Active, |r| r.status);
        id.ancestors()
            .filter_map(|a| self.get(&a).map(|r| r.status))
            .fold(own, Status::min)
    }

    /// The closest declared ID to `input`, for "did you mean" hints.
    #[cfg_attr(any(), covreq::req("CR-2.4"))]
    pub fn suggest(&self, input: &str) -> Option<&ReqId> {
        let limit = (input.len() / 3).clamp(1, 3);
        self.requirements
            .keys()
            .map(|id| (levenshtein(input, id.as_str()), id))
            .filter(|(d, _)| *d <= limit)
            .min_by_key(|(d, _)| *d)
            .map(|(_, id)| id)
    }
}

#[cfg_attr(any(), covreq::req("CR-2.1"))]
fn validate_settings(s: &Settings) -> Result<(), LoadError> {
    if let Some(spec) = &s.spec {
        let major = spec.split('.').next().and_then(|m| m.parse::<u32>().ok());
        if major != Some(SPEC_MAJOR) {
            return Err(LoadError::Invalid(format!(
                "covreq.spec = \"{spec}\" is not supported; this version implements spec {SPEC_MAJOR}.x"
            )));
        }
    }
    if !(0.0..=100.0).contains(&s.check.min_coverage) {
        return Err(LoadError::Invalid(format!(
            "covreq.check.min_coverage must be between 0 and 100, got {}",
            s.check.min_coverage
        )));
    }
    for prefix in s.prefixes.keys() {
        if let Err(e) = ReqId::parse(&format!("{prefix}-1")) {
            return Err(LoadError::Invalid(format!(
                "covreq.prefixes: `{prefix}` is not a valid prefix: {} (SPEC rule {})",
                e.reason(),
                e.rule()
            )));
        }
    }
    if s.test_attributes.iter().any(|a| a.trim().is_empty()) {
        return Err(LoadError::Invalid(
            "covreq.test_attributes must not contain empty entries".into(),
        ));
    }
    Ok(())
}

fn line_of(src: &str, offset: usize) -> usize {
    src[..offset.min(src.len())].matches('\n').count() + 1
}

/// Edit distance, used for suggestions.
pub fn levenshtein(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut cur = vec![i + 1; b.len() + 1];
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != *cb);
            cur[j + 1] = (prev[j] + cost).min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        prev = cur;
    }
    prev[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg_attr(any(), covreq::req("CR-2.2", "CR-2.3"))]
    #[test]
    fn collects_structural_issues() {
        let src = r#"
[[requirement]]
id = "SW-1"
title = "Root"
status = "draft"

[[requirement]]
id = "SW-1.1"
title = "Child"

[[requirement]]
id = "SW-1"
title = "Dup"

[[requirement]]
id = "SW-2.1"
title = "Orphan"

[[requirement]]
id = "sw-3"
title = "Bad"
"#;
        let reg = Registry::parse(src).unwrap();
        let kinds: Vec<_> = reg.issues.iter().map(|i| (i.kind, i.line)).collect();
        assert_eq!(
            kinds,
            [
                (GapKind::StatusConflict, 8),
                (GapKind::DuplicateId, 12),
                (GapKind::MissingAncestor, 16),
                (GapKind::MalformedId, 20),
            ]
        );
        let child = ReqId::parse("SW-1.1").unwrap();
        assert_eq!(reg.effective_status(&child), Status::Draft);
    }

    #[cfg_attr(any(), covreq::req("CR-2.1"))]
    #[test]
    fn rejects_unknown_keys_and_bad_settings() {
        assert!(
            Registry::parse("[[requirement]]\nid = \"A-1\"\ntitle = \"x\"\nowner = \"me\"")
                .is_err()
        );
        assert!(Registry::parse("[covreq]\nspec = \"2.0.0\"").is_err());
        assert!(Registry::parse("[covreq.check]\nmin_coverage = 120.0").is_err());
        assert!(Registry::parse("[covreq.check]\ndeny = [\"nope\"]").is_err());
        assert!(Registry::parse("[[requirement]]\nid = \"A-1\"\ntitle = \" \"").is_err());
    }

    #[cfg_attr(any(), covreq::req("CR-2.4"))]
    #[test]
    fn suggests_close_ids() {
        let reg = Registry::parse("[[requirement]]\nid = \"SW-1\"\ntitle = \"x\"\n[[requirement]]\nid = \"SW-1.2\"\ntitle = \"y\"").unwrap();
        assert_eq!(reg.suggest("SW-1.3").map(ReqId::as_str), Some("SW-1.2"));
        assert_eq!(reg.suggest("HMI-77"), None);
    }
}
