//! Requirement IDs as defined by `SPEC.md`.

use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;

/// Maximum prefix length (SPEC rule 2).
pub const MAX_PREFIX_LEN: usize = 8;

/// A validated requirement ID such as `SW-1.2.3`.
///
/// Ordering follows SPEC rule 9: prefix by byte value, then segments numerically, with a
/// parent ordered before its children.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct ReqId {
    raw: String,
    prefix_len: usize,
    segments: Vec<u32>,
}

impl ReqId {
    /// Parses an ID, rejecting anything that does not match the grammar exactly.
    #[cfg_attr(any(), covreq::req("CR-1.1"))]
    pub fn parse(input: &str) -> Result<Self, IdError> {
        let err = |kind| Err(IdError::new(input, kind));

        if input.is_empty() {
            return err(IdErrorKind::Empty);
        }
        if let Some(ch) = input.chars().find(|c| c.is_whitespace()) {
            return err(IdErrorKind::Whitespace(ch));
        }
        let Some((prefix, path)) = input.split_once('-') else {
            return err(IdErrorKind::MissingHyphen);
        };

        if prefix.is_empty() {
            return err(IdErrorKind::EmptyPrefix);
        }
        let first = prefix.chars().next().unwrap_or_default();
        if prefix.chars().any(|c| c.is_ascii_lowercase()) {
            return err(IdErrorKind::Lowercase);
        }
        if !first.is_ascii_uppercase() {
            return err(IdErrorKind::PrefixStart(first));
        }
        if let Some(ch) = prefix
            .chars()
            .find(|c| !(c.is_ascii_uppercase() || c.is_ascii_digit()))
        {
            return err(IdErrorKind::PrefixChar(ch));
        }
        if prefix.len() > MAX_PREFIX_LEN {
            return err(IdErrorKind::PrefixTooLong(prefix.len()));
        }

        if path.is_empty() {
            return err(IdErrorKind::EmptyPath);
        }
        let mut segments = Vec::new();
        for seg in path.split('.') {
            if seg.is_empty() {
                return err(IdErrorKind::EmptySegment);
            }
            if let Some(ch) = seg.chars().find(|c| !c.is_ascii_digit()) {
                return err(IdErrorKind::SegmentChar(ch));
            }
            if seg.bytes().all(|b| b == b'0') {
                return err(IdErrorKind::Zero);
            }
            if seg.starts_with('0') {
                return err(IdErrorKind::LeadingZero(seg.to_owned()));
            }
            match seg.parse::<u32>() {
                Ok(n) => segments.push(n),
                Err(_) => return err(IdErrorKind::SegmentOverflow(seg.to_owned())),
            }
        }

        Ok(Self {
            raw: input.to_owned(),
            prefix_len: prefix.len(),
            segments,
        })
    }

    pub fn as_str(&self) -> &str {
        &self.raw
    }

    pub fn prefix(&self) -> &str {
        &self.raw[..self.prefix_len]
    }

    pub fn segments(&self) -> &[u32] {
        &self.segments
    }

    /// Number of path segments; roots have depth 1.
    pub fn depth(&self) -> usize {
        self.segments.len()
    }

    pub fn is_root(&self) -> bool {
        self.segments.len() == 1
    }

    /// The parent ID (SPEC rule 6), or `None` for roots.
    #[cfg_attr(any(), covreq::req("CR-1.4"))]
    pub fn parent(&self) -> Option<ReqId> {
        if self.is_root() {
            return None;
        }
        let segments = self.segments[..self.segments.len() - 1].to_vec();
        Some(Self::from_parts(self.prefix(), segments))
    }

    /// Ancestors from the nearest parent up to the root.
    #[cfg_attr(any(), covreq::req("CR-1.4"))]
    pub fn ancestors(&self) -> impl Iterator<Item = ReqId> + '_ {
        std::iter::successors(self.parent(), ReqId::parent)
    }

    /// Whether `self` is a strict ancestor of `other`.
    #[cfg_attr(any(), covreq::req("CR-1.4"))]
    pub fn is_ancestor_of(&self, other: &ReqId) -> bool {
        self.prefix() == other.prefix()
            && self.segments.len() < other.segments.len()
            && other.segments.starts_with(&self.segments)
    }

    fn from_parts(prefix: &str, segments: Vec<u32>) -> Self {
        let path: Vec<String> = segments.iter().map(u32::to_string).collect();
        Self {
            raw: format!("{prefix}-{}", path.join(".")),
            prefix_len: prefix.len(),
            segments,
        }
    }
}

#[cfg_attr(any(), covreq::req("CR-1.3"))]
impl Ord for ReqId {
    fn cmp(&self, other: &Self) -> Ordering {
        self.prefix()
            .as_bytes()
            .cmp(other.prefix().as_bytes())
            .then_with(|| self.segments.cmp(&other.segments))
    }
}

impl PartialOrd for ReqId {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for ReqId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.raw)
    }
}

impl fmt::Debug for ReqId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ReqId({})", self.raw)
    }
}

impl FromStr for ReqId {
    type Err = IdError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

impl AsRef<str> for ReqId {
    fn as_ref(&self) -> &str {
        &self.raw
    }
}

impl serde::Serialize for ReqId {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.raw)
    }
}

impl<'de> serde::Deserialize<'de> for ReqId {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Self::parse(&s).map_err(serde::de::Error::custom)
    }
}

/// Why an ID failed to parse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdErrorKind {
    Empty,
    Whitespace(char),
    MissingHyphen,
    EmptyPrefix,
    Lowercase,
    PrefixStart(char),
    PrefixChar(char),
    PrefixTooLong(usize),
    EmptyPath,
    EmptySegment,
    SegmentChar(char),
    Zero,
    LeadingZero(String),
    SegmentOverflow(String),
}

/// An invalid requirement ID, with the violated SPEC rule and a suggested fix when one exists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdError {
    input: String,
    kind: IdErrorKind,
}

impl IdError {
    fn new(input: &str, kind: IdErrorKind) -> Self {
        Self {
            input: input.to_owned(),
            kind,
        }
    }

    pub fn input(&self) -> &str {
        &self.input
    }

    pub fn kind(&self) -> &IdErrorKind {
        &self.kind
    }

    /// The SPEC rule number that was violated.
    #[cfg_attr(any(), covreq::req("CR-1.2"))]
    pub fn rule(&self) -> u8 {
        use IdErrorKind::*;
        match self.kind {
            Empty | MissingHyphen => 1,
            EmptyPrefix | PrefixStart(_) | PrefixChar(_) | PrefixTooLong(_) => 2,
            EmptyPath | EmptySegment => 3,
            SegmentChar(_) | Zero | LeadingZero(_) | SegmentOverflow(_) => 4,
            Whitespace(_) | Lowercase => 5,
        }
    }

    /// Short description of the problem, without the input or rule reference.
    #[cfg_attr(any(), covreq::req("CR-1.2"))]
    pub fn reason(&self) -> String {
        use IdErrorKind::*;
        match &self.kind {
            Empty => "ID is empty".into(),
            Whitespace(c) => format!("contains whitespace ({c:?})"),
            MissingHyphen => "missing `-` between prefix and path".into(),
            EmptyPrefix => "prefix is empty".into(),
            Lowercase => "prefix must be uppercase; IDs are case-sensitive".into(),
            PrefixStart(c) => format!("prefix must start with an uppercase letter, found `{c}`"),
            PrefixChar(c) => {
                format!("prefix may only contain uppercase letters and digits, found `{c}`")
            }
            PrefixTooLong(n) => {
                format!("prefix is {n} characters long; the maximum is {MAX_PREFIX_LEN}")
            }
            EmptyPath => "path is empty; expected a number after `-`".into(),
            EmptySegment => "path contains an empty segment".into(),
            SegmentChar(c) => format!("path segments may only contain digits, found `{c}`"),
            Zero => "segments must be 1 or greater".into(),
            LeadingZero(s) => format!("segment `{s}` has a leading zero"),
            SegmentOverflow(s) => format!("segment `{s}` exceeds 4294967295"),
        }
    }

    /// A corrected ID when the fix is unambiguous (case, whitespace, leading zeros).
    #[cfg_attr(any(), covreq::req("CR-1.2"))]
    pub fn suggestion(&self) -> Option<String> {
        let mut candidate: String = self.input.split_whitespace().collect();
        if let Some((prefix, path)) = candidate.split_once('-') {
            let path: Vec<String> = path
                .split('.')
                .map(|s| {
                    let trimmed = s.trim_start_matches('0');
                    if trimmed.is_empty() {
                        s.to_owned()
                    } else {
                        trimmed.to_owned()
                    }
                })
                .collect();
            candidate = format!("{}-{}", prefix.to_ascii_uppercase(), path.join("."));
        }
        (candidate != self.input && ReqId::parse(&candidate).is_ok()).then_some(candidate)
    }
}

impl fmt::Display for IdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "invalid requirement ID `{}`: {} (SPEC rule {})",
            self.input,
            self.reason(),
            self.rule()
        )?;
        if let Some(s) = self.suggestion() {
            write!(f, "; did you mean `{s}`?")?;
        }
        Ok(())
    }
}

impl std::error::Error for IdError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(s: &str) -> ReqId {
        ReqId::parse(s).unwrap()
    }

    #[cfg_attr(any(), covreq::req("CR-1.4"))]
    #[test]
    fn parent_and_ancestors() {
        let x = id("SW-1.2.3");
        assert_eq!(x.parent(), Some(id("SW-1.2")));
        let ancestors: Vec<_> = x.ancestors().map(|a| a.to_string()).collect();
        assert_eq!(ancestors, ["SW-1.2", "SW-1"]);
        assert!(id("SW-1").parent().is_none());
        assert!(id("SW-1").is_ancestor_of(&x));
        assert!(!id("SW-1.2.3").is_ancestor_of(&x));
        assert!(!id("SYS-1").is_ancestor_of(&id("SYS-11")));
    }

    #[cfg_attr(any(), covreq::req("CR-1.2"))]
    #[test]
    fn suggestions() {
        assert_eq!(
            ReqId::parse("sw-01.2").unwrap_err().suggestion().as_deref(),
            Some("SW-1.2")
        );
        assert_eq!(ReqId::parse("SW-0").unwrap_err().suggestion(), None);
    }
}
