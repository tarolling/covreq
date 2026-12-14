//! Conformance with the covreq ID spec (SPEC.md) and requirements file discovery.

use covreq_core::{IdErrorKind, ReqId, discover};

fn id(s: &str) -> ReqId {
    ReqId::parse(s).unwrap()
}

#[test]
#[covreq::req("CR-1.1")]
fn accepts_valid_ids() {
    let cases: &[(&str, &str, &[u32])] = &[
        ("A-1", "A", &[1]),
        ("SW-1.2.3", "SW", &[1, 2, 3]),
        ("HMI2-10.20", "HMI2", &[10, 20]),
        ("ABCDEFGH-4294967295", "ABCDEFGH", &[u32::MAX]),
        ("X-1.1.1.1.1.1.1.1.1", "X", &[1; 9]),
    ];
    for &(input, prefix, segments) in cases {
        let parsed = id(input);
        assert_eq!(parsed.as_str(), input);
        assert_eq!(parsed.to_string(), input);
        assert_eq!(parsed.prefix(), prefix, "{input}");
        assert_eq!(parsed.segments(), segments, "{input}");
        assert_eq!(parsed.is_root(), segments.len() == 1, "{input}");
        assert_eq!(input.parse::<ReqId>().unwrap(), parsed);
    }
}

#[test]
#[covreq::req("CR-1.1", "CR-1.2")]
fn rejects_invalid_ids_citing_the_rule() {
    use IdErrorKind::*;
    let cases = [
        ("", Empty, 1, None),
        ("SW1", MissingHyphen, 1, None),
        ("-1", EmptyPrefix, 2, None),
        ("1SW-1", PrefixStart('1'), 2, None),
        ("S_W-1", PrefixChar('_'), 2, None),
        ("ABCDEFGHI-1", PrefixTooLong(9), 2, None),
        ("SW-", EmptyPath, 3, None),
        ("SW-1..2", EmptySegment, 3, None),
        ("SW-1.", EmptySegment, 3, None),
        ("SW-1a", SegmentChar('a'), 4, None),
        ("SW-1-2", SegmentChar('-'), 4, None),
        ("SW-0", Zero, 4, None),
        ("SW-01", LeadingZero("01".into()), 4, Some("SW-1")),
        ("SW-1.007", LeadingZero("007".into()), 4, Some("SW-1.7")),
        (
            "SW-4294967296",
            SegmentOverflow("4294967296".into()),
            4,
            None,
        ),
        ("sw-1", Lowercase, 5, Some("SW-1")),
        ("Sw-1.2", Lowercase, 5, Some("SW-1.2")),
        ("SW- 1", Whitespace(' '), 5, Some("SW-1")),
        ("SW-1\t", Whitespace('\t'), 5, Some("SW-1")),
    ];
    for (input, kind, rule, suggestion) in cases {
        let err = ReqId::parse(input).unwrap_err();
        assert_eq!(err.kind(), &kind, "{input:?}");
        assert_eq!(err.rule(), rule, "{input:?}");
        assert_eq!(err.suggestion().as_deref(), suggestion, "{input:?}");
        assert_eq!(err.input(), input);
        let message = err.to_string();
        assert!(
            message.contains(&format!("(SPEC rule {rule})")),
            "{message}"
        );
        assert!(message.contains(&err.reason()), "{message}");
        if let Some(s) = suggestion {
            assert!(
                message.ends_with(&format!("did you mean `{s}`?")),
                "{message}"
            );
        }
    }
}

#[test]
#[covreq::req("CR-1.3")]
fn orders_by_prefix_then_numeric_segments() {
    let mut ids: Vec<ReqId> = [
        "SW-10", "SW-1.10", "HMI-2", "SW-1.9", "SW-2", "SW-1", "A-1", "SW-1.9.1", "AB-1", "A1-1",
        "B-1",
    ]
    .map(id)
    .to_vec();
    ids.sort();
    let sorted: Vec<&str> = ids.iter().map(ReqId::as_str).collect();
    assert_eq!(
        sorted,
        [
            "A-1", "A1-1", "AB-1", "B-1", "HMI-2", "SW-1", "SW-1.9", "SW-1.9.1", "SW-1.10", "SW-2",
            "SW-10",
        ]
    );
}

#[test]
#[covreq::req("CR-1.4")]
fn derives_parent_and_ancestors() {
    assert_eq!(id("SW-1.10.2").parent(), Some(id("SW-1.10")));
    assert_eq!(id("SW-3").parent(), None);
    let ancestors: Vec<ReqId> = id("A-1.2.3.4").ancestors().collect();
    assert_eq!(ancestors, [id("A-1.2.3"), id("A-1.2"), id("A-1")]);
    assert!(id("SW-1").is_ancestor_of(&id("SW-1.2.3")));
    assert!(!id("SW-1").is_ancestor_of(&id("SW-1")));
    assert!(!id("SW-1").is_ancestor_of(&id("SW-10.1")));
    assert!(!id("SW-1").is_ancestor_of(&id("SYS-1.1")));
}

#[test]
#[covreq::req("CR-2.5")]
fn finds_the_nearest_file_walking_up() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let deep = root.join("a/b/c");
    std::fs::create_dir_all(&deep).unwrap();
    assert_eq!(discover::find_upward(&deep), None);

    std::fs::write(root.join(discover::FILE_NAME), "").unwrap();
    assert_eq!(
        discover::find_upward(&deep),
        Some(root.join(discover::FILE_NAME))
    );

    // Directories with the file's name are skipped.
    std::fs::create_dir(root.join("a/b").join(discover::FILE_NAME)).unwrap();
    assert_eq!(
        discover::find_upward(&deep),
        Some(root.join(discover::FILE_NAME))
    );

    std::fs::write(root.join("a").join(discover::FILE_NAME), "").unwrap();
    assert_eq!(
        discover::find_upward(&deep),
        Some(root.join("a").join(discover::FILE_NAME))
    );
}
