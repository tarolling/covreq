//! Gap categories shared by the CLI, configuration, and reports.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// A kind of traceability gap. Names are the kebab-case strings used in configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GapKind {
    /// An ID in code or `requirements.toml` violates the spec.
    MalformedId,
    /// Code references an ID that is not declared.
    UnknownId,
    /// A declared requirement's ancestor is not declared (SPEC rule 7).
    MissingAncestor,
    /// The same ID is declared more than once.
    DuplicateId,
    /// A requirement is more active than its parent (SPEC rule 13).
    StatusConflict,
    /// Code references a retired requirement (SPEC rule 12).
    RetiredReference,
    /// An active leaf has no implementation.
    Unimplemented,
    /// An active leaf has no test.
    Untested,
    /// A test function references no requirement.
    UnannotatedTest,
}

impl GapKind {
    pub const ALL: [GapKind; 9] = [
        GapKind::MalformedId,
        GapKind::UnknownId,
        GapKind::MissingAncestor,
        GapKind::DuplicateId,
        GapKind::StatusConflict,
        GapKind::RetiredReference,
        GapKind::Unimplemented,
        GapKind::Untested,
        GapKind::UnannotatedTest,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            GapKind::MalformedId => "malformed-id",
            GapKind::UnknownId => "unknown-id",
            GapKind::MissingAncestor => "missing-ancestor",
            GapKind::DuplicateId => "duplicate-id",
            GapKind::StatusConflict => "status-conflict",
            GapKind::RetiredReference => "retired-reference",
            GapKind::Unimplemented => "unimplemented",
            GapKind::Untested => "untested",
            GapKind::UnannotatedTest => "unannotated-test",
        }
    }

    /// Structural problems with IDs or the requirements file, as opposed to coverage gaps.
    pub fn is_structural(self) -> bool {
        !matches!(
            self,
            GapKind::Unimplemented | GapKind::Untested | GapKind::UnannotatedTest
        )
    }
}

impl fmt::Display for GapKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for GapKind {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        GapKind::ALL
            .into_iter()
            .find(|k| k.as_str() == s)
            .ok_or_else(|| {
                let names: Vec<_> = GapKind::ALL.iter().map(|k| k.as_str()).collect();
                format!(
                    "unknown gap kind `{s}`; expected one of: {}",
                    names.join(", ")
                )
            })
    }
}
