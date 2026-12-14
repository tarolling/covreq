//! Self-contained HTML report with a collapsible tree. Linked items are always listed.

use std::fmt::Write;

use super::{class, coverage_text, gap_detail, gap_subject};
use crate::analysis::Node;
use crate::view::{View, describe, headline};

const CSS: &str = r#"
:root { --fg:#1f2328; --muted:#59636e; --bg:#ffffff; --line:#d1d9e0; --code:#f6f8fa;
  --covered:#1a7f37; --partial:#9a6700; --gap:#cf222e; --draft:#6e7781; --undeclared:#8250df; }
@media (prefers-color-scheme: dark) {
  :root { --fg:#e6edf3; --muted:#9198a1; --bg:#0d1117; --line:#3d444d; --code:#161b22;
    --covered:#3fb950; --partial:#d29922; --gap:#f85149; --draft:#9198a1; --undeclared:#ab7df8; }
}
body { font: 14px/1.5 system-ui, sans-serif; color: var(--fg); background: var(--bg); margin: 2rem auto; max-width: 70rem; padding: 0 1rem; }
h1 { margin-bottom: .25rem; }
.headline { color: var(--muted); margin-top: 0; }
code { font: 12px ui-monospace, monospace; background: var(--code); padding: .1rem .3rem; border-radius: 4px; }
table { border-collapse: collapse; margin: 1rem 0; }
th, td { border: 1px solid var(--line); padding: .3rem .6rem; text-align: left; vertical-align: top; }
ul.tree { list-style: none; padding-left: 1.25rem; margin: 0; border-left: 1px solid var(--line); }
section > ul.tree { border-left: none; padding-left: 0; }
summary { cursor: pointer; padding: .15rem 0; }
.badge { display: inline-block; min-width: 12rem; font-size: 12px; font-weight: 600; }
.covered { color: var(--covered); } .partial { color: var(--partial); } .gap { color: var(--gap); }
.draft, .retired { color: var(--draft); } .undeclared { color: var(--undeclared); }
.desc { color: var(--muted); margin: .1rem 0 .3rem 12.5rem; white-space: pre-wrap; }
ul.items { list-style: none; margin: 0 0 .3rem 12.5rem; padding: 0; }
.role { display: inline-block; width: 2.5rem; color: var(--muted); }
.loc { color: var(--muted); font-size: 12px; }
footer { color: var(--muted); margin-top: 2rem; font-size: 12px; }
"#;

/// Escapes text for HTML content and attributes.
fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

#[covreq::req("CR-6.7")]
pub fn render(view: &View<'_>) -> String {
    let a = view.analysis;
    let mut out = String::new();
    let _ = write!(
        out,
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <title>Requirements traceability</title>\n<style>{CSS}</style>\n</head>\n<body>\n"
    );
    let _ = writeln!(out, "<h1>Requirements traceability</h1>");
    let _ = writeln!(out, "<p class=\"headline\">{}</p>", esc(&headline(a)));

    let groups = view.groups();
    if !groups.is_empty() {
        let _ = writeln!(
            out,
            "<table>\n<tr><th>Prefix</th><th>Title</th><th>Covered leaves</th></tr>"
        );
        for g in &groups {
            let _ = writeln!(
                out,
                "<tr><td><a href=\"#prefix-{p}\">{p}</a></td><td>{}</td><td>{}</td></tr>",
                esc(g.group.title.as_deref().unwrap_or("")),
                coverage_text(g.leaves_covered, g.leaves_total),
                p = g.group.prefix,
            );
        }
        let _ = writeln!(out, "</table>");
    }

    for g in &groups {
        let title = g
            .group
            .title
            .as_deref()
            .map(|t| format!(": {}", esc(t)))
            .unwrap_or_default();
        let _ = writeln!(
            out,
            "<section id=\"prefix-{p}\">\n<h2>{p}{title}</h2>\n<ul class=\"tree\">",
            p = g.group.prefix
        );
        for root in &g.roots {
            node(view, root, 1, &mut out);
        }
        let _ = writeln!(out, "</ul>\n</section>");
    }

    let gaps = view.gaps();
    let _ = writeln!(out, "<section id=\"gaps\">\n<h2>Gaps ({})</h2>", gaps.len());
    if !gaps.is_empty() {
        let _ = writeln!(
            out,
            "<table>\n<tr><th>Kind</th><th>Subject</th><th>Location</th><th>Detail</th></tr>"
        );
        for g in gaps {
            let cls = if g.kind.is_structural() {
                "gap"
            } else {
                "partial"
            };
            let _ = writeln!(
                out,
                "<tr><td class=\"{cls}\">{}</td><td><code>{}</code></td><td class=\"loc\">{}</td><td>{}</td></tr>",
                g.kind,
                esc(&gap_subject(a, g)),
                esc(&g.location().unwrap_or_default()),
                esc(&gap_detail(a, g))
            );
        }
        let _ = writeln!(out, "</table>");
    }
    let _ = writeln!(out, "</section>");
    let _ = writeln!(
        out,
        "<footer>Generated by cargo-covreq {} from <code>{}</code> (covreq ID Spec {}).</footer>\n</body>\n</html>",
        env!("CARGO_PKG_VERSION"),
        esc(&a.requirements_file),
        covreq_core::SPEC_VERSION
    );
    out
}

fn node(view: &View<'_>, n: &Node, level: usize, out: &mut String) {
    let cls = class(n);
    let children = view.children(n, level);
    let items = view.items(n);
    let open = if children.is_empty() { "" } else { " open" };
    let _ = writeln!(
        out,
        "<li><details{open}><summary><span class=\"badge {cls}\">{}</span> <code>{}</code> {}</summary>",
        esc(&describe(n)),
        n.id,
        esc(&n.title)
    );
    if let Some(d) = &n.description {
        let _ = writeln!(out, "<div class=\"desc\">{}</div>", esc(d.trim()));
    }
    if !items.is_empty() {
        let _ = writeln!(out, "<ul class=\"items\">");
        for item in items {
            let _ = writeln!(
                out,
                "<li><span class=\"role\">{}</span><code>{}</code> <span class=\"loc\">{}</span></li>",
                item.role.as_str(),
                esc(&item.path),
                esc(&item.location())
            );
        }
        let _ = writeln!(out, "</ul>");
    }
    if !children.is_empty() {
        let _ = writeln!(out, "<ul class=\"tree\">");
        for c in children {
            node(view, c, level + 1, out);
        }
        let _ = writeln!(out, "</ul>");
    }
    let _ = writeln!(out, "</details></li>");
}
