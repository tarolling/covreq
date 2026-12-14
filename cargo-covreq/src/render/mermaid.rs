//! Mermaid flowchart (renders in GitHub Markdown).

use std::collections::BTreeSet;
use std::fmt::Write;

use covreq_core::ReqId;

use super::class;
use crate::model::Role;
use crate::view::{View, describe};

const CLASSES: &[&str] = &[
    "covered fill:#d4edda,stroke:#28a745,color:#155724",
    "partial fill:#fff3cd,stroke:#d39e00,color:#856404",
    "gap fill:#f8d7da,stroke:#dc3545,color:#721c24",
    "draft fill:#eeeeee,stroke:#999999,color:#666666",
    "retired fill:#eeeeee,stroke:#999999,color:#999999,stroke-dasharray:3 3",
    "undeclared fill:#ffffff,stroke:#9c27b0,color:#6a1b9a,stroke-dasharray:4 2",
    "impl fill:#e7f1ff,stroke:#0d6efd,color:#084298",
    "test fill:#f3e8ff,stroke:#6f42c1,color:#3d1f74",
];

fn node_id(id: &ReqId) -> String {
    format!("r_{}", id.as_str().replace(['-', '.'], "_"))
}

fn escape(s: &str) -> String {
    s.replace('"', "#quot;")
        .replace('<', "#lt;")
        .replace('>', "#gt;")
}

#[covreq::req("CR-6.5")]
pub fn render(view: &View<'_>) -> String {
    let a = view.analysis;
    let mut out = String::from("flowchart LR\n");
    let mut classes: Vec<(&str, String)> = Vec::new();
    let mut edges = Vec::new();
    let mut items = BTreeSet::new();

    for g in view.groups() {
        let label = match &g.group.title {
            Some(t) => format!("{}: {t}", g.group.prefix),
            None => g.group.prefix.clone(),
        };
        let _ = writeln!(
            out,
            "    subgraph p_{}[\"{}\"]",
            g.group.prefix,
            escape(&label)
        );
        let mut shown = BTreeSet::new();
        for (node, _) in view.flatten(&g) {
            let id = node_id(&node.id);
            let _ = writeln!(
                out,
                "        {id}[\"<b>{}</b><br/>{}<br/><i>{}</i>\"]",
                node.id,
                escape(&node.title),
                escape(&describe(node))
            );
            classes.push((class(node), id.clone()));
            if let Some(p) = &node.parent
                && shown.contains(p)
            {
                edges.push(format!("    {} --> {id}", node_id(p)));
            }
            shown.insert(node.id.clone());
            if view.opts.verbose {
                for item in view.items(node) {
                    items.insert(item.index);
                    edges.push(format!("    {id} -.- i_{}", item.index));
                }
            }
        }
        let _ = writeln!(out, "    end");
    }
    for i in items {
        let item = &a.items[i];
        let label = format!("{}<br/>{}", escape(&item.name), escape(&item.location()));
        let shape = match item.role {
            Role::Impl => format!("i_{i}([\"{label}\"])"),
            Role::Test => format!("i_{i}{{{{\"{label}\"}}}}"),
        };
        let _ = writeln!(out, "    {shape}");
        classes.push((item.role.as_str(), format!("i_{i}")));
    }
    for e in edges {
        let _ = writeln!(out, "{e}");
    }
    for c in CLASSES {
        let _ = writeln!(out, "    classDef {c}");
    }
    classes.sort();
    for chunk in classes.chunk_by(|x, y| x.0 == y.0) {
        let ids: Vec<&str> = chunk.iter().map(|(_, id)| id.as_str()).collect();
        let _ = writeln!(out, "    class {} {}", ids.join(","), chunk[0].0);
    }
    out
}
