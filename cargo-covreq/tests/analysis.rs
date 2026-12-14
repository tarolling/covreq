//! Linking, coverage rollup, and gap detection.

mod common;

use cargo_covreq::analysis::{Analysis, AnalysisOptions, Coverage};
use cargo_covreq::model::{Item, ItemKind, Ref, Role};
use cargo_covreq::scan::{ScanIssue, ScanOutput};
use covreq_core::{GapKind, Registry, ReqId, Status, TargetKind};

/// Builds a requirements file from `(id, status)` pairs.
fn toml(reqs: &[(&str, &str)]) -> String {
    reqs.iter()
        .map(|(id, status)| {
            format!("[[requirement]]\nid = \"{id}\"\ntitle = \"T {id}\"\nstatus = \"{status}\"\n")
        })
        .collect()
}

/// Analyzes synthetic items: `(role, name, ids)`.
fn analyze(reqs: &str, items: &[(Role, &str, &[&str])], unannotated: bool) -> Analysis {
    let registry = Registry::parse(reqs).unwrap();
    let mut scan = ScanOutput::default();
    for (index, &(role, name, ids)) in items.iter().enumerate() {
        let line = index + 1;
        scan.items.push(Item {
            index,
            kind: ItemKind::Fn,
            role,
            krate: "demo".into(),
            target: TargetKind::Lib,
            path: format!("demo::{name}"),
            name: name.into(),
            file: "src/lib.rs".into(),
            line,
            refs: ids
                .iter()
                .map(|raw| Ref {
                    raw: raw.to_string(),
                    line,
                    parsed: ReqId::parse(raw),
                })
                .collect(),
        });
    }
    let opts = AnalysisOptions {
        report_unannotated_tests: unannotated,
    };
    Analysis::build(&registry, "requirements.toml".into(), scan, opts)
}

fn coverage(a: &Analysis, id: &str) -> Coverage {
    a.node(&id.parse().unwrap()).unwrap().coverage
}

fn paths(a: &Analysis, indexes: &[usize]) -> Vec<String> {
    indexes.iter().map(|&i| a.items[i].path.clone()).collect()
}

fn gaps(a: &Analysis) -> Vec<(GapKind, String)> {
    let mut gaps: Vec<_> = a
        .gaps
        .iter()
        .map(|g| {
            let subject = match (&g.requirement, g.item) {
                (Some(r), _) => r.clone(),
                (None, Some(i)) => a.items[i].path.clone(),
                (None, None) => String::new(),
            };
            (g.kind, subject)
        })
        .collect();
    gaps.sort();
    gaps
}

#[test]
#[covreq::req("CR-5.1")]
fn links_items_by_role() {
    let a = common::analyze("basic");
    let cases = [
        ("CFG-1", vec!["basic::Config"], vec![]),
        (
            "CFG-1.1",
            vec!["basic::config::parse"],
            vec!["basic::config::tests::parses"],
        ),
        ("CFG-2.2", vec!["basic::config::validate"], vec![]),
        (
            "CLI-1",
            vec!["basic::cli::version"],
            vec!["version::prints_version"],
        ),
        ("CLI-2.1", vec![], vec!["version::completions_work"]),
    ];
    for (id, impls, tests) in cases {
        let node = a.node(&id.parse().unwrap()).unwrap();
        assert_eq!(paths(&a, &node.impls), impls, "{id} impls");
        assert_eq!(paths(&a, &node.tests), tests, "{id} tests");
    }
    assert_eq!(a.summary.impl_items, 8);
    assert_eq!(a.summary.test_items, 5, "annotated tests only");
}

#[test]
#[covreq::req("CR-5.2")]
fn rolls_up_coverage_from_active_children() {
    let reqs = toml(&[
        ("P-1", "active"),
        ("P-1.1", "active"),
        ("P-1.2", "active"),
        ("P-1.3", "draft"),
        ("P-2", "active"),
        ("P-3", "active"),
        ("P-3.1", "retired"),
        ("P-4", "active"),
        ("P-5", "active"),
        ("P-5.1", "active"),
    ]);
    let a = analyze(
        &reqs,
        &[
            (Role::Impl, "a", &["P-1.1", "P-1"]),
            (Role::Test, "a_test", &["P-1.1"]),
            (Role::Impl, "b", &["P-1.2"]),
            (Role::Test, "c_test", &["P-2"]),
            (Role::Impl, "d", &["P-3"]),
            (Role::Test, "d_test", &["P-3"]),
        ],
        true,
    );
    for (id, expected) in [
        ("P-1.1", Coverage::Covered),
        ("P-1.2", Coverage::Untested),
        ("P-1.3", Coverage::Excluded),
        ("P-1", Coverage::Partial),
        ("P-2", Coverage::Unimplemented),
        ("P-3", Coverage::Covered),
        ("P-3.1", Coverage::Excluded),
        ("P-4", Coverage::Uncovered),
        ("P-5.1", Coverage::Uncovered),
        ("P-5", Coverage::Uncovered),
    ] {
        assert_eq!(coverage(&a, id), expected, "{id}");
    }
    let p1 = a.node(&"P-1".parse().unwrap()).unwrap();
    assert!(!p1.leaf);
    assert_eq!((p1.leaves_covered, p1.leaves_total), (1, 2));
    assert!(
        a.node(&"P-3".parse().unwrap()).unwrap().leaf,
        "only retired children"
    );
    assert_eq!((a.summary.leaves_covered, a.summary.leaves_total), (2, 6));
    assert!((a.summary.coverage_percent - 100.0 / 3.0).abs() < 1e-9);

    let basic = common::analyze("basic");
    assert_eq!(
        coverage(&basic, "CFG-1"),
        Coverage::Covered,
        "draft child ignored"
    );
    assert_eq!(coverage(&basic, "CFG-2"), Coverage::Partial);
    assert_eq!(
        (basic.summary.leaves_covered, basic.summary.leaves_total),
        (4, 6)
    );
}

#[test]
#[covreq::req("CR-5.3")]
fn reports_every_gap_kind() {
    let reqs = toml(&[
        ("P-1", "draft"),
        ("P-1.1", "active"),
        ("P-2", "active"),
        ("P-2", "active"),
        ("P-3", "retired"),
        ("p-4", "active"),
        ("Q-1.1", "active"),
    ]);
    let a = analyze(
        &reqs,
        &[
            (Role::Impl, "unknown", &["P-9"]),
            (Role::Impl, "retired", &["P-3"]),
            (Role::Impl, "malformed", &["P-01"]),
            (Role::Impl, "implemented", &["P-2"]),
            (Role::Test, "tested", &["Q-1.1"]),
            (Role::Test, "bare", &[]),
        ],
        true,
    );
    let expected = vec![
        (GapKind::MalformedId, "demo::malformed".to_owned()),
        (GapKind::MalformedId, "p-4".to_owned()),
        (GapKind::UnknownId, "P-9".to_owned()),
        (GapKind::MissingAncestor, "Q-1".to_owned()),
        (GapKind::DuplicateId, "P-2".to_owned()),
        (GapKind::StatusConflict, "P-1.1".to_owned()),
        (GapKind::RetiredReference, "P-3".to_owned()),
        (GapKind::Unimplemented, "Q-1.1".to_owned()),
        (GapKind::Untested, "P-2".to_owned()),
        (GapKind::UnannotatedTest, "demo::bare".to_owned()),
    ];
    let mut sorted = expected.clone();
    sorted.sort();
    assert_eq!(gaps(&a), sorted);
    let kinds: std::collections::BTreeSet<GapKind> = a.gaps.iter().map(|g| g.kind).collect();
    assert_eq!(kinds.len(), GapKind::ALL.len(), "every kind is reachable");
    assert_eq!(a.summary.gaps, expected.len());
    assert_eq!(a.summary.gaps_by_kind[&GapKind::MalformedId], 2);

    let unknown = a
        .gaps
        .iter()
        .find(|g| g.kind == GapKind::UnknownId)
        .unwrap();
    assert_eq!(unknown.location().as_deref(), Some("src/lib.rs:1"));

    let a = analyze(&reqs, &[(Role::Test, "bare", &[])], false);
    assert!(a.gaps.iter().all(|g| g.kind != GapKind::UnannotatedTest));

    // Scan issues become malformed-id gaps on their item.
    let registry = Registry::parse("").unwrap();
    let mut scan = ScanOutput::default();
    scan.items.push(Item {
        index: 0,
        kind: ItemKind::Struct,
        role: Role::Impl,
        krate: "demo".into(),
        target: TargetKind::Lib,
        path: "demo::S".into(),
        name: "S".into(),
        file: "src/s.rs".into(),
        line: 3,
        refs: Vec::new(),
    });
    scan.issues.push(ScanIssue {
        item: 0,
        file: "src/s.rs".into(),
        line: 2,
        message: "bad".into(),
    });
    let opts = AnalysisOptions {
        report_unannotated_tests: true,
    };
    let a = Analysis::build(&registry, "requirements.toml".into(), scan, opts);
    assert_eq!(gaps(&a), [(GapKind::MalformedId, "demo::S".to_owned())]);
    assert_eq!(a.gaps[0].location().as_deref(), Some("src/s.rs:2"));
}

#[test]
#[covreq::req("CR-5.4")]
fn excludes_draft_and_retired_requirements() {
    let reqs = toml(&[
        ("P-1", "draft"),
        ("P-1.1", "draft"),
        ("P-2", "retired"),
        ("P-3", "active"),
    ]);
    let a = analyze(
        &reqs,
        &[
            (Role::Impl, "draft_impl", &["P-1.1"]),
            (Role::Impl, "retired_impl", &["P-2"]),
            (Role::Impl, "active_impl", &["P-3"]),
            (Role::Test, "active_test", &["P-3"]),
        ],
        true,
    );
    assert_eq!(gaps(&a), [(GapKind::RetiredReference, "P-2".to_owned())]);
    assert_eq!((a.summary.leaves_covered, a.summary.leaves_total), (1, 1));
    assert_eq!(
        (a.summary.active, a.summary.draft, a.summary.retired),
        (1, 2, 1)
    );
    let p11 = a.node(&"P-1.1".parse().unwrap()).unwrap();
    assert_eq!(p11.effective_status, Status::Draft);
    assert_eq!(
        paths(&a, &p11.impls),
        ["demo::draft_impl"],
        "drafts may be referenced"
    );
    for id in ["P-1", "P-1.1", "P-2"] {
        assert_eq!(coverage(&a, id), Coverage::Excluded, "{id}");
    }

    let basic = common::analyze("basic");
    assert_eq!(coverage(&basic, "CFG-1.3"), Coverage::Excluded);
    assert_eq!(coverage(&basic, "CFG-3"), Coverage::Excluded);
}
