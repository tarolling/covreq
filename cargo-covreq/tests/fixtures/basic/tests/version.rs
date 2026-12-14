#[test]
#[covreq::req("CLI-1")]
fn prints_version() {}

#[tokio::test]
#[covreq::req("CLI-2.1")]
async fn completions_work() {}
