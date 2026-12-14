use covreq::req;

#[req("CFG-1.1")]
pub fn parse(_text: &str) -> crate::Config {
    crate::Config
}

pub struct Loader;

impl Loader {
    #[covreq::req("CFG-1.2")]
    pub fn merge_env(&mut self) {}
}

#[req("CFG-2.1", "CFG-2.2")]
pub fn validate() {}

#[req("CFG-3")]
pub fn legacy() {}

#[cfg(test)]
mod tests {
    #[test]
    #[covreq::req("CFG-1.1")]
    fn parses() {}

    #[test]
    #[covreq::req("CFG-1.2")]
    fn merges() {}

    #[test]
    #[covreq::req("CFG-2.1")]
    fn rejects_unknown() {}

    #[test]
    fn smoke() {}
}
