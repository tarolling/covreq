//! Builds the traceability tree, computes coverage, and finds gaps (SPEC rules 15 to 19).

use std::collections::BTreeMap;

use covreq_core::{GapKind, Registry, ReqId, Settings, Status};
use serde::Serialize;

use crate::model::{Item, Role};
use crate::scan::ScanOutput;

/// Coverage state of a requirement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Coverage {
    /// Leaf with implementation and test, or parent whose effective children are all covered.
    Covered,
    /// Parent with some, but not all, covered leaves.
    Partial,
    /// Parent with no covered leaves, or leaf with neither implementation nor test.
    Uncovered,
    /// Leaf with implementation but no test.
    Untested,
    /// Leaf with test but no implementation.
    Unimplemented,
    /// Draft or retired: not counted.
    Excluded,
}

impl Coverage {
    pub fn as_str(self) -> &'static str {
        match self {
            Coverage::Covered => "covered",
            Coverage::Partial => "partial",
            Coverage::Uncovered => "uncovered",
            Coverage::Untested => "untested",
            Coverage::Unimplemented => "unimplemented",
            Coverage::Excluded => "excluded",
        }
    }

    pub fn is_gap(self) -> bool {
        !matches!(self, Coverage::Covered | Coverage::Excluded)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Node {
    pub id: ReqId,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub status: Status,
    pub effective_status: Status,
    /// False for placeholders created for undeclared ancestors.
    pub declared: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    pub parent: Option<ReqId>,
    pub children: Vec<ReqId>,
    /// Indexes into [`Analysis::items`].
    pub impls: Vec<usize>,
    pub tests: Vec<usize>,
    pub coverage: Coverage,
    /// True when the requirement has no effective children (SPEC rule 16).
    pub leaf: bool,
    pub leaves_total: usize,
    pub leaves_covered: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct PrefixGroup {
    pub prefix: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub roots: Vec<ReqId>,
    pub leaves_total: usize,
    pub leaves_covered: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct Gap {
    pub kind: GapKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requirement: Option<String>,
    /// Index into [`Analysis::items`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    pub message: String,
}

impl Gap {
    pub fn location(&self) -> Option<String> {
        match (&self.file, self.line) {
            (Some(f), Some(l)) => Some(format!("{f}:{l}")),
            (Some(f), None) => Some(f.clone()),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Summary {
    pub requirements: usize,
    pub active: usize,
    pub draft: usize,
    pub retired: usize,
    pub leaves_total: usize,
    pub leaves_covered: usize,
    pub coverage_percent: f64,
    pub impl_items: usize,
    pub test_items: usize,
    pub gaps: usize,
    pub gaps_by_kind: BTreeMap<GapKind, usize>,
}

#[derive(Debug, Clone)]
pub struct Analysis {
    /// Requirements file path relative to the workspace root.
    pub requirements_file: String,
    pub settings: Settings,
    pub summary: Summary,
    pub prefixes: Vec<PrefixGroup>,
    pub nodes: BTreeMap<ReqId, Node>,
    pub items: Vec<Item>,
    pub gaps: Vec<Gap>,
    pub warnings: Vec<String>,
}

/// Inputs that change what the analysis reports.
#[derive(Debug, Clone, Copy)]
pub struct AnalysisOptions {
    pub report_unannotated_tests: bool,
}

impl Analysis {
    #[covreq::req("CR-5.1", "CR-5.3", "CR-5.4")]
    pub fn build(
        registry: &Registry,
        requirements_file: String,
        scan: ScanOutput,
        opts: AnalysisOptions,
    ) -> Self {
        let mut nodes = BTreeMap::new();
        for req in registry.requirements.values() {
            nodes.insert(
                req.id.clone(),
                Node {
                    id: req.id.clone(),
                    title: req.title.clone(),
                    description: req.description.clone(),
                    status: req.status,
                    effective_status: registry.effective_status(&req.id),
                    declared: true,
                    line: Some(req.line),
                    parent: req.id.parent(),
                    children: Vec::new(),
                    impls: Vec::new(),
                    tests: Vec::new(),
                    coverage: Coverage::Uncovered,
                    leaf: false,
                    leaves_total: 0,
                    leaves_covered: 0,
                },
            );
        }
        // Placeholders keep the tree connected when ancestors are missing (SPEC rule 7).
        let missing: Vec<ReqId> = registry
            .requirements
            .keys()
            .flat_map(ReqId::ancestors)
            .filter(|a| !registry.requirements.contains_key(a))
            .collect();
        for id in missing {
            nodes.entry(id.clone()).or_insert_with(|| Node {
                title: "(not declared)".into(),
                description: None,
                status: Status::Active,
                effective_status: registry.effective_status(&id),
                declared: false,
                line: None,
                parent: id.parent(),
                children: Vec::new(),
                impls: Vec::new(),
                tests: Vec::new(),
                coverage: Coverage::Uncovered,
                leaf: false,
                leaves_total: 0,
                leaves_covered: 0,
                id,
            });
        }
        let ids: Vec<ReqId> = nodes.keys().cloned().collect();
        for id in &ids {
            if let Some(parent) = id.parent()
                && let Some(p) = nodes.get_mut(&parent)
            {
                p.children.push(id.clone());
            }
        }

        let file = requirements_file.clone();
        let mut gaps: Vec<Gap> = registry
            .issues
            .iter()
            .map(|i| Gap {
                kind: i.kind,
                requirement: Some(i.id.clone()),
                item: None,
                file: Some(file.clone()),
                line: Some(i.line),
                message: i.message.clone(),
            })
            .collect();
        gaps.extend(scan.issues.iter().map(|i| Gap {
            kind: GapKind::MalformedId,
            requirement: None,
            item: Some(i.item),
            file: Some(i.file.clone()),
            line: Some(i.line),
            message: i.message.clone(),
        }));

        for item in &scan.items {
            if item.role == Role::Test && item.refs.is_empty() && opts.report_unannotated_tests {
                gaps.push(Gap {
                    kind: GapKind::UnannotatedTest,
                    requirement: None,
                    item: Some(item.index),
                    file: Some(item.file.clone()),
                    line: Some(item.line),
                    message: format!("test `{}` references no requirement", item.path),
                });
            }
            for r in &item.refs {
                let at = |kind, requirement: Option<String>, message| Gap {
                    kind,
                    requirement,
                    item: Some(item.index),
                    file: Some(item.file.clone()),
                    line: Some(r.line),
                    message,
                };
                let id = match &r.parsed {
                    Ok(id) => id,
                    Err(e) => {
                        gaps.push(at(GapKind::MalformedId, None, e.to_string()));
                        continue;
                    }
                };
                match nodes.get_mut(id).filter(|n| n.declared) {
                    None => {
                        let hint = registry
                            .suggest(id.as_str())
                            .map(|s| format!("; did you mean `{s}`?"))
                            .unwrap_or_default();
                        gaps.push(at(
                            GapKind::UnknownId,
                            Some(id.to_string()),
                            format!("`{id}` is not declared in {file}{hint}"),
                        ));
                    }
                    Some(node) => {
                        if node.effective_status == Status::Retired {
                            gaps.push(at(
                                GapKind::RetiredReference,
                                Some(id.to_string()),
                                format!(
                                    "`{}` references retired requirement `{id}` (SPEC rule 12)",
                                    item.name
                                ),
                            ));
                        }
                        let list = match item.role {
                            Role::Impl => &mut node.impls,
                            Role::Test => &mut node.tests,
                        };
                        if !list.contains(&item.index) {
                            list.push(item.index);
                        }
                    }
                }
            }
        }

        let roots: Vec<ReqId> = nodes.keys().filter(|id| id.is_root()).cloned().collect();
        for root in &roots {
            rollup(&mut nodes, root, &mut gaps);
        }

        let mut prefixes: Vec<PrefixGroup> = Vec::new();
        for root in roots {
            let node = &nodes[&root];
            let (total, covered) = (node.leaves_total, node.leaves_covered);
            match prefixes.last_mut() {
                Some(g) if g.prefix == root.prefix() => {
                    g.leaves_total += total;
                    g.leaves_covered += covered;
                    g.roots.push(root);
                }
                _ => prefixes.push(PrefixGroup {
                    prefix: root.prefix().to_owned(),
                    title: registry.settings.prefixes.get(root.prefix()).cloned(),
                    leaves_total: total,
                    leaves_covered: covered,
                    roots: vec![root],
                }),
            }
        }

        gaps.sort_by(|a, b| {
            let key = |g: &Gap| g.requirement.as_deref().and_then(|r| ReqId::parse(r).ok());
            a.kind
                .cmp(&b.kind)
                .then_with(|| key(a).cmp(&key(b)))
                .then_with(|| a.file.cmp(&b.file))
                .then_with(|| a.line.cmp(&b.line))
        });

        let mut summary = Summary {
            requirements: registry.requirements.len(),
            impl_items: scan.items.iter().filter(|i| i.role == Role::Impl).count(),
            test_items: scan
                .items
                .iter()
                .filter(|i| i.role == Role::Test && !i.refs.is_empty())
                .count(),
            gaps: gaps.len(),
            ..Summary::default()
        };
        for req in registry.requirements.values() {
            match registry.effective_status(&req.id) {
                Status::Active => summary.active += 1,
                Status::Draft => summary.draft += 1,
                Status::Retired => summary.retired += 1,
            }
        }
        for g in &prefixes {
            summary.leaves_total += g.leaves_total;
            summary.leaves_covered += g.leaves_covered;
        }
        summary.coverage_percent = percent(summary.leaves_covered, summary.leaves_total);
        for g in &gaps {
            *summary.gaps_by_kind.entry(g.kind).or_default() += 1;
        }

        Self {
            requirements_file,
            settings: registry.settings.clone(),
            summary,
            prefixes,
            nodes,
            items: scan.items,
            gaps,
            warnings: scan.warnings,
        }
    }

    pub fn node(&self, id: &ReqId) -> Option<&Node> {
        self.nodes.get(id)
    }

    /// Gaps that fail `cargo covreq check` under the configured deny list.
    #[covreq::req("CR-7.2")]
    pub fn denied_gaps(&self) -> Vec<&Gap> {
        self.gaps
            .iter()
            .filter(|g| self.settings.check.deny.contains(&g.kind))
            .collect()
    }

    #[covreq::req("CR-7.2")]
    pub fn meets_min_coverage(&self) -> bool {
        // Compare with a small tolerance so 100.0 is reachable despite float rounding.
        self.summary.coverage_percent + 1e-9 >= self.settings.check.min_coverage
    }
}

/// Coverage percentage; 100% when there is nothing to cover (SPEC rule 19).
pub fn percent(covered: usize, total: usize) -> f64 {
    if total == 0 {
        100.0
    } else {
        covered as f64 * 100.0 / total as f64
    }
}

/// Post-order coverage computation (SPEC rules 16 to 18). Returns (leaves, covered leaves).
#[covreq::req("CR-5.2", "CR-5.3")]
fn rollup(nodes: &mut BTreeMap<ReqId, Node>, id: &ReqId, gaps: &mut Vec<Gap>) -> (usize, usize) {
    let children = nodes[id].children.clone();
    let mut total = 0;
    let mut covered = 0;
    let mut effective = 0;
    for c in &children {
        let (t, cv) = rollup(nodes, c, gaps);
        if nodes[c].effective_status == Status::Active {
            effective += 1;
            total += t;
            covered += cv;
        }
    }
    let node = nodes.get_mut(id).expect("node exists");
    node.leaf = effective == 0;
    if node.effective_status != Status::Active {
        node.coverage = Coverage::Excluded;
        return (0, 0);
    }
    if effective == 0 {
        let has_impl = !node.impls.is_empty();
        let has_test = !node.tests.is_empty();
        node.coverage = match (has_impl, has_test) {
            (true, true) => Coverage::Covered,
            (true, false) => Coverage::Untested,
            (false, true) => Coverage::Unimplemented,
            (false, false) => Coverage::Uncovered,
        };
        if node.declared {
            if !has_impl {
                gaps.push(Gap {
                    kind: GapKind::Unimplemented,
                    requirement: Some(id.to_string()),
                    item: None,
                    file: None,
                    line: None,
                    message: format!("no implementation references `{id}` ({})", node.title),
                });
            }
            if !has_test {
                gaps.push(Gap {
                    kind: GapKind::Untested,
                    requirement: Some(id.to_string()),
                    item: None,
                    file: None,
                    line: None,
                    message: format!("no test references `{id}` ({})", node.title),
                });
            }
        }
        total = 1;
        covered = usize::from(has_impl && has_test);
    } else {
        node.coverage = if covered == total {
            Coverage::Covered
        } else if covered == 0 {
            Coverage::Uncovered
        } else {
            Coverage::Partial
        };
    }
    node.leaves_total = total;
    node.leaves_covered = covered;
    (total, covered)
}
