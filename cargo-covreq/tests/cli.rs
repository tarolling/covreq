//! The `cargo covreq` command line.

mod common;

use std::fs;
use std::path::Path;

use assert_cmd::Command;
use assert_cmd::cargo::cargo_bin_cmd;
use predicates::prelude::*;
use predicates::str::contains;
use tempfile::TempDir;

const COVERED: &str = r#"[covreq]
spec = "1.0.0"

[[requirement]]
id = "D-1"
title = "Greet"
"#;

const COVERED_LIB: &str = r#"#[covreq::req("D-1")]
pub fn greet() {}

#[test]
#[covreq::req("D-1")]
fn greets() {}
"#;

/// The binary with a clean environment.
fn covreq() -> Command {
    let mut cmd = cargo_bin_cmd!("cargo-covreq");
    for var in ["COVREQ_FILE", "NO_COLOR", "CLICOLOR", "CLICOLOR_FORCE"] {
        cmd.env_remove(var);
    }
    cmd
}

/// A temporary single-package workspace. An empty `requirements` writes no file.
fn workspace(requirements: &str, lib: &str) -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("Cargo.toml"),
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[workspace]\n",
    )
    .unwrap();
    fs::create_dir(dir.path().join("src")).unwrap();
    fs::write(dir.path().join("src/lib.rs"), lib).unwrap();
    if !requirements.is_empty() {
        fs::write(dir.path().join("requirements.toml"), requirements).unwrap();
    }
    dir
}

fn manifest(dir: &Path) -> String {
    dir.join("Cargo.toml").display().to_string()
}

fn basic() -> String {
    manifest(&common::fixture("basic"))
}

/// The basic fixture's requirements with extra TOML appended.
fn basic_requirements_with(extra: &str) -> (TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    let src = fs::read_to_string(common::fixture("basic").join("requirements.toml")).unwrap();
    let path = dir.path().join("requirements.toml");
    fs::write(&path, format!("{src}\n{extra}")).unwrap();
    (dir, path.display().to_string())
}

fn stdout(cmd: &mut Command) -> String {
    String::from_utf8(cmd.output().unwrap().stdout).unwrap()
}

#[test]
#[covreq::req("CR-7.1")]
fn runs_as_cargo_subcommand_or_directly() {
    let direct = stdout(covreq().args(["--manifest-path", &basic()]));
    assert!(direct.starts_with("covreq: 10 requirements"), "{direct}");
    let via_cargo = stdout(covreq().args(["covreq", "--manifest-path", &basic()]));
    let tree = stdout(covreq().args(["covreq", "tree", "--manifest-path", &basic()]));
    assert_eq!(direct, via_cargo);
    assert_eq!(direct, tree);

    covreq()
        .args(["covreq", "--version"])
        .assert()
        .success()
        .stdout(contains(env!("CARGO_PKG_VERSION")));
    covreq()
        .args([
            "--manifest-path",
            &basic(),
            "--gaps-only",
            "--root",
            "CFG-2",
        ])
        .assert()
        .success()
        .stdout(contains("CFG-2.2").and(contains("CFG-1").not()));
}

#[test]
#[covreq::req("CR-7.2")]
fn check_gates_on_denied_gaps_and_coverage() {
    let ws = workspace(COVERED, COVERED_LIB);
    covreq()
        .args(["check", "--manifest-path", &manifest(ws.path())])
        .assert()
        .code(0)
        .stdout(contains("covreq check passed"));

    covreq()
        .args(["check", "--manifest-path", &basic()])
        .assert()
        .code(1)
        .stdout(
            contains("covreq check failed")
                .and(contains("7 gaps denied"))
                .and(contains("coverage 66.7% is below the minimum of 100%")),
        );

    let (_tmp, reqs) = basic_requirements_with("[covreq.check]\ndeny = []\nmin_coverage = 60.0\n");
    covreq()
        .args([
            "check",
            "--manifest-path",
            &basic(),
            "--requirements",
            &reqs,
        ])
        .assert()
        .code(0)
        .stdout(contains("7 other gaps allowed by covreq.check.deny"));

    let (_tmp, reqs) = basic_requirements_with("[covreq.check]\ndeny = []\nmin_coverage = 70.0\n");
    covreq()
        .args([
            "check",
            "--manifest-path",
            &basic(),
            "--requirements",
            &reqs,
        ])
        .assert()
        .code(1)
        .stdout(contains("below the minimum of 70%"));

    let (_tmp, reqs) =
        basic_requirements_with("[covreq.check]\ndeny = [\"unknown-id\"]\nmin_coverage = 0.0\n");
    covreq()
        .args([
            "check",
            "--manifest-path",
            &basic(),
            "--requirements",
            &reqs,
        ])
        .assert()
        .code(1)
        .stdout(contains("1 gap denied").and(contains("CLI-9")));

    let (_tmp, reqs) = basic_requirements_with("");
    covreq()
        .args(["check", "--no-unannotated", "--manifest-path", &basic()])
        .args(["--requirements", &reqs])
        .assert()
        .stdout(contains("6 gaps denied").and(contains("unannotated-test").not()));
}

#[test]
#[covreq::req("CR-7.3")]
fn validate_checks_only_the_requirements_file() {
    let ws = workspace(COVERED, "this is not rust");
    covreq()
        .args(["validate", "--manifest-path", &manifest(ws.path())])
        .assert()
        .code(0)
        .stdout(contains("valid").and(contains("1 requirement (1 active, 0 draft, 0 retired)")));

    covreq()
        .args(["validate", "--manifest-path", &basic()])
        .assert()
        .code(1)
        .stdout(
            contains("invalid")
                .and(contains(
                    "10 requirements (8 active, 1 draft, 1 retired), 1 issue",
                ))
                .and(contains("requirements.toml:48  missing-ancestor")),
        );
}

#[test]
#[covreq::req("CR-7.4")]
fn init_writes_a_valid_file_and_respects_force() {
    let ws = workspace("", "");
    let path = ws.path().join("requirements.toml");
    let m = manifest(ws.path());
    covreq()
        .args([
            "init",
            "--prefix",
            "APP",
            "--title",
            "My \"app\"",
            "--manifest-path",
            &m,
        ])
        .assert()
        .success()
        .stdout(contains("created").and(contains("#[covreq::req(\"APP-1\")]")));
    let written = fs::read_to_string(&path).unwrap();
    let reg = covreq_core::Registry::parse(&written).unwrap();
    assert_eq!(reg.settings.prefixes["APP"], "My \"app\"");
    covreq()
        .args(["validate", "--manifest-path", &m])
        .assert()
        .success();

    fs::write(&path, "# mine\n").unwrap();
    covreq()
        .args(["init", "--manifest-path", &m])
        .assert()
        .code(2)
        .stderr(contains("already exists; use --force"));
    assert_eq!(fs::read_to_string(&path).unwrap(), "# mine\n");
    covreq()
        .args(["init", "--force", "--manifest-path", &m])
        .assert()
        .success();
    assert!(
        fs::read_to_string(&path)
            .unwrap()
            .contains("REQ = \"Requirements\"")
    );

    covreq()
        .args(["init", "--force", "--prefix", "app", "--manifest-path", &m])
        .assert()
        .code(2)
        .stderr(contains("`app` is not a valid prefix"));
}

#[test]
#[covreq::req("CR-7.5")]
fn exits_2_on_usage_and_configuration_errors() {
    covreq().arg("--bogus").assert().code(2);
    covreq()
        .args(["report", "--format", "pdf"])
        .assert()
        .code(2);
    covreq()
        .args(["--root", "sw-1", "--manifest-path", &basic()])
        .assert()
        .code(2)
        .stderr(contains("did you mean `SW-1`?"));
    covreq()
        .args(["--manifest-path", "/nonexistent/Cargo.toml"])
        .assert()
        .code(2)
        .stderr(contains("error:"));

    let ws = workspace("", "");
    covreq()
        .args(["--manifest-path", &manifest(ws.path())])
        .assert()
        .code(2)
        .stderr(contains("no requirements.toml found").and(contains("cargo covreq init")));

    let ws = workspace("[covreq]\nreport_unannotated = true\n", "");
    covreq()
        .args(["check", "--manifest-path", &manifest(ws.path())])
        .assert()
        .code(2)
        .stderr(contains("unknown field `report_unannotated`"));
}

#[test]
#[covreq::req("CR-7.6")]
fn color_follows_the_flag() {
    let colored = |args: &[&str], no_color: bool| {
        let mut cmd = covreq();
        cmd.args(["--manifest-path", &basic()]).args(args);
        if no_color {
            cmd.env("NO_COLOR", "1");
        }
        stdout(&mut cmd).contains('\x1b')
    };
    assert!(colored(&["--color", "always"], false));
    assert!(
        colored(&["--color", "always"], true),
        "the flag overrides NO_COLOR"
    );
    assert!(!colored(&["--color", "never"], false));
    assert!(!colored(&[], false), "auto disables color when piped");
    assert!(!colored(&["check"], true));
}

#[test]
#[covreq::req("CR-7.7")]
fn report_writes_any_format() {
    for (format, marker) in [
        ("json", "\"schema_version\": 1"),
        ("markdown", "# Requirements traceability"),
        ("html", "<!DOCTYPE html>"),
        ("mermaid", "flowchart LR"),
        ("dot", "digraph covreq"),
    ] {
        covreq()
            .args(["report", "-f", format, "--manifest-path", &basic()])
            .assert()
            .success()
            .stdout(contains(marker));
    }

    let tmp = tempfile::tempdir().unwrap();
    let out = tmp.path().join("report.md");
    covreq()
        .args(["report", "--format", "markdown", "--prefix", "CLI", "-o"])
        .arg(&out)
        .args(["--manifest-path", &basic()])
        .assert()
        .success()
        .stdout("")
        .stderr(contains("wrote"));
    let md = fs::read_to_string(&out).unwrap();
    assert!(md.contains("CLI-1") && !md.contains("CFG-1"), "{md}");

    covreq()
        .args([
            "report",
            "-f",
            "markdown",
            "--prefix",
            "NOPE",
            "--manifest-path",
            &basic(),
        ])
        .assert()
        .success()
        .stderr(contains("--prefix NOPE matches no requirements"));
}

#[test]
#[covreq::req("CR-2.5")]
fn requirements_file_from_environment() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("other.toml");
    fs::write(&path, COVERED).unwrap();
    covreq()
        .args(["--manifest-path", &basic()])
        .env("COVREQ_FILE", &path)
        .assert()
        .success()
        .stdout(contains("covreq: 1 requirement ·").and(contains("unknown-id")));
}

#[test]
#[covreq::req("CR-8.2", "CR-8.3")]
fn skill_install_targets() {
    let ws = workspace("", "");
    let m = manifest(ws.path());
    for (target, dir) in [
        (None, ".github/skills"),
        (Some("github"), ".github/skills"),
        (Some("copilot"), ".github/skills"),
        (Some("agents"), ".agents/skills"),
        (Some("claude"), ".claude/skills"),
    ] {
        let mut cmd = covreq();
        cmd.args(["skill", "install", "--force", "--manifest-path", &m]);
        if let Some(t) = target {
            cmd.args(["--target", t]);
        }
        cmd.assert()
            .success()
            .stdout(contains("installed the covreq-setup skill"));
        assert_installed(&ws.path().join(dir));
    }

    let home = tempfile::tempdir().unwrap();
    let copilot_home = tempfile::tempdir().unwrap();
    for (target, copilot, expected) in [
        ("github", false, home.path().join(".copilot/skills")),
        ("github", true, copilot_home.path().join("skills")),
        ("agents", false, home.path().join(".agents/skills")),
        ("claude", false, home.path().join(".claude/skills")),
    ] {
        let mut cmd = covreq();
        cmd.args(["skill", "install", "--user", "--target", target]);
        // `std::env::home_dir` reads HOME on Unix and USERPROFILE on Windows.
        cmd.env("HOME", home.path())
            .env("USERPROFILE", home.path())
            .env_remove("COPILOT_HOME");
        if copilot {
            cmd.env("COPILOT_HOME", copilot_home.path());
        }
        cmd.assert().success();
        assert_installed(&expected);
    }

    let custom = tempfile::tempdir().unwrap();
    covreq()
        .args(["skill", "install", "--dir"])
        .arg(custom.path())
        .assert()
        .success();
    assert_installed(custom.path());

    let skill_md = custom.path().join("covreq-setup/SKILL.md");
    fs::write(&skill_md, "edited").unwrap();
    covreq()
        .args(["skill", "install", "--dir"])
        .arg(custom.path())
        .assert()
        .code(2)
        .stderr(contains("already exists; use --force"));
    assert_eq!(fs::read_to_string(&skill_md).unwrap(), "edited");
    covreq()
        .args(["skill", "install", "--force", "--dir"])
        .arg(custom.path())
        .assert()
        .success();
    assert_installed(custom.path());

    covreq()
        .args(["skill", "install", "--user", "--project"])
        .assert()
        .code(2);
}

fn assert_installed(skills_dir: &Path) {
    for (rel, contents) in cargo_covreq::skill::files() {
        let path = skills_dir.join("covreq-setup").join(rel);
        let written =
            fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert_eq!(&written, contents, "{}", path.display());
    }
}

#[test]
#[covreq::req("CR-8.4")]
fn skill_print() {
    for (rel, contents) in cargo_covreq::skill::files() {
        covreq()
            .args(["skill", "print", rel])
            .assert()
            .success()
            .stdout(*contents);
    }
    covreq()
        .args(["skill", "print"])
        .assert()
        .success()
        .stdout(cargo_covreq::skill::file("SKILL.md").unwrap());
    covreq()
        .args(["skill", "print", "nope.md"])
        .assert()
        .code(2);
}
