use covreq::req;

#[req("UI-1.1")]
pub fn free_fn() -> u8 {
    1
}

#[req("UI-1.1", "UI-1.2")]
pub struct Unit;

#[req("UI-1")]
pub enum Choice {
    A,
}

#[covreq::req("UI-1.1")]
pub trait Speak {
    #[req("UI-1.1")]
    fn speak(&self) -> u8 {
        0
    }
}

#[req("UI-1.1")]
impl Unit {
    #[req("UI-1.1")]
    pub const fn method(&self) -> u8 {
        2
    }
}

impl Speak for Unit {
    #[req("UI-1.2")]
    fn speak(&self) -> u8 {
        3
    }
}

#[test]
#[req("UI-1.1")]
fn a_test() {
    assert_eq!(free_fn(), 1);
}

fn main() {
    let _ = Choice::A;
    assert_eq!(Unit.method() + Unit.speak(), 5);
}
