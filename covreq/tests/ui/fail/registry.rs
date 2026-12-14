use covreq::req;

#[req("UI-1.3")]
fn unknown_with_hint() {}

#[req("ZZ-9")]
fn unknown() {}

#[req("UI-2")]
fn retired() {}

fn main() {}
