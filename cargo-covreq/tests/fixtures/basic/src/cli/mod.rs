#[covreq::req("CLI-1")]
pub fn version() -> &'static str {
    "1.0"
}

#[covreq::req("CLI-9")]
pub fn completions() {}

#[covreq::req("cli-2")]
pub fn bad() {}
