use covreq::req;

#[req("UI-1")]
const LIMIT: u8 = 1;

#[req("UI-1")]
mod inner {}

trait Shape {
    #[req("UI-1")]
    fn area(&self) -> f64;
}

fn main() {}
