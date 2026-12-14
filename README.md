# covreq

Requirements traceability for Rust. Declare requirements in `requirements.toml`, tag the code
that implements them and the tests that verify them with `#[req("ID")]`, and run `cargo covreq`
to see the requirement tree and where the gaps are.

```
covreq: 10 requirements · 4/6 leaves covered (66.7%) · 7 gaps

CFG  Configuration                              3/4 (75.0%)
├── ✔ CFG-1  Load configuration                 covered 2/2
│   ├── ✔ CFG-1.1  Parse TOML files             impl 1 · test 1
│   └── ✔ CFG-1.2  Merge environment overrides  impl 1 · test 1
└── ◐ CFG-2  Validate configuration             partial 1/2
    ├── ✔ CFG-2.1  Reject unknown keys          impl 1 · test 1
    └── ✘ CFG-2.2  Report line numbers          untested · impl 1 · test 0

CLI  Command line                               1/2 (50.0%)
├── ✔ CLI-1  Print version                      impl 1 · test 1
└── ? CLI-2  (not declared)                     uncovered 0/1
    └── ✘ CLI-2.1  Shell completions            unimplemented · impl 0 · test 1

1 draft requirement hidden, use --show-drafts; 1 retired requirement hidden, use --show-retired

Gaps (7)
  malformed-id       basic::cli::bad              src/cli/mod.rs:9      invalid requirement ID `cli-2`: prefix must be uppercase; ...
  unknown-id         CLI-9                        src/cli/mod.rs:6      `CLI-9` is not declared in requirements.toml; did you mean `CLI-1`?
  missing-ancestor   CLI-2                        requirements.toml:48  `CLI-2` is not declared but its descendant `CLI-2.1` is (SPEC rule 7)
  retired-reference  CFG-3                        src/config.rs:18      `legacy` references retired requirement `CFG-3` (SPEC rule 12)
  unimplemented      CLI-2.1                                            Shell completions
  untested           CFG-2.2                                            Report line numbers
  unannotated-test   basic::config::tests::smoke  src/config.rs:36
```

- **Compile-time checks.** `#[req]` rejects malformed, undeclared, and retired IDs, with
  "did you mean" suggestions. Editing `requirements.toml` triggers a rebuild.
- **Static scan.** `cargo covreq` parses your sources with `syn`; no tests run and no code is
  instrumented.
- **Reports.** Colored terminal tree, JSON, Markdown, Mermaid, Graphviz DOT, and a self-contained
  HTML page.
- **CI gate.** `cargo covreq check` fails on denied gap kinds or coverage below a threshold.
- **AI agent skill.** `covreq-setup` sets covreq up in an existing project and drafts requirements
  from its docs, code, and tests, with your approval before anything is written.

## Quick start

```sh
cargo install cargo-covreq --locked
cargo covreq init --prefix APP --title "My app"   # writes requirements.toml at the workspace root
cargo add covreq                                   # in each crate you annotate
```

Replace the draft example in `requirements.toml` with your requirements:

```toml
[[requirement]]
id = "APP-1"
title = "Configuration"

[[requirement]]
id = "APP-1.1"
title = "Parse TOML files"
description = "Reads the config file at startup and reports syntax errors with line numbers."
```

Annotate the implementation and the tests:

```rust
#[covreq::req("APP-1.1")]
pub fn parse(text: &str) -> Result<Config, Error> {
    // ...
}

#[cfg(test)]
mod tests {
    #[test]
    #[covreq::req("APP-1.1")]
    fn parses_valid_file() {
        // ...
    }
}
```

Then run `cargo covreq`.

Each [GitHub release](https://github.com/tarolling/covreq/releases) also has prebuilt
`cargo-covreq` binaries for Linux, macOS, and Windows (x64 and arm64), which
`cargo binstall cargo-covreq` installs. Every archive has a build provenance attestation:

```sh
gh attestation verify cargo-covreq-x86_64-unknown-linux-musl-v0.1.0.tar.gz --repo tarolling/covreq
```

## Annotating code

`#[covreq::req(...)]` (or `#[req(...)]` after `use covreq::req;`) takes one or more ID string
literals and returns the item unchanged. It goes on:

- free functions, methods, and trait methods with a default body
- structs, enums, traits, and impl blocks
- test functions (place it after `#[test]`)

```rust
#[covreq::req("STORE-1.2", "STORE-1.3")]
impl Store for FileStore {
    // ...
}
```

A function is a **test** when it has an attribute listed in `covreq.test_attributes` (`#[test]`,
`#[tokio::test]`, `#[rstest]`, ...). Every other annotated item is an **implementation**.

### Optional dependency

To keep `covreq` out of normal builds, make it an optional dependency and wrap the attribute in
`cfg_attr`. The scanner reads the attribute whatever the predicate; compile-time checks run only
when the feature is on.

```toml
[dependencies]
covreq = { version = "0.1", optional = true }
```

```rust
#[cfg_attr(feature = "covreq", covreq::req("APP-1.1"))]
pub fn parse(text: &str) -> Result<Config, Error> {
    // ...
}
```

### Compile-time validation

With the `validate` feature (on by default), `#[req]` loads `requirements.toml` and fails the
build on undeclared or retired IDs. The file is found through the `COVREQ_FILE` environment
variable or by walking up from the crate's directory. Validation is skipped for packaged sources
(registry dependencies, `cargo install`), which do not ship the file. Disable it with
`default-features = false`; IDs are then only checked against the grammar.

## Requirement IDs

IDs look like `SW-1.2.3`: an uppercase prefix of up to 8 characters, a hyphen, and dot-separated
positive integers. The ID encodes the hierarchy, so `SW-1.2` is the parent of `SW-1.2.3`. The
rules are defined in [SPEC.md](SPEC.md) (covreq ID Spec 1.0.0). In short:

- There is exactly one way to write each ID: `sw-1`, `SW-01`, and `SW-1.` are invalid.
- Every ancestor of a declared ID must be declared too.
- Ordering is numeric per segment: `SW-1.2 < SW-1.10 < SW-2`.
- IDs are permanent. Never renumber or reuse them; set `status = "retired"` instead.

## requirements.toml

All `[covreq]` keys are optional. Unknown keys are errors, so typos are caught.

```toml
[covreq]
spec = "1.0.0"                       # ID spec version; the major version must match
report_unannotated_tests = true      # report tests without #[req] as gaps
test_attributes = ["test", "rstest", "test_case", "proptest", "quickcheck"]
targets = ["lib", "bin", "test"]     # cargo target kinds to scan: lib, bin, test, bench, example
exclude = ["src/generated/**"]       # globs relative to the workspace root

[covreq.prefixes]                    # display titles for prefix groups
CFG = "Configuration"

[covreq.check]                       # used by `cargo covreq check`
deny = ["malformed-id", "unknown-id", "missing-ancestor", "duplicate-id",
        "status-conflict", "retired-reference", "unimplemented", "untested",
        "unannotated-test"]
min_coverage = 100.0

[[requirement]]
id = "CFG-1"                         # required
title = "Load configuration"         # required
description = "Optional longer text."
status = "active"                    # active (default), draft, or retired
```

`test_attributes` entries without `::` match the last path segment, so `test` also matches
`tokio::test`. Entries with `::` must match the whole attribute path.

Draft requirements may be referenced but are not counted. Retired requirements must not be
referenced. A requirement cannot be more active than its parent.

## Coverage and gaps

- A **leaf** is a requirement with no active children. It is **covered** when at least one
  implementation and at least one test reference it.
- A parent is covered when all of its active children are covered. Annotations on a parent are
  shown but do not change its status.
- Coverage is covered active leaves divided by active leaves.

| Gap kind | Meaning |
|---|---|
| `malformed-id` | An ID in code or the file breaks the grammar |
| `unknown-id` | Code references an ID that is not declared |
| `missing-ancestor` | A declared ID's parent is not declared |
| `duplicate-id` | An ID is declared twice |
| `status-conflict` | A requirement is more active than its parent |
| `retired-reference` | Code references a retired requirement |
| `unimplemented` | An active leaf has no implementation |
| `untested` | An active leaf has no test |
| `unannotated-test` | A test references no requirement |

## Command line

| Command | Purpose |
|---|---|
| `cargo covreq [tree]` | Requirement tree and gap list (default) |
| `cargo covreq report -f FORMAT [-o PATH]` | `json`, `markdown`, `html`, `mermaid`, or `dot` |
| `cargo covreq check` | Exit 1 on denied gaps or coverage below `min_coverage` |
| `cargo covreq validate` | Check `requirements.toml` without scanning code |
| `cargo covreq init [--prefix P] [--title T] [--force]` | Write a starter `requirements.toml` |
| `cargo covreq skill install` / `skill print [FILE]` | Install or print the agent skill |

View options for `tree` and `report`: `--gaps-only`, `--root ID`, `--prefix P`, `--depth N`,
`-v` (list linked items with `file:line`; graph formats add them as nodes), `--show-drafts`,
`--show-retired`. JSON ignores view filters and is always complete.

Workspace options: `--manifest-path`, `--requirements PATH`, `-p/--package NAME`,
`--no-unannotated`, `--color auto|always|never` (`NO_COLOR` is respected).

Exit codes: 0 success, 1 check or validation failed, 2 usage or configuration error.

If you pass `--requirements` with a non-default path, set `COVREQ_FILE` to the same path for
builds so the attribute macro checks against the same file.

## CI

```yaml
- run: cargo install cargo-covreq --locked
- run: cargo covreq check
- run: cargo covreq report --format markdown >> "$GITHUB_STEP_SUMMARY"
  if: always()
```

For a gradual rollout, deny only the structural gap kinds and set `min_coverage` to today's
coverage, then raise it over time:

```toml
[covreq.check]
deny = ["malformed-id", "unknown-id", "missing-ancestor", "duplicate-id",
        "status-conflict", "retired-reference"]
min_coverage = 60.0
```

## AI agent skill

The `covreq-setup` skill guides an AI coding agent through adopting covreq: it surveys the
project, drafts a requirement tree and an annotation plan, **asks for your approval**, then writes
`requirements.toml`, adds annotations, and reports the gaps. It only adds attributes and
dependencies and never changes behavior. It follows the [Agent Skills](https://agentskills.io)
format, so it works with GitHub Copilot, Claude Code, and other compatible agents.

```sh
cargo covreq skill install                  # .github/skills/covreq-setup in this workspace
cargo covreq skill install --target claude  # .claude/skills (or --target agents for .agents/skills)
cargo covreq skill install --user           # ~/.copilot/skills, ~/.claude/skills, or ~/.agents/skills
```

Then ask your agent to "set up covreq in this project". The skill source lives in
[`cargo-covreq/skills/covreq-setup`](cargo-covreq/skills/covreq-setup).

## Limitations

- covreq reads source files, so items generated by macros are invisible.
- Renamed imports such as `use covreq::req as trace;` are not recognized.
- Modules, constants, statics, type aliases, and doc tests cannot be annotated.
- `cfg` is ignored: every item in the source counts, whatever the build configuration.
- One `requirements.toml` per workspace is assumed.
- Linkage is static. A linked test counts whether or not it passes, so keep running your tests.

## Crates

| Crate | Purpose |
|---|---|
| [`covreq`](covreq) | The `#[req]` attribute. Depend on this one. |
| [`cargo-covreq`](cargo-covreq) | The `cargo covreq` command. |
| [`covreq-core`](covreq-core) | ID grammar and `requirements.toml` model, shared by the others. |
| [`covreq-macros`](covreq-macros) | Proc-macro implementation behind `covreq`. |

The minimum supported Rust version is 1.88.

## Development

covreq traces its own requirements (prefix `CR` in [requirements.toml](requirements.toml)):

```sh
cargo test --workspace
cargo run -p cargo-covreq -- covreq check
```

### Releasing

1. Bump `version` in the root `Cargo.toml` and in the `version` of each internal path
   dependency, then merge to `main`.
2. Tag and push: `git tag -a v0.2.0 -m "covreq 0.2.0" && git push origin v0.2.0`.

The [release workflow](.github/workflows/release.yml) checks that the tag matches the crate
versions, runs the tests, builds `cargo-covreq` for six targets, publishes the crates with
crates.io [Trusted Publishing](https://crates.io/docs/trusted-publishing), and creates a GitHub
release with the binaries, `SHA256SUMS`, and attestations. Crates already on crates.io are
skipped, so a failed run can be re-run. To release an existing tag, run the workflow manually.

Workflow actions are pinned in [`actions.lock`](.github/workflows/actions.lock). After changing
a `uses:` line, run `gh actions-lock` (`gh extension install github/gh-actions-lock`).
Dependabot keeps the pins current, and CI fails when the lockfile is stale.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.
