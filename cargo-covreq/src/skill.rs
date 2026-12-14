//! The embedded `covreq-setup` agent skill.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

/// Skill folder name, matching the `name` in its frontmatter.
pub const NAME: &str = "covreq-setup";

const FILES: &[(&str, &str)] = &[
    ("SKILL.md", include_str!("../skills/covreq-setup/SKILL.md")),
    (
        "references/id-spec.md",
        include_str!("../skills/covreq-setup/references/id-spec.md"),
    ),
    (
        "references/requirements-toml.md",
        include_str!("../skills/covreq-setup/references/requirements-toml.md"),
    ),
    (
        "references/annotation-examples.md",
        include_str!("../skills/covreq-setup/references/annotation-examples.md"),
    ),
];

/// Skill files as (path relative to the skill folder, contents).
#[covreq::req("CR-8.1")]
pub fn files() -> &'static [(&'static str, &'static str)] {
    FILES
}

/// Agent tools with known skill directories.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Target {
    /// GitHub Copilot: `.github/skills` (project) or `~/.copilot/skills` (user).
    #[value(alias = "copilot")]
    Github,
    /// Cross-agent convention: `.agents/skills` or `~/.agents/skills`.
    Agents,
    /// Claude Code: `.claude/skills` or `~/.claude/skills`.
    Claude,
}

/// The skills directory for a target, in a project or in the user's home directory.
#[covreq::req("CR-8.2")]
pub fn skills_dir(target: Target, user: bool, project_root: &Path) -> Result<PathBuf> {
    if !user {
        let rel = match target {
            Target::Github => ".github/skills",
            Target::Agents => ".agents/skills",
            Target::Claude => ".claude/skills",
        };
        return Ok(project_root.join(rel));
    }
    let home = std::env::home_dir().context("cannot determine the home directory")?;
    Ok(match target {
        Target::Github => std::env::var_os("COPILOT_HOME")
            .filter(|v| !v.is_empty())
            .map_or_else(|| home.join(".copilot"), PathBuf::from)
            .join("skills"),
        Target::Agents => home.join(".agents").join("skills"),
        Target::Claude => home.join(".claude").join("skills"),
    })
}

/// Writes the skill into `<skills_dir>/covreq-setup`. Returns the skill folder.
#[covreq::req("CR-8.2", "CR-8.3")]
pub fn install(skills_dir: &Path, force: bool) -> Result<PathBuf> {
    let dir = skills_dir.join(NAME);
    if dir.exists() && !force {
        bail!(
            "{} already exists; use --force to overwrite it",
            dir.display()
        );
    }
    for (rel, contents) in FILES {
        let path = dir.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("cannot create {}", parent.display()))?;
        }
        std::fs::write(&path, contents)
            .with_context(|| format!("cannot write {}", path.display()))?;
    }
    Ok(dir)
}

/// Contents of one skill file.
#[covreq::req("CR-8.4")]
pub fn file(rel: &str) -> Option<&'static str> {
    FILES.iter().find(|(p, _)| *p == rel).map(|(_, c)| *c)
}
