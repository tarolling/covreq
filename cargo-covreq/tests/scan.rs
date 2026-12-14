//! Scanner behavior on the `layout` fixture.

mod common;

use cargo_covreq::model::{Item, ItemKind, Role};
use cargo_covreq::scan::{self, ScanOutput, TargetRoot};
use cargo_covreq::workspace;
use covreq_core::{Registry, TargetKind};

fn targets(packages: &[&str], kinds: &[TargetKind]) -> anyhow::Result<Vec<TargetRoot>> {
    let meta = workspace::metadata(Some(&common::fixture("layout").join("Cargo.toml")))?;
    let packages: Vec<String> = packages.iter().map(|p| p.to_string()).collect();
    scan::targets(&meta, &packages, kinds)
}

fn scan_layout() -> ScanOutput {
    let dir = common::fixture("layout");
    let registry = Registry::load(&dir.join("requirements.toml")).unwrap();
    let settings = &registry.settings;
    let roots = targets(&[], &settings.targets).unwrap();
    let exclude = scan::exclude_set(&settings.exclude).unwrap();
    scan::scan(&dir, &roots, settings, &exclude)
}

fn find<'a>(out: &'a ScanOutput, path: &str) -> Option<&'a Item> {
    out.items.iter().find(|i| i.path == path)
}

fn ids(item: &Item) -> Vec<&str> {
    item.refs.iter().map(|r| r.raw.as_str()).collect()
}

#[test]
#[covreq::req("CR-4.1")]
fn selects_targets_by_kind_and_package() {
    let names = |roots: Vec<TargetRoot>| -> Vec<(String, TargetKind)> {
        roots.into_iter().map(|t| (t.krate, t.kind)).collect()
    };
    let defaults = [TargetKind::Lib, TargetKind::Bin, TargetKind::Test];
    let all = names(targets(&[], &defaults).unwrap());
    assert_eq!(all.len(), 4, "{all:?}");
    assert!(
        all[..2].iter().all(|(_, k)| *k == TargetKind::Lib),
        "libraries come first"
    );
    for expected in [
        ("layout".to_owned(), TargetKind::Lib),
        ("helper".to_owned(), TargetKind::Lib),
        ("layout".to_owned(), TargetKind::Bin),
        ("it".to_owned(), TargetKind::Test),
    ] {
        assert!(all.contains(&expected), "missing {expected:?} in {all:?}");
    }

    let examples = names(targets(&[], &[TargetKind::Example]).unwrap());
    assert_eq!(examples, [("demo".to_owned(), TargetKind::Example)]);

    let helper = names(targets(&["helper"], &defaults).unwrap());
    assert_eq!(helper, [("helper".to_owned(), TargetKind::Lib)]);

    let err = targets(&["nope"], &defaults).unwrap_err();
    assert!(err.to_string().contains("`nope` is not a member"), "{err}");
}

#[test]
#[covreq::req("CR-4.2")]
fn follows_module_tree() {
    let out = scan_layout();
    for (path, file) in [
        ("layout::flat::flat_fn", "src/flat.rs"),
        ("layout::flat::child::child_fn", "src/flat/child.rs"),
        ("layout::nested::nested_fn", "src/nested/mod.rs"),
        ("layout::nested::deep::deep_fn", "src/nested/deep.rs"),
        (
            "layout::renamed::renamed_fn",
            "src/elsewhere/renamed_file.rs",
        ),
        ("layout::renamed::sub::sub_fn", "src/elsewhere/sub.rs"),
        ("layout::inline::inside", "src/lib.rs"),
        ("layout::inline::deeper::deeper_fn", "src/inline/deeper.rs"),
        ("layout::main", "src/main.rs"),
        ("it::integration", "tests/it.rs"),
        ("helper::help", "helper/src/lib.rs"),
    ] {
        let item = find(&out, path).unwrap_or_else(|| panic!("{path} not found"));
        assert_eq!(item.file, file, "{path}");
    }
    assert_eq!(
        out.warnings,
        ["src/lib.rs:6: cannot find source file for `mod missing_file;`"]
    );
}

#[test]
#[covreq::req("CR-4.3")]
fn records_kind_path_location_and_ids() {
    let out = scan_layout();
    let cases = [
        (
            "layout::Plain",
            ItemKind::Struct,
            "Plain",
            16,
            vec!["LY-1.2"],
        ),
        (
            "layout::Choice",
            ItemKind::Enum,
            "Choice",
            19,
            vec!["LY-1.2", "LY-2"],
        ),
        (
            "layout::Shape",
            ItemKind::Trait,
            "Shape",
            24,
            vec!["LY-1.2"],
        ),
        (
            "layout::Shape::provided",
            ItemKind::Method,
            "Shape::provided",
            28,
            vec!["LY-1.2"],
        ),
        (
            "layout::<impl Plain>",
            ItemKind::Impl,
            "impl Plain",
            32,
            vec!["LY-1.2"],
        ),
        (
            "layout::Plain::method",
            ItemKind::Method,
            "Plain::method",
            34,
            vec!["LY-1.2"],
        ),
        (
            "layout::inline::inside",
            ItemKind::Fn,
            "inside",
            10,
            vec!["LY-1.1"],
        ),
    ];
    for (path, kind, name, line, refs) in cases {
        let item = find(&out, path).unwrap_or_else(|| panic!("{path} not found"));
        assert_eq!(
            (item.kind, item.name.as_str(), item.line),
            (kind, name, line),
            "{path}"
        );
        assert_eq!(item.role, Role::Impl, "{path}");
        assert_eq!(item.krate, "layout");
        assert_eq!(item.target, TargetKind::Lib);
        assert_eq!(ids(item), refs, "{path}");
    }
    let choice = find(&out, "layout::Choice").unwrap();
    assert_eq!(choice.refs[1].line, 18, "each ID keeps its own line");
    assert!(
        find(&out, "layout::Shape::required").is_none(),
        "unannotated items are skipped"
    );
    for (i, item) in out.items.iter().enumerate() {
        assert_eq!(item.index, i);
    }
}

#[test]
#[covreq::req("CR-4.4")]
fn classifies_tests_by_configured_attributes() {
    let out = scan_layout();
    let tests: Vec<&str> = out
        .items
        .iter()
        .filter(|i| i.role == Role::Test)
        .map(|i| i.path.as_str())
        .collect();
    assert_eq!(
        tests,
        [
            "layout::tests::unit",
            "layout::tests::unannotated_async",
            "layout::tests::param",
            "layout::tests::custom",
            "it::integration",
        ]
    );
    assert!(
        find(&out, "layout::tests::unannotated_async")
            .unwrap()
            .refs
            .is_empty()
    );
    assert!(
        find(&out, "layout::tests::not_custom").is_none(),
        "`my::custom_test` matches the full path only"
    );
}

#[test]
#[covreq::req("CR-4.5")]
fn recognizes_attribute_forms() {
    let out = scan_layout();
    assert_eq!(ids(find(&out, "layout::Plain").unwrap()), ["LY-1.2"]);
    assert_eq!(
        ids(find(&out, "layout::Choice").unwrap()),
        ["LY-1.2", "LY-2"]
    );
    assert_eq!(ids(find(&out, "layout::Shape").unwrap()), ["LY-1.2"]);
    assert_eq!(
        ids(find(&out, "layout::<impl Shape for Plain>").unwrap()),
        ["LY-2"],
        "nested cfg_attr"
    );
    assert!(find(&out, "layout::foreign_attribute").is_none());
    assert!(find(&out, "layout::NotAnnotated").is_none());

    let issues: Vec<(String, usize, &str)> = out
        .issues
        .iter()
        .map(|i| (out.items[i.item].path.clone(), i.line, i.message.as_str()))
        .collect();
    assert_eq!(issues.len(), 2, "{issues:?}");
    assert_eq!(issues[0].0, "layout::empty_args");
    assert!(issues[0].2.contains("at least one"));
    assert_eq!(issues[1].0, "layout::bad_args");
    assert!(issues[1].2.contains("string literals"));
}

#[test]
#[covreq::req("CR-4.6")]
fn skips_excluded_files() {
    let out = scan_layout();
    assert!(out.items.iter().all(|i| i.file != "src/generated.rs"));
    assert!(out.warnings.iter().all(|w| !w.contains("generated")));

    let err = scan::exclude_set(&["src/[".into()]).unwrap_err();
    assert!(format!("{err:#}").contains("invalid covreq.exclude pattern `src/[`"));
}
