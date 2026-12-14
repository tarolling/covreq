//! Graphviz DOT graph, one cluster per prefix.

use std::collections::BTreeSet;
use std::fmt::Write;

use covreq_core::ReqId;

use super::class;
use crate::model::Role;
use crate::view::{View, describe};

fn node_id(id: &ReqId) -> String {
    format!("\"{id}\"")
}

fn escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', " ")
}

/// (fill, border, text) colors per display class.
fn colors(class: &str) -> (&'static str, &'static str, &'static str) {
    match class {
        "covered" => ("#d4edda", "#28a745", "#155724"),
        "partial" => ("#fff3cd", "#d39e00", "#856404"),
        "gap" => ("#f8d7da", "#dc3545", "#721c24"),
        "undeclared" => ("#ffffff", "#9c27b0", "#6a1b9a"),
        "impl" => ("#e7f1ff", "#0d6efd", "#084298"),
        "test" => ("#f3e8ff", "#6f42c1", "#3d1f74"),
        _ => ("#eeeeee", "#999999", "#666666"),
    }
}

fn style(class: &str) -> String {
    let (fill, border, text) = colors(class);
    let dashed = if matches!(class, "undeclared" | "retired") {
        ",dashed"
    } else {
        ""
    };
    format!(
        "fillcolor=\"{fill}\", color=\"{border}\", fontcolor=\"{text}\", style=\"rounded,filled{dashed}\""
    )
}

#[covreq::req("CR-6.6")]
pub fn render(view: &View<'_>) -> String {
    let a = view.analysis;
    let mut out = String::from(
        "digraph covreq {\n    rankdir=LR;\n    node [shape=box, fontname=\"Helvetica\", fontsize=10];\n    edge [color=\"#888888\"];\n",
    );
    let mut edges = Vec::new();
    let mut items = BTreeSet::new();

    for g in view.groups() {
        let label = match &g.group.title {
            Some(t) => format!("{}: {t}", g.group.prefix),
            None => g.group.prefix.clone(),
        };
        let _ = writeln!(out, "    subgraph \"cluster_{}\" {{", g.group.prefix);
        let _ = writeln!(out, "        label=\"{}\";", escape(&label));
        let _ = writeln!(out, "        color=\"#cccccc\";");
        let mut shown = BTreeSet::new();
        for (node, _) in view.flatten(&g) {
            let id = node_id(&node.id);
            let _ = writeln!(
                out,
                "        {id} [label=\"{}\\n{}\\n{}\", {}];",
                node.id,
                escape(&node.title),
                escape(&describe(node)),
                style(class(node))
            );
            if let Some(p) = &node.parent
                && shown.contains(p)
            {
                edges.push(format!("    {} -> {id};", node_id(p)));
            }
            shown.insert(node.id.clone());
            if view.opts.verbose {
                for item in view.items(node) {
                    items.insert(item.index);
                    edges.push(format!(
                        "    {id} -> \"item {}\" [style=dashed, arrowhead=none];",
                        item.index
                    ));
                }
            }
        }
        let _ = writeln!(out, "    }}");
    }
    for i in items {
        let item = &a.items[i];
        let shape = match item.role {
            Role::Impl => "box",
            Role::Test => "hexagon",
        };
        let _ = writeln!(
            out,
            "    \"item {i}\" [shape={shape}, label=\"{}\\n{}\", {}];",
            escape(&item.name),
            escape(&item.location()),
            style(item.role.as_str())
        );
    }
    for e in edges {
        let _ = writeln!(out, "{e}");
    }
    out.push_str("}\n");
    out
}
