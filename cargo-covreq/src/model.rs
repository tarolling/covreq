//! Code items discovered by the scanner.

use covreq_core::{IdError, ReqId, TargetKind};
use serde::Serialize;

/// The syntactic kind of an annotated item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ItemKind {
    Fn,
    Method,
    Struct,
    Enum,
    Trait,
    Impl,
}

impl ItemKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ItemKind::Fn => "fn",
            ItemKind::Method => "method",
            ItemKind::Struct => "struct",
            ItemKind::Enum => "enum",
            ItemKind::Trait => "trait",
            ItemKind::Impl => "impl",
        }
    }
}

/// Whether an item implements or verifies requirements (SPEC rule 15).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Impl,
    Test,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Impl => "impl",
            Role::Test => "test",
        }
    }
}

/// One requirement ID written in a `#[req]` attribute.
#[derive(Debug, Clone, Serialize)]
pub struct Ref {
    #[serde(rename = "id")]
    pub raw: String,
    pub line: usize,
    #[serde(skip)]
    pub parsed: Result<ReqId, IdError>,
}

/// An annotated item, or a test function without annotations.
#[derive(Debug, Clone, Serialize)]
pub struct Item {
    pub index: usize,
    pub kind: ItemKind,
    pub role: Role,
    #[serde(rename = "crate")]
    pub krate: String,
    pub target: TargetKind,
    /// Fully qualified path, such as `my_crate::config::Config::load`.
    pub path: String,
    /// Short display name, such as `Config::load`.
    pub name: String,
    /// Path relative to the workspace root, with `/` separators.
    pub file: String,
    pub line: usize,
    pub refs: Vec<Ref>,
}

impl Item {
    pub fn location(&self) -> String {
        format!("{}:{}", self.file, self.line)
    }
}
