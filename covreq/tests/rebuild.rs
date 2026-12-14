//! `#[req]` in real builds: rebuild tracking and packaged sources.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;

const LIB: &str = r#"#[covreq::req("T-1")]
pub fn f() {}

#[covreq::req("T-1")]
pub struct S;
"#;

fn requirements(id: &str) -> String {
    format!("[[requirement]]\nid = \"{id}\"\ntitle = \"Test\"\n")
}

/// A fresh crate that depends on this one, under cargo's temp dir for integration tests.
fn demo(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();
    let covreq = env!("CARGO_MANIFEST_DIR");
    fs::write(
        dir.join("Cargo.toml"),
        format!(
            "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n\
             [dependencies]\ncovreq = {{ path = {covreq:?} }}\n\n[workspace]\n"
        ),
    )
    .unwrap();
    // Reuse the workspace lock file so the build works offline.
    fs::copy(
        Path::new(covreq).join("../Cargo.lock"),
        dir.join("Cargo.lock"),
    )
    .unwrap();
    fs::write(dir.join("src/lib.rs"), LIB).unwrap();
    dir
}

fn check(dir: &Path, covreq_file: Option<&Path>) -> Output {
    let mut cmd = Command::new(std::env::var_os("CARGO").unwrap_or("cargo".into()));
    cmd.args(["check", "--offline", "--quiet", "--message-format=short"])
        .current_dir(dir)
        .env(
            "CARGO_TARGET_DIR",
            Path::new(env!("CARGO_TARGET_TMPDIR")).join("target"),
        )
        .env_remove("COVREQ_FILE");
    if let Some(file) = covreq_file {
        cmd.env("COVREQ_FILE", file);
    }
    cmd.output().unwrap()
}

fn assert_builds(dir: &Path, covreq_file: Option<&Path>) {
    let out = check(dir, covreq_file);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn assert_fails(dir: &Path, covreq_file: Option<&Path>, message: &str) {
    let out = check(dir, covreq_file);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success() && stderr.contains(message),
        "{stderr}"
    );
}

/// Rewrites a file late enough that its mtime is newer than the last build.
fn edit(path: &Path, contents: &str) {
    std::thread::sleep(Duration::from_millis(1100));
    fs::write(path, contents).unwrap();
}

#[test]
#[covreq::req("CR-3.4")]
fn requirement_changes_trigger_a_rebuild() {
    let dir = demo("rebuild_demo");
    let file = dir.join("requirements.toml");
    fs::write(&file, requirements("T-1")).unwrap();
    assert_builds(&dir, None);

    edit(&file, &requirements("T-2"));
    assert_fails(&dir, None, "unknown requirement `T-1`");
    edit(&file, &requirements("T-1"));
    assert_builds(&dir, None);

    let other = dir.join("other.toml");
    fs::write(&other, requirements("T-3")).unwrap();
    assert_fails(&dir, Some(&other), "unknown requirement `T-1`");
    assert_builds(&dir, None);
}

#[test]
#[covreq::req("CR-3.5")]
fn packaged_sources_skip_validation() {
    let dir = demo("packaged_demo");
    fs::write(dir.join("requirements.toml"), requirements("T-2")).unwrap();
    assert_fails(&dir, None, "unknown requirement `T-1`");

    // `cargo package` and registry sources keep the original manifest next to the rewritten one.
    fs::copy(dir.join("Cargo.toml"), dir.join("Cargo.toml.orig")).unwrap();
    assert_builds(&dir, None);
}
