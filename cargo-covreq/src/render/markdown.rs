//! Markdown report for pull request comments and CI job summaries.

use std::fmt::Write;

use super::{coverage_text, gap_detail, gap_subject};
use crate::analysis::Node;
use crate::view::{View, describe, headline};

fn icon(node: &Node) -> &'static str {
    match super::class(node) {
        "covered" => "✅",
        "partial" => "🟡",
        "gap" => "❌",
        "undeclared" => "❔",
        _ => "⚪",
    }
}

/// Escapes text for a table cell.
fn cell(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ")
}

#[covreq::req("CR-6.4")]
pub fn render(view: &View<'_>) -> String {
    let a = view.analysis;
    let mut out = String::new();
    let _ = writeln!(out, "# Requirements traceability\n");
    let _ = writeln!(out, "{}\n", headline(a));

    let groups = view.groups();
    if !groups.is_empty() {
        let _ = writeln!(out, "| Prefix | Title | Covered leaves |");
        let _ = writeln!(out, "|---|---|---|");
        for g in &groups {
            let _ = writeln!(
                out,
                "| {} | {} | {} |",
                g.group.prefix,
                cell(g.group.title.as_deref().unwrap_or("")),
                coverage_text(g.leaves_covered, g.leaves_total)
            );
        }
        out.push('\n');
    }

    for g in &groups {
        match &g.group.title {
            Some(t) => {
                let _ = writeln!(out, "## {}: {t}\n", g.group.prefix);
            }
            None => {
                let _ = writeln!(out, "## {}\n", g.group.prefix);
            }
        }
        for (node, level) in view.flatten(g) {
            let indent = "  ".repeat(level - 1);
            let _ = writeln!(
                out,
                "{indent}- {} **{}** {}: {}",
                icon(node),
                node.id,
                node.title,
                describe(node)
            );
            if view.opts.verbose {
                for item in view.items(node) {
                    let _ = writeln!(
                        out,
                        "{indent}  - {} `{}` (`{}`)",
                        item.role.as_str(),
                        item.path,
                        item.location()
                    );
                }
            }
        }
        out.push('\n');
    }

    let gaps = view.gaps();
    if gaps.is_empty() {
        let _ = writeln!(out, "No gaps.");
    } else {
        let _ = writeln!(out, "## Gaps ({})\n", gaps.len());
        let _ = writeln!(out, "| Kind | Subject | Location | Detail |");
        let _ = writeln!(out, "|---|---|---|---|");
        for g in gaps {
            let loc = g.location().map(|l| format!("`{l}`")).unwrap_or_default();
            let _ = writeln!(
                out,
                "| {} | `{}` | {loc} | {} |",
                g.kind,
                cell(&gap_subject(a, g)),
                cell(&gap_detail(a, g))
            );
        }
    }
    out
}
