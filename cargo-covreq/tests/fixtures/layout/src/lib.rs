mod flat;
mod nested;
#[path = "elsewhere/renamed_file.rs"]
mod renamed;
mod generated;
mod missing_file;

pub mod inline {
    #[req("LY-1.1")]
    pub fn inside() {}

    mod deeper;
}

#[req("LY-1.2")]
pub struct Plain;

#[covreq::req("LY-1.2", "LY-2")]
pub enum Choice {
    A,
}

#[cfg_attr(feature = "covreq", covreq::req("LY-1.2"))]
pub trait Shape {
    fn required(&self);

    #[req("LY-1.2")]
    fn provided(&self) {}
}

#[req("LY-1.2")]
impl Plain {
    #[req("LY-1.2")]
    pub fn method(&self) {}
}

#[cfg_attr(unix, cfg_attr(test, req("LY-2")))]
impl Shape for Plain {
    fn required(&self) {}
}

#[other::req("LY-2")]
pub fn foreign_attribute() {}

#[cfg_attr(feature = "serde", derive(Debug))]
pub struct NotAnnotated;

#[req()]
pub fn empty_args() {}

#[req(LY_1)]
pub fn bad_args() {}

#[cfg(test)]
mod tests {
    #[test]
    #[req("LY-1.2")]
    fn unit() {}

    #[tokio::test]
    async fn unannotated_async() {}

    #[rstest]
    #[req("LY-1.2")]
    fn param() {}

    #[my::custom_test]
    fn custom() {}

    #[custom_test]
    fn not_custom() {}
}
