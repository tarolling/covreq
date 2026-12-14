//! Colored tree for the terminal. Output always contains ANSI styles; the caller strips them
//! when color is off (see `anstream`).

use std::fmt::Write;

use anstyle::{AnsiColor, Style};
use covreq_core::Status;

use super::{coverage_text, gap_detail, gap_subject};
use crate::analysis::{Analysis, Coverage, Gap, Node};
use crate::view::{View, describe, headline, plural};

const OK: Style = AnsiColor::Green.on_default();
const WARN: Style = AnsiColor::Yellow.on_default();
const BAD: Style = AnsiColor::Red.on_default();
const ODD: Style = AnsiColor::Magenta.on_default();
const DIM: Style = Style::new().dimmed();
const BOLD: Style = Style::new().bold();

/// Rows wider than this are not used to align the right-hand column.
const MAX_ALIGN: usize = 72;

struct Row {
    plain_width: usize,
    left: String,
    right: String,
}

fn icon(node: &Node) -> (&'static str, Style) {
    if !node.declared {
        return ("?", ODD);
    }
    match node.effective_status {
        Status::Draft => ("○", DIM),
        Status::Retired => ("⊘", DIM),
        Status::Active => match node.coverage {
            Coverage::Covered => ("✔", OK),
            Coverage::Partial => ("◐", WARN),
            Coverage::Excluded => ("○", DIM),
            _ => ("✘", BAD),
        },
    }
}

/// Renders the tree and gap list.
#[covreq::req("CR-6.1")]
pub fn terminal(view: &View<'_>) -> String {
    let a = view.analysis;
    let mut out = String::new();
    let _ = writeln!(out, "{BOLD}covreq:{BOLD:#} {}", headline(a));

    let mut rows = Vec::new();
    for group in view.groups() {
        rows.push(None);
        let title = group.group.title.as_deref().unwrap_or("");
        let plain = format!("{}  {title}", group.group.prefix);
        rows.push(Some(Row {
            plain_width: plain.chars().count(),
            left: format!("{BOLD}{}{BOLD:#}  {title}", group.group.prefix),
            right: coverage_text(group.leaves_covered, group.leaves_total),
        }));
        let n = group.roots.len();
        for (i, root) in group.roots.iter().enumerate() {
            walk(view, root, "", i + 1 == n, 1, &mut rows);
        }
    }
    let width = rows
        .iter()
        .flatten()
        .map(|r| r.plain_width)
        .filter(|w| *w <= MAX_ALIGN)
        .max()
        .unwrap_or(0);
    for row in &rows {
        match row {
            None => out.push('\n'),
            Some(r) => {
                let pad = width.saturating_sub(r.plain_width) + 2;
                let _ = writeln!(out, "{}{:pad$}{}", r.left, "", r.right);
            }
        }
    }
    let hidden = hidden_hint(view);
    if rows.is_empty() {
        let what = if view.opts.gaps_only {
            "no requirements with gaps"
        } else {
            "no requirements to show"
        };
        let what = match hidden {
            Some(h) => format!("{what} ({h})"),
            None => what.to_owned(),
        };
        let _ = writeln!(out, "\n{DIM}{what}{DIM:#}");
    } else if let Some(h) = hidden
        && !view.opts.gaps_only
    {
        let _ = writeln!(out, "\n{DIM}{h}{DIM:#}");
    }

    let gaps = view.gaps();
    if !gaps.is_empty() {
        let _ = writeln!(out, "\n{BOLD}Gaps ({}){BOLD:#}", gaps.len());
        out.push_str(&gap_list(a, &gaps, 2));
    }
    out
}

/// Counts declared requirements in scope that the view hides by status.
fn hidden_hint(view: &View<'_>) -> Option<String> {
    let in_scope = |status| {
        view.analysis
            .nodes
            .values()
            .filter(|n| n.declared && n.effective_status == status && view.in_scope(&n.id))
            .count()
    };
    let hidden: Vec<String> = [
        (Status::Draft, view.opts.show_drafts, "--show-drafts"),
        (Status::Retired, view.opts.show_retired, "--show-retired"),
    ]
    .into_iter()
    .filter(|(_, shown, _)| !shown)
    .filter_map(|(status, _, flag)| {
        let n = in_scope(status);
        let noun = format!("{} requirement", status.as_str());
        (n > 0).then(|| format!("{} hidden, use {flag}", plural(n, &noun)))
    })
    .collect();
    (!hidden.is_empty()).then(|| hidden.join("; "))
}

/// One aligned line per gap: kind, subject, location, and detail.
#[covreq::req("CR-6.1")]
pub fn gap_list(a: &Analysis, gaps: &[&Gap], indent: usize) -> String {
    let mut out = String::new();
    let subjects: Vec<String> = gaps.iter().map(|g| gap_subject(a, g)).collect();
    let kind_w = gaps
        .iter()
        .map(|g| g.kind.as_str().len())
        .max()
        .unwrap_or(0);
    let locations: Vec<String> = gaps
        .iter()
        .map(|g| g.location().unwrap_or_default())
        .collect();
    let width = |cells: &[String]| {
        cells
            .iter()
            .map(|s| s.chars().count())
            .filter(|w| *w <= 40)
            .max()
            .unwrap_or(0)
    };
    let (subj_w, loc_w) = (width(&subjects), width(&locations));
    for ((g, subject), loc) in gaps.iter().zip(&subjects).zip(&locations) {
        let style = if g.kind.is_structural() { BAD } else { WARN };
        let mut line = format!(
            "{:indent$}{style}{:kind_w$}{style:#}  {subject:subj_w$}  {loc:loc_w$}",
            "",
            g.kind.as_str()
        );
        let detail = gap_detail(a, g);
        if !detail.is_empty() {
            let _ = write!(line, "  {DIM}{detail}{DIM:#}");
        }
        let _ = writeln!(out, "{}", line.trim_end());
    }
    out
}

fn walk(
    view: &View<'_>,
    node: &Node,
    prefix: &str,
    last: bool,
    level: usize,
    rows: &mut Vec<Option<Row>>,
) {
    let connector = if last { "└── " } else { "├── " };
    let (icon, style) = icon(node);
    let faded = node.effective_status != Status::Active || !node.declared;
    let title_style = if faded { DIM } else { Style::new() };
    let plain = format!("{prefix}{connector}{icon} {}  {}", node.id, node.title);
    rows.push(Some(Row {
        plain_width: plain.chars().count(),
        left: format!(
            "{prefix}{connector}{style}{icon}{style:#} {BOLD}{}{BOLD:#}  {title_style}{}{title_style:#}",
            node.id, node.title
        ),
        right: format!("{style}{}{style:#}", describe(node)),
    }));

    let child_prefix = format!("{prefix}{}", if last { "    " } else { "│   " });
    let children = view.children(node, level);
    if view.opts.verbose {
        let bar = if children.is_empty() { " " } else { "│" };
        for item in view.items(node) {
            let plain = format!("{child_prefix}{bar} {} {}", item.role.as_str(), item.path);
            rows.push(Some(Row {
                plain_width: plain.chars().count(),
                left: format!(
                    "{child_prefix}{bar} {DIM}{}{DIM:#} {}",
                    item.role.as_str(),
                    item.path
                ),
                right: format!("{DIM}{}{DIM:#}", item.location()),
            }));
        }
    }
    let n = children.len();
    for (i, child) in children.into_iter().enumerate() {
        walk(view, child, &child_prefix, i + 1 == n, level + 1, rows);
    }
}
