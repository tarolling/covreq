---
name: covreq-setup
description: Set up covreq requirements traceability in an existing Rust project, or bootstrap a requirements.toml from its code, docs, and tests. Use when asked to add requirements tracing, link tests to requirements, adopt covreq, or find untested requirements in a Cargo workspace.
---

# covreq setup

covreq links requirements to the code and tests that implement and verify them. Requirements
live in `requirements.toml` at the workspace root. Code and tests carry `#[covreq::req("ID")]`.
`cargo covreq` scans the source and shows a requirement tree with gaps.

Your job: install covreq, draft a requirement tree from evidence in the project, get the user's
approval, then write the file and annotate code and tests. Never change program behavior.

References (read when you reach the matching step):

- `references/id-spec.md`: ID grammar and rules. Read before drafting IDs.
- `references/requirements-toml.md`: file format and settings.
- `references/annotation-examples.md`: where and how to place `#[covreq::req]`.

If a reference file is missing, print it with `cargo covreq skill print references/<file>`.

## Guardrails

- Write nothing (files, dependencies, attributes) until the user approves the plan in step 6.
- Only add `requirements.toml`, the `covreq` dependency, and `#[covreq::req]` attributes, plus CI
  changes the user explicitly accepts. Do not refactor, reformat, or edit logic.
- Every requirement needs evidence (docs, public API, tests, issues). Mark uncertain ones
  `status = "draft"`. Never invent features.
- Never renumber, reuse, or delete existing IDs. Retire them with `status = "retired"`.
- Do not write new tests to fill gaps unless the user asks. Report the gaps instead.
- Skip macro-generated items; covreq cannot see them.
- Follow the project's existing style. Keep the diff minimal.

## Workflow

### 1. Preflight

- Confirm the directory is a Cargo workspace (`cargo metadata --no-deps --format-version 1`).
- Check for an existing setup: `requirements.toml` at the workspace root, or `covreq` in any
  `Cargo.toml`. If found, switch to **incremental mode**: keep every existing ID, add only new
  requirements and missing annotations, and skip `init`.
- Run `git status`. If the tree is dirty, recommend committing or stashing first so the user can
  review covreq changes on their own.

### 2. Install

- If `cargo covreq --version` fails, run `cargo install cargo-covreq --locked`.
- Do not add the `covreq` dependency yet; that happens after approval.

### 3. Survey the project

Read, in order: `README*`, `docs/`, crate and module docs (`//!`), public API (`pub` items in
each library's `lib.rs` and its modules), existing tests (unit, `tests/`, doc tests are not
traced), `CHANGELOG*`, and examples. Note which behaviors are promised and which are tested.

Choose an ID prefix to propose in step 6: one short uppercase prefix derived from the crate or
product name (for example `CFG` for `config-loader`). Use several prefixes only for clearly
separate domains, such as one per workspace member. Ask before step 6 only if the choice is
unclear.

### 4. Draft the requirement tree

- Roots (`P-1`, `P-2`, ...) are capabilities or features. Children (`P-1.1`) are specific,
  verifiable behaviors. Go deeper only when a behavior has distinct, separately testable parts.
  A root with a single behavior can stay a leaf.
- Aim for leaves that one or a few tests can verify. Prefer 5 to 30 requirements for a first pass;
  the user can grow the tree later.
- Each requirement has a short `title` (imperative or noun phrase, under 60 characters) and,
  when useful, a one-sentence `description` stating the observable behavior.
- Declare every ancestor. Number siblings in order of importance or appearance in the docs.

### 5. Draft the mapping

For each leaf, list the implementing items (functions, methods, types, impl blocks) and the tests
that verify it. Prefer the smallest item that clearly implements the behavior; only functions,
methods, types, traits, and impl blocks can be annotated (not constants or modules). One item may
reference several requirements. Note tests that match no requirement; they will be reported as
`unannotated-test` gaps unless the user disables that.

### 6. Approval gate (mandatory)

Present to the user, using your question or confirmation tool:

1. The prefix and its display title, then the proposed tree as an indented list:
   `ID  title  [draft]`.
2. The mapping: for each requirement, the items and tests you will annotate (`path` and
   `file:line`).
3. Expected gaps after setup (active leaves with no implementation or no test; drafts are not
   counted) and the expected coverage.
4. The crates that will get the `covreq` dependency, and how (see step 8). For a published
   library, offer the optional-dependency form so downstream users do not build covreq.

Ask the user to approve, edit, or reject. Apply their feedback and ask again until they approve.
Do not continue without explicit approval.

### 7. Write requirements.toml

- New setup: run `cargo covreq init --prefix <P> --title "<prefix display title>"`, then replace
  the draft example requirement with the approved tree. The example is a placeholder, so reusing
  its ID is fine. Keep the header comments.
- Incremental mode: append new requirements; do not reorder or rewrite existing entries.
- Run `cargo covreq validate`. Fix every issue it reports.

### 8. Annotate

- In each crate that gets annotations, run `cargo add covreq` (add `--dev` only when the crate
  annotates tests and nothing else). For the optional form, run
  `cargo add covreq --optional` and wrap every annotation, tests included, as
  `#[cfg_attr(feature = "covreq", covreq::req("ID"))]` (see `references/annotation-examples.md`).
- Add `#[covreq::req("ID")]` attributes using the full path, so no imports are needed. Put the
  attribute directly after `#[test]` on tests, and after doc comments but before `#[derive]` on
  other items.
- Several IDs go in one attribute: `#[covreq::req("P-1.1", "P-1.2")]`.

### 9. Build and test

Run `cargo test --workspace` (add `--features covreq` for crates using the optional form). The
attribute checks every ID against `requirements.toml` at compile time; fix unknown or retired IDs
it reports. Tests that passed before must still pass. If a crate fails to build for reasons
unrelated to covreq, stop and tell the user.

### 10. Review gaps

Run `cargo covreq` (add `-v` to list linked items) and summarize:

- Coverage percentage and covered leaf count.
- Gaps by kind, with the most important untested or unimplemented requirements.
- Suggestions for next steps, without making further changes.

### 11. Optional CI gate

Ask whether to add a CI check. If yes, add a step that runs:

```sh
cargo install cargo-covreq --locked
cargo covreq check
```

Set day-one thresholds so CI starts green: in `[covreq.check]`, deny the structural gap kinds
(`malformed-id`, `unknown-id`, `missing-ancestor`, `duplicate-id`, `status-conflict`,
`retired-reference`) and set `min_coverage` to the current coverage rounded down. For GitHub
Actions job summaries, also run
`cargo covreq report --format markdown >> "$GITHUB_STEP_SUMMARY"`.

### 12. Final report

Tell the user: files changed, requirement count by status, coverage, open gaps, and how to view
the tree (`cargo covreq`, `cargo covreq report --format html -o covreq.html`). If no
`[covreq.check]` was added, mention that `cargo covreq check` denies every gap kind and requires
100% coverage by default, so it fails until those gaps are closed or the thresholds are set.

## Command reference

| Command | Purpose |
|---|---|
| `cargo covreq` | Tree with gaps. Flags: `--gaps-only`, `--root ID`, `--prefix P`, `--depth N`, `-v`, `--show-drafts`, `--show-retired` |
| `cargo covreq validate` | Check `requirements.toml` only |
| `cargo covreq check` | CI gate; exit 1 on denied gaps or low coverage |
| `cargo covreq report --format json\|markdown\|html\|mermaid\|dot [-o FILE]` | Reports |
| `cargo covreq init [--prefix P] [--title T]` | Starter `requirements.toml` |

Exit codes: 0 success, 1 check or validation failed, 2 error.
