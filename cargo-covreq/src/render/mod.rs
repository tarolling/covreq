//! Output formats.

mod dot;
mod html;
mod json;
mod markdown;
mod mermaid;
mod terminal;

use covreq_core::{GapKind, Status};

use crate::analysis::{Analysis, Coverage, Gap, Node};
use crate::view::View;

pub use terminal::{gap_list, terminal};

/// File formats for `cargo covreq report`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Format {
    Json,
    Markdown,
    Html,
    Mermaid,
    Dot,
}

/// Renders a report. JSON ignores view filters and is always complete.
pub fn report(view: &View<'_>, format: Format) -> String {
    match format {
        Format::Json => json::render(view.analysis),
        Format::Markdown => markdown::render(view),
        Format::Html => html::render(view),
        Format::Mermaid => mermaid::render(view),
        Format::Dot => dot::render(view),
    }
}

/// Display class shared by the graphical formats.
pub(crate) fn class(node: &Node) -> &'static str {
    if !node.declared {
        return "undeclared";
    }
    match node.effective_status {
        Status::Draft => "draft",
        Status::Retired => "retired",
        Status::Active => match node.coverage {
            Coverage::Covered => "covered",
            Coverage::Partial => "partial",
            Coverage::Excluded => "draft",
            _ => "gap",
        },
    }
}

/// What a gap is about: a requirement ID or an item path.
pub(crate) fn gap_subject(a: &Analysis, g: &Gap) -> String {
    let item = g.item.and_then(|i| a.items.get(i));
    match (g.kind, &g.requirement, item) {
        (GapKind::UnannotatedTest, _, Some(item)) => item.path.clone(),
        (_, Some(r), _) => r.clone(),
        (_, None, Some(item)) => item.path.clone(),
        _ => String::new(),
    }
}

/// Extra context for a gap, beyond its kind, subject, and location.
pub(crate) fn gap_detail(a: &Analysis, g: &Gap) -> String {
    match g.kind {
        GapKind::Untested | GapKind::Unimplemented => g
            .requirement
            .as_deref()
            .and_then(|r| r.parse::<covreq_core::ReqId>().ok())
            .and_then(|id| a.node(&id))
            .map(|n| n.title.clone())
            .unwrap_or_default(),
        GapKind::UnannotatedTest => String::new(),
        _ => g.message.clone(),
    }
}

pub(crate) fn coverage_text(covered: usize, total: usize) -> String {
    format!(
        "{covered}/{total} ({:.1}%)",
        crate::analysis::percent(covered, total)
    )
}
