use covreq::req;

#[req("sw-01")]
fn lowercase() {}

#[req("UI-0")]
fn zero() {}

#[req("UI-1.1", "UI-1.1")]
fn duplicate() {}

#[req(UI-1)]
fn not_a_literal() {}

#[req()]
fn empty() {}

fn main() {}
