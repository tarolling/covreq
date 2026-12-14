//! Display filters shared by the renderers.

use covreq_core::{ReqId, Status};

use crate::analysis::{Analysis, Gap, Node, PrefixGroup};
use crate::model::Item;

/// What to show. Filters apply to every human-oriented format; JSON is always complete.
#[derive(Debug, Clone, Default)]
pub struct ViewOptions {
    /// Hide covered requirements.
    pub gaps_only: bool,
    /// Show only this requirement's subtree.
    pub root: Option<ReqId>,
    /// Show only these prefix groups.
    pub prefixes: Vec<String>,
    /// Maximum tree depth below each shown root (1 shows only the roots).
    pub depth: Option<usize>,
    /// List linked items under each requirement.
    pub verbose: bool,
    pub show_drafts: bool,
    pub show_retired: bool,
}

impl ViewOptions {
    pub fn is_scoped(&self) -> bool {
        self.root.is_some() || !self.prefixes.is_empty()
    }
}

/// A visible prefix group with its visible roots and their combined leaf counts.
#[derive(Debug)]
pub struct GroupView<'a> {
    pub group: &'a PrefixGroup,
    pub roots: Vec<&'a Node>,
    pub leaves_total: usize,
    pub leaves_covered: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct View<'a> {
    pub analysis: &'a Analysis,
    pub opts: &'a ViewOptions,
}

#[covreq::req("CR-6.2")]
impl<'a> View<'a> {
    pub fn new(analysis: &'a Analysis, opts: &'a ViewOptions) -> Self {
        Self { analysis, opts }
    }

    pub fn groups(&self) -> Vec<GroupView<'a>> {
        let a = self.analysis;
        a.prefixes
            .iter()
            .filter(|g| self.opts.prefixes.is_empty() || self.opts.prefixes.contains(&g.prefix))
            .filter_map(|g| {
                let roots: Vec<&Node> = match &self.opts.root {
                    Some(r) if r.prefix() == g.prefix => a.node(r).into_iter().collect(),
                    Some(_) => Vec::new(),
                    None => g.roots.iter().filter_map(|r| a.node(r)).collect(),
                };
                let roots: Vec<&Node> = roots.into_iter().filter(|n| self.visible(n)).collect();
                if roots.is_empty() {
                    return None;
                }
                let (leaves_total, leaves_covered) = if self.opts.root.is_some() {
                    roots.iter().fold((0, 0), |(t, c), n| {
                        (t + n.leaves_total, c + n.leaves_covered)
                    })
                } else {
                    (g.leaves_total, g.leaves_covered)
                };
                Some(GroupView {
                    group: g,
                    roots,
                    leaves_total,
                    leaves_covered,
                })
            })
            .collect()
    }

    /// Visible children of a node shown at `level` (roots are level 1).
    pub fn children(&self, node: &Node, level: usize) -> Vec<&'a Node> {
        if self.opts.depth.is_some_and(|d| level >= d) {
            return Vec::new();
        }
        node.children
            .iter()
            .filter_map(|c| self.analysis.node(c))
            .filter(|n| self.visible(n))
            .collect()
    }

    /// Visible nodes of a group in pre-order, with their level (roots are level 1).
    pub fn flatten(&self, group: &GroupView<'a>) -> Vec<(&'a Node, usize)> {
        let mut out = Vec::new();
        for root in &group.roots {
            self.flatten_into(root, 1, &mut out);
        }
        out
    }

    fn flatten_into(&self, node: &'a Node, level: usize, out: &mut Vec<(&'a Node, usize)>) {
        out.push((node, level));
        for c in self.children(node, level) {
            self.flatten_into(c, level + 1, out);
        }
    }

    pub fn visible(&self, node: &Node) -> bool {
        let status_ok = match node.effective_status {
            Status::Active => true,
            Status::Draft => self.opts.show_drafts,
            Status::Retired => self.opts.show_retired,
        };
        status_ok && (!self.opts.gaps_only || node.coverage.is_gap() || !node.declared)
    }

    /// Items linked to a node, implementations first.
    pub fn items(&self, node: &Node) -> Vec<&'a Item> {
        node.impls
            .iter()
            .chain(&node.tests)
            .filter_map(|&i| self.analysis.items.get(i))
            .collect()
    }

    pub fn in_scope(&self, id: &ReqId) -> bool {
        let prefix_ok =
            self.opts.prefixes.is_empty() || self.opts.prefixes.iter().any(|p| p == id.prefix());
        let root_ok = self
            .opts
            .root
            .as_ref()
            .is_none_or(|r| r == id || r.is_ancestor_of(id));
        prefix_ok && root_ok
    }

    /// Gaps relevant to the current scope. Gaps without a requirement are shown only when the
    /// view is not scoped to a root or prefix.
    pub fn gaps(&self) -> Vec<&'a Gap> {
        self.analysis
            .gaps
            .iter()
            .filter(|g| match g.requirement.as_deref().map(ReqId::parse) {
                Some(Ok(id)) => self.in_scope(&id),
                _ => !self.opts.is_scoped(),
            })
            .collect()
    }
}

/// Short status text for a node, such as `impl 2 · test 1` or `partial 3/5`.
pub fn describe(node: &Node) -> String {
    match node.effective_status {
        Status::Draft => return "draft".into(),
        Status::Retired => return "retired".into(),
        Status::Active => {}
    }
    if node.leaf && node.declared {
        let counts = format!("impl {} · test {}", node.impls.len(), node.tests.len());
        if node.coverage.is_gap() {
            format!("{} · {counts}", node.coverage.as_str())
        } else {
            counts
        }
    } else {
        format!(
            "{} {}/{}",
            node.coverage.as_str(),
            node.leaves_covered,
            node.leaves_total
        )
    }
}

/// One-line summary used by several formats.
pub fn headline(a: &Analysis) -> String {
    let s = &a.summary;
    format!(
        "{} · {}/{} leaves covered ({:.1}%) · {}",
        plural(s.requirements, "requirement"),
        s.leaves_covered,
        s.leaves_total,
        s.coverage_percent,
        plural(s.gaps, "gap")
    )
}

/// `1 gap`, `2 gaps`.
pub fn plural(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("1 {noun}")
    } else {
        format!("{n} {noun}s")
    }
}
