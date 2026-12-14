//! Compile-time behavior of `#[req]`, checked with trybuild.

#[test]
#[covreq::req("CR-3.1", "CR-3.2", "CR-3.3")]
fn ui() {
    #[allow(unsafe_code)]
    // SAFETY: runs before trybuild spawns cargo, and no other thread touches the environment.
    unsafe {
        std::env::set_var(
            "COVREQ_FILE",
            concat!(env!("CARGO_MANIFEST_DIR"), "/tests/ui/requirements.toml"),
        );
    }
    let t = trybuild::TestCases::new();
    t.pass("tests/ui/pass/*.rs");
    t.compile_fail("tests/ui/fail/*.rs");
}
