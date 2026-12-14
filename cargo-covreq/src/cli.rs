//! Command-line interface for `cargo covreq`.

use std::ffi::OsString;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::workspace::{self, LoadOptions, display_path};
use anstream::ColorChoice;
use anstyle::{AnsiColor, Style};
use anyhow::{Context, Result};
use clap::{Args, Parser, Subcommand, ValueEnum};
use covreq_core::{Registry, ReqId, discover};

use crate::analysis::Analysis;
use crate::render::{self, Format};
use crate::view::{View, ViewOptions, headline, plural};
use crate::{init, skill};

const OK: Style = AnsiColor::Green.on_default().bold();
const BAD: Style = AnsiColor::Red.on_default().bold();
const WARN: Style = AnsiColor::Yellow.on_default().bold();

/// Exit code when `check` or `validate` finds problems.
pub const EXIT_FAILED: u8 = 1;
/// Exit code for usage and configuration errors.
pub const EXIT_ERROR: u8 = 2;

#[derive(Parser, Debug)]
#[command(name = "cargo", bin_name = "cargo")]
enum CargoCli {
    Covreq(Cli),
}

/// Trace requirements to the code and tests that implement and verify them.
#[derive(Args, Debug)]
#[command(
    version,
    args_conflicts_with_subcommands = true,
    after_help = "Without a command, shows the requirement tree (same as `cargo covreq tree`).\n\
                  Exit codes: 0 success, 1 check or validation failed, 2 error."
)]
pub struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
    #[command(flatten)]
    view: ViewArgs,
    #[command(flatten)]
    global: GlobalArgs,
}

#[derive(Args, Debug)]
#[command(next_help_heading = "Workspace options")]
struct GlobalArgs {
    /// Path to Cargo.toml
    #[arg(long, global = true, value_name = "PATH")]
    manifest_path: Option<PathBuf>,
    /// Path to requirements.toml [default: $COVREQ_FILE, else search upward from the workspace root]
    #[arg(long, global = true, value_name = "PATH")]
    requirements: Option<PathBuf>,
    /// Scan only these workspace members [default: all members]
    #[arg(short, long = "package", global = true, value_name = "NAME")]
    packages: Vec<String>,
    /// Do not report tests without #[req]
    #[arg(long, global = true)]
    no_unannotated: bool,
    /// When to use colors
    #[arg(long, global = true, value_enum, default_value_t = Color::Auto, value_name = "WHEN")]
    color: Color,
}

#[covreq::req("CR-7.6")]
#[derive(Debug, Clone, Copy, ValueEnum)]
enum Color {
    Auto,
    Always,
    Never,
}

#[derive(Args, Debug, Clone, Default)]
struct ViewArgs {
    /// Hide covered requirements
    #[arg(long)]
    gaps_only: bool,
    /// Show only this requirement and its descendants
    #[arg(long, value_name = "ID")]
    root: Option<ReqId>,
    /// Show only these prefixes
    #[arg(long = "prefix", value_name = "PREFIX")]
    prefixes: Vec<String>,
    /// Maximum tree depth (1 shows only top-level requirements)
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u32).range(1..))]
    depth: Option<u32>,
    /// List linked code items (graph formats add them as nodes)
    #[arg(short, long)]
    verbose: bool,
    /// Show draft requirements
    #[arg(long)]
    show_drafts: bool,
    /// Show retired requirements
    #[arg(long)]
    show_retired: bool,
}

impl ViewArgs {
    fn options(&self) -> ViewOptions {
        ViewOptions {
            gaps_only: self.gaps_only,
            root: self.root.clone(),
            prefixes: self.prefixes.clone(),
            depth: self.depth.map(|d| d as usize),
            verbose: self.verbose,
            show_drafts: self.show_drafts,
            show_retired: self.show_retired,
        }
    }
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Show the requirement tree and gaps (default)
    Tree(ViewArgs),
    /// Render a report (JSON ignores view filters)
    Report(ReportArgs),
    /// Fail on denied gaps or low coverage, per [covreq.check]
    Check,
    /// Check requirements.toml without scanning code
    Validate,
    /// Create a starter requirements.toml in the workspace root
    Init(InitArgs),
    /// Install or print the covreq-setup AI agent skill
    #[command(subcommand)]
    Skill(SkillCommand),
}

#[derive(Args, Debug)]
struct ReportArgs {
    /// Output format
    #[arg(short, long, value_enum)]
    format: Format,
    /// Write to this file instead of stdout
    #[arg(short, long, value_name = "PATH")]
    output: Option<PathBuf>,
    #[command(flatten)]
    view: ViewArgs,
}

#[derive(Args, Debug)]
struct InitArgs {
    /// Requirement ID prefix
    #[arg(long, default_value = "REQ")]
    prefix: String,
    /// Display title for the prefix
    #[arg(long, default_value = "Requirements")]
    title: String,
    /// Overwrite an existing file
    #[arg(long)]
    force: bool,
}

#[derive(Subcommand, Debug)]
enum SkillCommand {
    /// Write the skill into an agent skills directory
    Install(SkillInstallArgs),
    /// Print a skill file to stdout
    Print {
        /// File inside the skill folder
        #[arg(default_value = "SKILL.md", value_parser = clap::builder::PossibleValuesParser::new(skill::files().iter().map(|(p, _)| *p)))]
        file: String,
    },
}

#[derive(Args, Debug)]
struct SkillInstallArgs {
    /// Install into the workspace (default)
    #[arg(long, conflicts_with = "user")]
    project: bool,
    /// Install into the user's home directory
    #[arg(long)]
    user: bool,
    /// Agent tool whose skills directory to use
    #[arg(long, value_enum, default_value_t = skill::Target::Github)]
    target: skill::Target,
    /// Install into this skills directory instead
    #[arg(long, value_name = "DIR", conflicts_with_all = ["project", "user"])]
    dir: Option<PathBuf>,
    /// Overwrite an existing installation
    #[arg(long)]
    force: bool,
}

/// Runs the CLI with the process arguments.
pub fn run() -> ExitCode {
    run_from(std::env::args_os())
}

/// Runs the CLI. Accepts both `cargo-covreq covreq ...` (as cargo invokes it) and
/// `cargo-covreq ...`.
#[covreq::req("CR-7.1", "CR-7.5")]
pub fn run_from(args: impl IntoIterator<Item = OsString>) -> ExitCode {
    let mut args: Vec<OsString> = args.into_iter().collect();
    if args.is_empty() {
        args.push("cargo-covreq".into());
    }
    if args.get(1).is_none_or(|a| a != "covreq") {
        args.insert(1, "covreq".into());
    }
    let CargoCli::Covreq(cli) = match CargoCli::try_parse_from(args) {
        Ok(c) => c,
        Err(e) => {
            let _ = e.print();
            return if e.use_stderr() {
                ExitCode::from(EXIT_ERROR)
            } else {
                ExitCode::SUCCESS
            };
        }
    };
    ColorChoice::write_global(match cli.global.color {
        Color::Auto => ColorChoice::Auto,
        Color::Always => ColorChoice::Always,
        Color::Never => ColorChoice::Never,
    });
    match dispatch(cli) {
        Ok(code) => code,
        Err(e) => {
            let _ = writeln!(anstream::stderr(), "{BAD}error:{BAD:#} {e:#}");
            ExitCode::from(EXIT_ERROR)
        }
    }
}

fn dispatch(cli: Cli) -> Result<ExitCode> {
    let g = &cli.global;
    match cli.command {
        None => tree(g, &cli.view),
        Some(Command::Tree(view)) => tree(g, &view),
        Some(Command::Report(args)) => report(g, &args),
        Some(Command::Check) => check(g),
        Some(Command::Validate) => validate(g),
        Some(Command::Init(args)) => init_cmd(g, &args),
        Some(Command::Skill(SkillCommand::Install(args))) => skill_install(g, &args),
        Some(Command::Skill(SkillCommand::Print { file })) => {
            emit(&mut io::stdout(), skill::file(&file).unwrap_or_default())?;
            Ok(ExitCode::SUCCESS)
        }
    }
}

/// Writes to a stream, treating a closed pipe (such as `| head`) as success.
fn emit(w: &mut impl Write, s: &str) -> Result<()> {
    match w.write_all(s.as_bytes()).and_then(|()| w.flush()) {
        Err(e) if e.kind() != io::ErrorKind::BrokenPipe => Err(e.into()),
        _ => Ok(()),
    }
}

impl GlobalArgs {
    fn load_options(&self) -> LoadOptions {
        LoadOptions {
            manifest_path: self.manifest_path.clone(),
            requirements: self.requirements.clone(),
            packages: self.packages.clone(),
            no_unannotated: self.no_unannotated,
        }
    }
}

fn analyze(g: &GlobalArgs) -> Result<Analysis> {
    let a = workspace::analyze(&g.load_options())?;
    for w in &a.warnings {
        warn(w);
    }
    Ok(a)
}

fn warn(msg: &str) {
    let _ = writeln!(anstream::stderr(), "{WARN}warning:{WARN:#} {msg}");
}

fn check_scope(a: &Analysis, opts: &ViewOptions) {
    if let Some(r) = &opts.root
        && a.node(r).is_none()
    {
        warn(&format!("--root {r} is not a declared requirement"));
    }
    for p in &opts.prefixes {
        if !a.prefixes.iter().any(|g| &g.prefix == p) {
            warn(&format!("--prefix {p} matches no requirements"));
        }
    }
}

fn tree(g: &GlobalArgs, args: &ViewArgs) -> Result<ExitCode> {
    let a = analyze(g)?;
    let opts = args.options();
    check_scope(&a, &opts);
    let out = render::terminal(&View::new(&a, &opts));
    emit(&mut anstream::stdout(), &out)?;
    Ok(ExitCode::SUCCESS)
}

#[covreq::req("CR-7.7")]
fn report(g: &GlobalArgs, args: &ReportArgs) -> Result<ExitCode> {
    let a = analyze(g)?;
    let opts = args.view.options();
    check_scope(&a, &opts);
    let out = render::report(&View::new(&a, &opts), args.format);
    match &args.output {
        Some(path) => {
            std::fs::write(path, out)
                .with_context(|| format!("cannot write {}", path.display()))?;
            let _ = writeln!(anstream::stderr(), "wrote {}", path.display());
        }
        None => emit(&mut io::stdout(), &out)?,
    }
    Ok(ExitCode::SUCCESS)
}

#[covreq::req("CR-7.2")]
fn check(g: &GlobalArgs) -> Result<ExitCode> {
    let a = analyze(g)?;
    let denied = a.denied_gaps();
    let min = a.settings.check.min_coverage;
    let coverage_ok = a.meets_min_coverage();
    let mut out = String::new();
    let passed = denied.is_empty() && coverage_ok;
    if passed {
        out.push_str(&format!(
            "{OK}covreq check passed{OK:#}: {}\n",
            headline(&a)
        ));
    } else {
        out.push_str(&format!(
            "{BAD}covreq check failed{BAD:#}: {}\n",
            headline(&a)
        ));
    }
    if !coverage_ok {
        out.push_str(&format!(
            "\n  coverage {:.1}% is below the minimum of {min}% (covreq.check.min_coverage)\n",
            a.summary.coverage_percent
        ));
    }
    if !denied.is_empty() {
        out.push_str(&format!("\n  {} denied:\n", plural(denied.len(), "gap")));
        out.push_str(&render::gap_list(&a, &denied, 4));
    }
    let allowed = a.gaps.len() - denied.len();
    if allowed > 0 {
        out.push_str(&format!(
            "\n  {} allowed by covreq.check.deny\n",
            plural(allowed, "other gap")
        ));
    }
    emit(&mut anstream::stdout(), &out)?;
    Ok(if passed {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(EXIT_FAILED)
    })
}

#[covreq::req("CR-7.3")]
fn validate(g: &GlobalArgs) -> Result<ExitCode> {
    let path = match &g.requirements {
        Some(_) => workspace::requirements_path(g.requirements.as_deref(), Path::new("."))?,
        None => {
            let meta = workspace::metadata(g.manifest_path.as_deref())?;
            workspace::requirements_path(
                g.requirements.as_deref(),
                meta.workspace_root.as_std_path(),
            )?
        }
    };
    let reg = Registry::load(&path)?;
    let mut out = String::new();
    let cwd = std::env::current_dir().unwrap_or_default();
    let shown = display_path(&path, &cwd);
    let mut counts = [0usize; 3];
    for id in reg.requirements.keys() {
        counts[reg.effective_status(id) as usize] += 1;
    }
    let [retired, draft, active] = counts;
    let stats = format!(
        "{} ({active} active, {draft} draft, {retired} retired)",
        plural(reg.requirements.len(), "requirement")
    );
    if reg.issues.is_empty() {
        out.push_str(&format!("{OK}valid{OK:#}: {shown}: {stats}\n"));
    } else {
        out.push_str(&format!(
            "{BAD}invalid{BAD:#}: {shown}: {stats}, {}\n",
            plural(reg.issues.len(), "issue")
        ));
        for i in &reg.issues {
            out.push_str(&format!(
                "  {shown}:{}  {}  {}\n",
                i.line, i.kind, i.message
            ));
        }
    }
    emit(&mut anstream::stdout(), &out)?;
    Ok(if reg.issues.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(EXIT_FAILED)
    })
}

#[covreq::req("CR-7.4")]
fn init_cmd(g: &GlobalArgs, args: &InitArgs) -> Result<ExitCode> {
    let path = match &g.requirements {
        Some(p) => p.clone(),
        None => workspace::metadata(g.manifest_path.as_deref())?
            .workspace_root
            .as_std_path()
            .join(discover::FILE_NAME),
    };
    init::init(&path, &args.prefix, &args.title, args.force)?;
    let out = format!(
        "{OK}created{OK:#} {}\n\nNext steps:\n  replace the example requirement, then run \
         cargo covreq validate\n  cargo add covreq\n  \
         annotate code and tests with #[covreq::req(\"{}-1\")]\n  cargo covreq\n",
        path.display(),
        args.prefix
    );
    emit(&mut anstream::stdout(), &out)?;
    Ok(ExitCode::SUCCESS)
}

#[covreq::req("CR-8.2", "CR-8.3")]
fn skill_install(g: &GlobalArgs, args: &SkillInstallArgs) -> Result<ExitCode> {
    let dir = match &args.dir {
        Some(d) => d.clone(),
        None if args.user => skill::skills_dir(args.target, true, Path::new(""))?,
        None => {
            let meta = workspace::metadata(g.manifest_path.as_deref())?;
            skill::skills_dir(args.target, false, meta.workspace_root.as_std_path())?
        }
    };
    let installed = skill::install(&dir, args.force)?;
    let out = format!(
        "{OK}installed{OK:#} the {} skill in {}\n",
        skill::NAME,
        installed.display()
    );
    emit(&mut anstream::stdout(), &out)?;
    Ok(ExitCode::SUCCESS)
}
