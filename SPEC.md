# covreq Requirement ID Specification 1.0.0

## Summary

A requirement ID looks like `SW-1.2.3`: a **prefix**, a hyphen, and a dot-separated **path** of
positive integers. The path encodes the hierarchy, so `SW-1.2` is the parent of `SW-1.2.3`.

## Introduction

Traceability only works when every tool, person, and agent agrees on what an ID is. This document
defines that agreement for covreq. It is intentionally strict: there is exactly one way to write
each ID, and anything else is invalid rather than "probably fine".

The key words "MUST", "MUST NOT", "REQUIRED", "SHALL", "SHALL NOT", "SHOULD", "SHOULD NOT",
"RECOMMENDED", "MAY", and "OPTIONAL" in this document are to be interpreted as described in
[RFC 2119](https://www.rfc-editor.org/rfc/rfc2119).

## Specification

### Identifiers

1. A requirement ID MUST consist of a prefix, followed by a single hyphen-minus (`-`), followed
   by a path. Example: `SW-1.2`.
2. The prefix MUST be 1 to 8 characters long, MUST start with an uppercase ASCII letter (`A-Z`),
   and MUST contain only uppercase ASCII letters and ASCII digits (`0-9`). Examples: `SW`, `SYS`,
   `HMI2`.
3. The path MUST be one or more segments separated by a single full stop (`.`). Empty segments
   are not allowed (`SW-1..2`, `SW-1.` and `SW-.1` are invalid).
4. Each segment MUST be a positive decimal integer (1 or greater), MUST NOT contain leading
   zeros, and MUST NOT exceed 4294967295 (2^32 - 1). `SW-0`, `SW-01` and `SW-1.02` are invalid.
5. IDs are case-sensitive and MUST NOT contain whitespace or any character not permitted above.
   Tools MUST NOT normalize IDs (for example by changing case, trimming whitespace, or stripping
   leading zeros). An ID that does not match the grammar exactly is invalid.

### Hierarchy

6. The parent of an ID with two or more segments is the ID formed by removing its last segment
   and the full stop before it. The parent of `SW-1.2.3` is `SW-1.2`. An ID with exactly one
   segment is a **root** and has no parent. Roots that share a prefix form a **prefix group**.
   There is no limit on depth.
7. Every ancestor of a declared requirement MUST also be declared. Declaring `SW-1.2.3` requires
   declaring `SW-1.2` and `SW-1`.
8. Holes in numbering are allowed. `SW-1.1` and `SW-1.3` MAY exist without `SW-1.2`.

### Ordering

9. IDs are ordered by comparing prefixes by byte value, then comparing path segments numerically
   from left to right. The first difference decides. When one path is a leading part of the
   other, the shorter path comes first, so a parent always precedes its children. Example:
   `SW-1 < SW-1.1 < SW-1.2 < SW-1.10 < SW-2 < SYS-1`.

### Lifecycle

10. Every requirement has a status: `draft`, `active`, or `retired`. The default is `active`.
11. A `draft` requirement MAY be referenced by code and tests. Draft requirements are excluded
    from coverage and from gap counts.
12. A `retired` requirement MUST NOT be referenced by code or tests. Retired requirements are
    excluded from coverage and from gap counts.
13. A requirement MUST NOT have a status more active than its parent, where
    `active` > `draft` > `retired`. An active requirement MAY have draft or retired children; a
    retired requirement MUST only have retired children.
14. Once an ID has been used, it MUST NOT be given a different meaning. Requirements SHOULD NOT
    be deleted; set their status to `retired` instead. A retired ID MUST NOT be reused.

### Coverage

15. A code item that references a requirement is a **test** when it is a function carrying a test
    attribute (for example `#[test]` or `#[tokio::test]`). Every other referencing item is an
    **implementation**.
16. The **effective children** of a requirement are its children whose status is `active`. A
    requirement with no effective children is a **leaf**.
17. An active leaf is **covered** when it is referenced by at least one implementation and at
    least one test.
18. An active requirement that is not a leaf is covered when all of its effective children are
    covered. References made directly to a non-leaf requirement are informational and do not
    affect its coverage.
19. Coverage is the number of covered active leaves divided by the number of active leaves,
    expressed as a percentage. With no active leaves, coverage is 100%.

## The requirements file

20. Requirements MUST be declared in a TOML file named `requirements.toml`, placed at the root
    of the Cargo workspace. Tools MAY accept another path through explicit configuration (for
    example the `COVREQ_FILE` environment variable).
21. Each requirement MUST be an entry in the `requirement` array of tables with the keys below.
    Unknown keys MUST be rejected.

    | Key | Type | Required | Meaning |
    |---|---|---|---|
    | `id` | string | yes | A valid requirement ID. MUST be unique within the file. |
    | `title` | string | yes | Short, non-empty summary. |
    | `description` | string | no | Longer explanation. |
    | `status` | string | no | `draft`, `active` (default), or `retired`. |

22. Tool settings MAY be placed in an optional `covreq` table. When `covreq.spec` is present, it
    MUST name a version of this specification, and tools MUST reject a file whose major version
    they do not support.

Example:

```toml
[covreq]
spec = "1.0.0"

[[requirement]]
id = "SW-1"
title = "Configuration loading"

[[requirement]]
id = "SW-1.1"
title = "Parse TOML configuration files"
description = "Reads the file at startup and reports syntax errors with line numbers."

[[requirement]]
id = "SW-1.2"
title = "Reject unknown configuration keys"
status = "draft"
```

## Grammar

Backus-Naur form grammar for valid requirement IDs:

```
<req-id>        ::= <prefix> "-" <path>

<prefix>        ::= <letter>
                  | <letter> <prefix-chars>         ; 8 characters at most

<prefix-chars>  ::= <prefix-char>
                  | <prefix-char> <prefix-chars>

<prefix-char>   ::= <letter> | <digit>

<path>          ::= <segment>
                  | <segment> "." <path>

<segment>       ::= <positive-digit>
                  | <positive-digit> <digits>       ; value <= 4294967295

<digits>        ::= <digit>
                  | <digit> <digits>

<digit>         ::= "0" | <positive-digit>

<positive-digit> ::= "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9"

<letter>        ::= "A" | "B" | "C" | "D" | "E" | "F" | "G" | "H" | "I" | "J"
                  | "K" | "L" | "M" | "N" | "O" | "P" | "Q" | "R" | "S" | "T"
                  | "U" | "V" | "W" | "X" | "Y" | "Z"
```

A regular expression equivalent (without the numeric upper bound):

```
^[A-Z][A-Z0-9]{0,7}-[1-9][0-9]*(\.[1-9][0-9]*)*$
```

## FAQ

### Why no zero segments?

Requirements are counted, not offset. `SW-1` is the first requirement, and there is no
requirement zero. Allowing `0` would also invite `SW-0` as a catch-all bucket, which defeats
traceability.

### Why must every ancestor be declared?

An undeclared parent has no title, no description, and no owner. Requiring it keeps the tree
readable and makes coverage rollup meaningful at every level.

### Can I renumber requirements?

No. IDs are referenced from code, tests, commits, and documents. Retire the old ID and declare a
new one instead.

### Why is the prefix limited to 8 characters?

Prefixes name a domain (`SW`, `SYS`, `HMI`), not a sentence. Short prefixes keep annotations and
reports readable.

### Can two prefixes be related, such as `SYS-1` being the parent of `SW-1`?

No. Hierarchy is encoded only by the path, so it can always be computed from the ID alone. Use
separate prefix groups for separate domains.

### Should IDs be case-insensitive for convenience?

No. Tools must report `sw-1` as invalid so that every ID has exactly one spelling. covreq
suggests the corrected form in its error message.
