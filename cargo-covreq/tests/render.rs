//! Renderer output for the `basic` fixture. Snapshots live in `tests/snapshots`; review
//! changes with `cargo insta review` or regenerate with `INSTA_UPDATE=always`.

mod common;

use cargo_covreq::analysis::Analysis;
use cargo_covreq::render::{self, Format};
use cargo_covreq::view::{View, ViewOptions};
use insta::assert_snapshot;

fn terminal(a: &Analysis, opts: &ViewOptions) -> String {
    anstream::adapter::strip_str(&render::terminal(&View::new(a, opts))).to_string()
}

fn report(a: &Analysis, opts: &ViewOptions, format: Format) -> String {
    render::report(&View::new(a, opts), format).replace(env!("CARGO_PKG_VERSION"), "[version]")
}

/// IDs shown in a view, with their depth.
fn shown(a: &Analysis, opts: &ViewOptions) -> Vec<String> {
    let view = View::new(a, opts);
    view.groups()
        .iter()
        .flat_map(|g| view.flatten(g))
        .map(|(n, level)| format!("{}{}", "  ".repeat(level - 1), n.id))
        .collect()
}

fn verbose() -> ViewOptions {
    ViewOptions {
        verbose: true,
        ..ViewOptions::default()
    }
}

#[test]
#[covreq::req("CR-6.1")]
fn terminal_tree() {
    let a = common::analyze("basic");
    assert_snapshot!("terminal", terminal(&a, &ViewOptions::default()));
    assert_snapshot!("terminal_verbose", terminal(&a, &verbose()));

    let styled = render::terminal(&View::new(&a, &ViewOptions::default()));
    assert!(
        styled.contains("\x1b["),
        "styles are applied; the writer strips them"
    );
}

#[test]
#[covreq::req("CR-6.2")]
fn view_filters() {
    let a = common::analyze("basic");
    let all = shown(&a, &ViewOptions::default());
    assert_eq!(
        all,
        [
            "CFG-1",
            "  CFG-1.1",
            "  CFG-1.2",
            "CFG-2",
            "  CFG-2.1",
            "  CFG-2.2",
            "CLI-1",
            "CLI-2",
            "  CLI-2.1",
        ]
    );

    let opts = ViewOptions {
        show_drafts: true,
        show_retired: true,
        ..ViewOptions::default()
    };
    let with_hidden = shown(&a, &opts);
    assert!(with_hidden.contains(&"  CFG-1.3".to_owned()));
    assert!(with_hidden.contains(&"CFG-3".to_owned()));

    let opts = ViewOptions {
        gaps_only: true,
        ..ViewOptions::default()
    };
    assert_eq!(
        shown(&a, &opts),
        ["CFG-2", "  CFG-2.2", "CLI-2", "  CLI-2.1"]
    );

    let opts = ViewOptions {
        root: Some("CFG-2".parse().unwrap()),
        ..ViewOptions::default()
    };
    assert_eq!(shown(&a, &opts), ["CFG-2", "  CFG-2.1", "  CFG-2.2"]);
    let view = View::new(&a, &opts);
    let gaps: Vec<_> = view.gaps().iter().map(|g| g.requirement.clone()).collect();
    assert_eq!(gaps, [Some("CFG-2.2".to_owned())], "gaps follow the scope");
    let group = &view.groups()[0];
    assert_eq!((group.leaves_covered, group.leaves_total), (1, 2));

    let opts = ViewOptions {
        prefixes: vec!["CLI".into()],
        depth: Some(1),
        ..ViewOptions::default()
    };
    assert_eq!(shown(&a, &opts), ["CLI-1", "CLI-2"]);
    assert_snapshot!("terminal_scoped", terminal(&a, &opts));

    let opts = ViewOptions {
        prefixes: vec!["NOPE".into()],
        ..ViewOptions::default()
    };
    assert!(shown(&a, &opts).is_empty());
    assert_snapshot!("terminal_empty", terminal(&a, &opts));

    let opts = ViewOptions {
        root: Some("CFG-1.3".parse().unwrap()),
        ..ViewOptions::default()
    };
    assert!(shown(&a, &opts).is_empty());
    assert!(
        terminal(&a, &opts).contains("(1 draft requirement hidden, use --show-drafts)"),
        "hints count only requirements in scope"
    );
}

#[test]
#[covreq::req("CR-6.3")]
fn json_report() {
    let a = common::analyze("basic");
    let scoped = ViewOptions {
        prefixes: vec!["CLI".into()],
        ..ViewOptions::default()
    };
    let json = report(&a, &ViewOptions::default(), Format::Json);
    assert_eq!(
        json,
        report(&a, &scoped, Format::Json),
        "JSON ignores filters"
    );

    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value["schema_version"], 1);
    assert_eq!(value["spec_version"], covreq_core::SPEC_VERSION);
    assert_eq!(
        value["requirements"].as_array().unwrap().len(),
        a.nodes.len()
    );
    assert_eq!(value["items"].as_array().unwrap().len(), a.items.len());
    assert_eq!(value["gaps"].as_array().unwrap().len(), a.gaps.len());
    assert_snapshot!("json", json);
}

#[test]
#[covreq::req("CR-6.4")]
fn markdown_report() {
    let a = common::analyze("basic");
    assert_snapshot!(
        "markdown",
        report(&a, &ViewOptions::default(), Format::Markdown)
    );
    assert_snapshot!("markdown_verbose", report(&a, &verbose(), Format::Markdown));
}

#[test]
#[covreq::req("CR-6.5")]
fn mermaid_report() {
    let a = common::analyze("basic");
    assert_snapshot!(
        "mermaid",
        report(&a, &ViewOptions::default(), Format::Mermaid)
    );
    assert_snapshot!("mermaid_verbose", report(&a, &verbose(), Format::Mermaid));
}

#[test]
#[covreq::req("CR-6.6")]
fn dot_report() {
    let a = common::analyze("basic");
    assert_snapshot!("dot", report(&a, &ViewOptions::default(), Format::Dot));
    assert_snapshot!("dot_verbose", report(&a, &verbose(), Format::Dot));
}

#[test]
#[covreq::req("CR-6.7")]
fn html_report() {
    let a = common::analyze("basic");
    let html = report(&a, &ViewOptions::default(), Format::Html);
    assert!(html.starts_with("<!DOCTYPE html>"));
    for external in ["<script src", "<link ", "url(http", "@import"] {
        assert!(
            !html.contains(external),
            "HTML must be self-contained: found {external}"
        );
    }
    assert_snapshot!("html", html);
}
