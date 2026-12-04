//! DEV18 S2 SELECTED engine: small bounded RE2-compatible SUBSET, no dependency.
//! S4: NO Cargo/lock change needed. This is a finite token-NFA, no recursion,
//! backtracking, generated code, I/O, global cache or opaque engine allocation.
//! Supported: Unicode literals, dot(except newline), leading ^/trailing $,
//! scalar classes/ranges [abc]/[a-z]/[^x], escapes of metacharacters + n/r/t,
//! ASCII \\d/\\w/\\s, and ONE ?,*,+ quantifier per atom. Exact case-sensitive.
//! Rejected: grouping/alternation, counted repetition {m,n}, lazy/possessive or
//! stacked quantifiers, inline flags, lookaround, backreferences, Unicode property
//! escapes and class set operations. Rejecting counted repetition prevents giant
//! expanded state allocations. Unsupported syntax NEVER falls back to literals.
//! Pattern <=256 UTF8 bytes, inspected input <=4096 bytes; all token/range/state
//! vector capacities charged to the SAME S3 Budget across every pattern and IR.
//! Evaluation charges actual active-state/epsilon/class/char steps and checks
//! monotonic deadline throughout; no regex library or unmetered search call.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RegexError {
    Invalid,
    Unsupported,
    Budget,
}
#[derive(Debug)]
enum Atom {
    Literal(char),
    Dot,
    Digit,
    Word,
    Space,
    Class {
        negated: bool,
        ranges: Vec<(char, char)>,
    },
}
#[derive(Clone, Copy, Debug)]
enum Repeat {
    Once,
    Optional,
    Star,
    Plus,
}
#[derive(Debug)]
struct Token {
    atom: Atom,
    repeat: Repeat,
}
#[derive(Debug)]
pub(crate) struct SafeRegex {
    tokens: Vec<Token>,
    anchored_start: bool,
    anchored_end: bool,
}
