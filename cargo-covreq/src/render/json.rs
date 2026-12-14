//! Machine-readable report. Always complete: view filters do not apply.

use serde::Serialize;

use crate::analysis::{Analysis, Gap, Node, PrefixGroup, Summary};
use crate::model::Item;

/// Bumped on breaking changes to the JSON layout.
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Serialize)]
struct Report<'a> {
    schema_version: u32,
    spec_version: &'static str,
    tool_version: &'static str,
    requirements_file: &'a str,
    summary: &'a Summary,
    prefixes: &'a [PrefixGroup],
    requirements: Vec<&'a Node>,
    items: &'a [Item],
    gaps: &'a [Gap],
    warnings: &'a [String],
}

#[covreq::req("CR-6.3")]
pub fn render(a: &Analysis) -> String {
    let report = Report {
        schema_version: SCHEMA_VERSION,
        spec_version: covreq_core::SPEC_VERSION,
        tool_version: env!("CARGO_PKG_VERSION"),
        requirements_file: &a.requirements_file,
        summary: &a.summary,
        prefixes: &a.prefixes,
        requirements: a.nodes.values().collect(),
        items: &a.items,
        gaps: &a.gaps,
        warnings: &a.warnings,
    };
    let mut s = serde_json::to_string_pretty(&report).expect("report serializes");
    s.push('\n');
    s
}
