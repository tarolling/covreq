# requirements.toml reference

The file lives at the Cargo workspace root. `cargo covreq init` creates a starter file. Unknown
keys are errors, so typos are caught.

## Full example

```toml
[covreq]
spec = "1.0.0"                       # ID spec version; major version must be 1
report_unannotated_tests = true      # report tests without #[req] as gaps
test_attributes = ["test", "rstest", "test_case", "proptest", "quickcheck"]
targets = ["lib", "bin", "test"]     # cargo target kinds to scan: lib, bin, test, bench, example
exclude = ["src/generated/**"]       # globs relative to the workspace root

[covreq.prefixes]                    # optional display titles for prefix groups
CFG = "Configuration"
CLI = "Command line"

[covreq.check]                       # used by `cargo covreq check`
deny = ["malformed-id", "unknown-id", "missing-ancestor", "duplicate-id",
        "status-conflict", "retired-reference", "unimplemented", "untested",
        "unannotated-test"]
min_coverage = 100.0

[[requirement]]
id = "CFG-1"
title = "Load configuration"

[[requirement]]
id = "CFG-1.1"
title = "Parse TOML files"
description = "Reads the config file at startup and reports syntax errors with line numbers."

[[requirement]]
id = "CFG-1.2"
title = "Merge environment overrides"
status = "draft"

[[requirement]]
id = "CLI-1"
title = "Print version"
```

## Requirement keys

| Key | Required | Notes |
|---|---|---|
| `id` | yes | Valid, unique ID (see `id-spec.md`) |
| `title` | yes | Short and non-empty |
| `description` | no | One or two sentences on observable behavior |
| `status` | no | `active` (default), `draft`, or `retired` |

## Settings

All `[covreq]` keys are optional; the values above are the defaults except `exclude` and
`prefixes`, which default to empty. Without `spec`, no version check is done.

- `test_attributes`: entries without `::` match the last path segment, so `test` also matches
  `tokio::test`. Entries with `::` must match the whole attribute path.
- `deny` defaults to every gap kind. For a gradual rollout, deny only the structural kinds and
  set `min_coverage` to the current coverage rounded down.

## Gap kinds

| Kind | Meaning |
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

## File discovery

The attribute macro and the CLI both use the `COVREQ_FILE` environment variable when set, and
otherwise the first `requirements.toml` found walking up from the crate (macro) or workspace
root (CLI). Keep a single file at the workspace root.
