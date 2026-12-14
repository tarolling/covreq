# Requirement ID rules (covreq ID Spec 1.0.0)

## Grammar

```
<req-id>  ::= <prefix> "-" <path>
<prefix>  ::= uppercase letter, then up to 7 uppercase letters or digits
<path>    ::= <segment> ( "." <segment> )*
<segment> ::= positive integer, no leading zeros
```

Regex: `^[A-Z][A-Z0-9]{0,7}-[1-9][0-9]*(\.[1-9][0-9]*)*$`

## Valid and invalid

| ID | Valid | Why |
|---|---|---|
| `SW-1` | yes | Root in prefix group `SW` |
| `SW-1.2.10` | yes | Grandchild of `SW-1` |
| `HMI2-3` | yes | Digits are allowed after the first letter |
| `sw-1` | no | Prefix must be uppercase; write `SW-1` |
| `SW-01` | no | Leading zero; write `SW-1` |
| `SW-0` | no | Segments start at 1 |
| `SW-1.` | no | Empty segment |
| `SW_1` | no | Separator must be `-` |
| `SOFTWARE1-1` | no | Prefix longer than 8 characters |
| `SW-1a` | no | Segments are numbers only |

## Rules that matter when drafting

- **Hierarchy comes from the ID.** `SW-1.2` is the parent of `SW-1.2.3`. Prefixes are
  independent; `SYS-1` is never the parent of `SW-1`.
- **Declare every ancestor.** Declaring `SW-1.2.3` requires `SW-1.2` and `SW-1`.
- **Holes are fine.** `SW-1.1` and `SW-1.3` may exist without `SW-1.2`.
- **Ordering is numeric.** `SW-1.2 < SW-1.10 < SW-2`.
- **IDs are permanent.** Never renumber, reuse, or give an ID a new meaning. Retire instead.

## Status

| Status | Referenced by code | Counted in coverage |
|---|---|---|
| `active` (default) | yes | yes |
| `draft` | yes | no |
| `retired` | no (compile error) | no |

A requirement cannot be more active than its parent (`active` > `draft` > `retired`).

## Coverage

- A **leaf** is a requirement with no active children.
- A leaf is **covered** when at least one implementation and at least one test reference it.
  Tests are functions with a test attribute (`#[test]`, `#[tokio::test]`, `#[rstest]`, ...).
  Every other annotated item is an implementation.
- A parent is covered when all of its active children are covered. Annotations placed directly on
  a parent are shown but do not change its coverage.
- Coverage % = covered active leaves / active leaves (100% when there are none).
