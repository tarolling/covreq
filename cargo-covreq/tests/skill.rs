//! Keeps the embedded agent skill in sync with the spec and the code.

use std::collections::BTreeSet;
use std::path::Path;

use cargo_covreq::skill;
use covreq_core::{GapKind, Registry, ReqId, Settings};

fn doc(rel: &str) -> &'static str {
    skill::file(rel).unwrap_or_else(|| panic!("{rel} is not embedded"))
}

/// Contents of fenced code blocks with the given info string.
fn code_blocks(text: &str, lang: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut current: Option<String> = None;
    for line in text.lines() {
        match (&mut current, line.strip_prefix("```")) {
            (None, Some(info)) if info.trim() == lang => current = Some(String::new()),
            (Some(block), Some(_)) => {
                blocks.push(std::mem::take(block));
                current = None;
            }
            (Some(block), None) => {
                block.push_str(line);
                block.push('\n');
            }
            (None, _) => {}
        }
    }
    blocks
}

/// Rows of the markdown table whose header starts with `header`, as trimmed cells.
fn table_rows(text: &str, header: &str) -> Vec<Vec<String>> {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines
        .iter()
        .position(|l| l.starts_with(header))
        .unwrap_or_else(|| panic!("no table starting with {header}"));
    lines[start + 2..]
        .iter()
        .take_while(|l| l.starts_with('|'))
        .map(|l| {
            l.trim_matches('|')
                .split('|')
                .map(|c| c.trim().trim_matches('`').to_string())
                .collect()
        })
        .collect()
}

/// IDs inside `covreq::req(...)` attributes.
fn attribute_ids(text: &str) -> Vec<&str> {
    text.match_indices("covreq::req(")
        .flat_map(|(i, m)| {
            let args = &text[i + m.len()..];
            let args = &args[..args.find(')').unwrap()];
            args.split(',').map(|a| a.trim().trim_matches('"'))
        })
        .filter(|id| *id != "ID" && *id != "...")
        .collect()
}

#[test]
#[covreq::req("CR-8.1")]
fn embeds_every_file_on_disk() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("skills")
        .join(skill::NAME);
    let mut on_disk = BTreeSet::new();
    let mut stack = vec![root.clone()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let rel = path.strip_prefix(&root).unwrap();
                on_disk.insert(rel.to_str().unwrap().replace('\\', "/"));
            }
        }
    }
    let embedded: BTreeSet<String> = skill::files().iter().map(|(r, _)| r.to_string()).collect();
    assert_eq!(embedded, on_disk);
}

#[test]
#[covreq::req("CR-8.1")]
fn frontmatter_names_the_skill() {
    let skill_md = doc("SKILL.md");
    let front = skill_md
        .strip_prefix("---\n")
        .and_then(|s| s.split_once("\n---\n"))
        .expect("SKILL.md starts with YAML frontmatter")
        .0;
    assert!(
        front.lines().any(|l| l == format!("name: {}", skill::NAME)),
        "{front}"
    );
    let description = front
        .lines()
        .find_map(|l| l.strip_prefix("description: "))
        .expect("frontmatter has a description");
    assert!(
        description.len() <= 1024,
        "description is {} chars",
        description.len()
    );
}

#[test]
#[covreq::req("CR-8.1")]
fn toml_reference_matches_settings() {
    let text = doc("references/requirements-toml.md");
    let blocks = code_blocks(text, "toml");
    assert_eq!(blocks.len(), 1);
    let reg = Registry::parse(&blocks[0]).unwrap();
    assert!(reg.issues.is_empty(), "{:?}", reg.issues);

    // The doc says the example shows the defaults except for these keys.
    let mut settings = reg.settings.clone();
    settings.exclude.clear();
    settings.prefixes.clear();
    settings.spec = None;
    assert_eq!(settings, Settings::default());

    let kinds: Vec<String> = table_rows(text, "| Kind |")
        .into_iter()
        .map(|r| r[0].clone())
        .collect();
    let all: Vec<String> = GapKind::ALL
        .iter()
        .map(|k| k.as_str().to_string())
        .collect();
    assert_eq!(kinds, all);
}

#[test]
#[covreq::req("CR-8.1")]
fn id_table_matches_the_parser() {
    let rows = table_rows(doc("references/id-spec.md"), "| ID |");
    assert!(rows.len() >= 8);
    for row in rows {
        let (id, valid) = (&row[0], row[1] == "yes");
        assert_eq!(ReqId::parse(id).is_ok(), valid, "{id}");
    }
}

#[test]
#[covreq::req("CR-8.1")]
fn example_ids_are_valid() {
    let mut seen = 0;
    for (rel, text) in skill::files() {
        for id in attribute_ids(text) {
            ReqId::parse(id).unwrap_or_else(|e| panic!("{rel}: {e}"));
            seen += 1;
        }
    }
    assert!(seen >= 10, "only {seen} example IDs found");
}
