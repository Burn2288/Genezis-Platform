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

use super::limits::{self, Budget};
use std::{iter::Peekable, str::Chars};
fn work(budget: &mut Budget, units: u64) -> Result<(), RegexError> {
    budget.spend(units).map_err(|_| RegexError::Budget)
}
fn push<T>(values: &mut Vec<T>, value: T, budget: &mut Budget) -> Result<(), RegexError> {
    if values.len() == values.capacity() {
        let capacity = values
            .capacity()
            .checked_mul(2)
            .unwrap_or(usize::MAX)
            .max(4);
        let bytes = capacity
            .checked_mul(std::mem::size_of::<T>())
            .ok_or(RegexError::Budget)?;
        // Charge the WHOLE new allocation, retaining the old charge too. This
        // conservatively covers realloc overlap; no per-pattern refund/reset.
        budget.allocate(bytes).map_err(|_| RegexError::Budget)?;
        values
            .try_reserve_exact(capacity - values.len())
            .map_err(|_| RegexError::Budget)?;
        let actual = values
            .capacity()
            .checked_mul(std::mem::size_of::<T>())
            .ok_or(RegexError::Budget)?;
        if actual > bytes {
            budget
                .allocate(actual - bytes)
                .map_err(|_| RegexError::Budget)?;
        }
    }
    values.push(value);
    Ok(())
}
fn take(chars: &mut Peekable<Chars<'_>>, budget: &mut Budget) -> Result<char, RegexError> {
    work(budget, 1)?;
    chars.next().ok_or(RegexError::Invalid)
}
fn escaped(chars: &mut Peekable<Chars<'_>>, budget: &mut Budget) -> Result<Atom, RegexError> {
    Ok(match take(chars, budget)? {
        'n' => Atom::Literal('\n'),
        'r' => Atom::Literal('\r'),
        't' => Atom::Literal('\t'),
        'd' => Atom::Digit,
        'w' => Atom::Word,
        's' => Atom::Space,
        c @ ('\\' | '.' | '^' | '$' | '*' | '+' | '?' | '[' | ']' | '(' | ')' | '{' | '}' | '|'
        | '-') => Atom::Literal(c),
        _ => return Err(RegexError::Unsupported),
    })
}
fn class_char(
    c: char,
    chars: &mut Peekable<Chars<'_>>,
    budget: &mut Budget,
) -> Result<char, RegexError> {
    match c {
        '\\' => match escaped(chars, budget)? {
            Atom::Literal(c) => Ok(c),
            _ => Err(RegexError::Unsupported),
        },
        '[' | '&' => Err(RegexError::Unsupported),
        ']' => Err(RegexError::Invalid),
        _ => Ok(c),
    }
}
fn class(chars: &mut Peekable<Chars<'_>>, budget: &mut Budget) -> Result<Atom, RegexError> {
    let negated = if chars.peek() == Some(&'^') {
        take(chars, budget)?;
        true
    } else {
        false
    };
    let mut ranges = Vec::new();
    loop {
        let c = take(chars, budget)?;
        if c == ']' {
            if ranges.is_empty() {
                return Err(RegexError::Invalid);
            }
            break;
        }
        let first = class_char(c, chars, budget)?;
        let last = if chars.peek() == Some(&'-') {
            take(chars, budget)?;
            if chars.peek() == Some(&']') {
                push(&mut ranges, (first, first), budget)?;
                push(&mut ranges, ('-', '-'), budget)?;
                continue;
            }
            let end = take(chars, budget)?;
            class_char(end, chars, budget)?
        } else {
            first
        };
        if first > last {
            return Err(RegexError::Invalid);
        }
        push(&mut ranges, (first, last), budget)?;
    }
    Ok(Atom::Class { negated, ranges })
}
impl SafeRegex {
    pub(crate) fn compile(pattern: &str, budget: &mut Budget) -> Result<Self, RegexError> {
        limits::check_pattern(pattern).map_err(|_| RegexError::Invalid)?;
        let mut chars = pattern.chars().peekable();
        let mut tokens = Vec::new();
        let anchored_start = if chars.peek() == Some(&'^') {
            take(&mut chars, budget)?;
            true
        } else {
            false
        };
        let mut anchored_end = false;
        while chars.peek().is_some() {
            let c = take(&mut chars, budget)?;
            let atom = match c {
                '$' if chars.peek().is_none() => {
                    anchored_end = true;
                    break;
                }
                '^' | '$' | '(' | ')' | '{' | '}' | '|' | '*' | '+' | '?' | ']' => {
                    return Err(RegexError::Unsupported)
                }
                '.' => Atom::Dot,
                '[' => class(&mut chars, budget)?,
                '\\' => escaped(&mut chars, budget)?,
                c => Atom::Literal(c),
            };
            let repeat = match chars.peek() {
                Some('?') => {
                    take(&mut chars, budget)?;
                    Repeat::Optional
                }
                Some('*') => {
                    take(&mut chars, budget)?;
                    Repeat::Star
                }
                Some('+') => {
                    take(&mut chars, budget)?;
                    Repeat::Plus
                }
                _ => Repeat::Once,
            };
            if matches!(chars.peek(), Some('?' | '*' | '+')) {
                return Err(RegexError::Unsupported);
            }
            push(&mut tokens, Token { atom, repeat }, budget)?;
        }
        work(budget, 1)?;
        Ok(Self {
            tokens,
            anchored_start,
            anchored_end,
        })
    }
    fn closure(&self, states: &mut [u8], budget: &mut Budget) -> Result<(), RegexError> {
        for (i, token) in self.tokens.iter().enumerate() {
            work(budget, 1)?;
            if states[i] != 0 && matches!(token.repeat, Repeat::Optional | Repeat::Star) {
                states[i + 1] = 1;
            }
        }
        Ok(())
    }
    pub(crate) fn is_match(&self, text: &str, budget: &mut Budget) -> Result<bool, RegexError> {
        limits::check_text(text).map_err(|_| RegexError::Invalid)?;
        let n = self.tokens.len() + 1;
        budget
            .allocate(n.checked_mul(2).ok_or(RegexError::Budget)?)
            .map_err(|_| RegexError::Budget)?;
        let mut active = vec![0u8; n];
        let mut next = vec![0u8; n];
        active[0] = 1;
        self.closure(&mut active, budget)?;
        if active[n - 1] != 0 && !self.anchored_end {
            return Ok(true);
        }
        for c in text.chars() {
            work(budget, 1)?;
            if !self.anchored_start {
                active[0] = 1;
            }
            self.closure(&mut active, budget)?;
            work(budget, n as u64)?;
            next.fill(0);
            for (i, token) in self.tokens.iter().enumerate() {
                work(budget, 1)?;
                if active[i] == 0 || !token.atom.matches(c, budget)? {
                    continue;
                }
                next[i + 1] = 1;
                if matches!(token.repeat, Repeat::Star | Repeat::Plus) {
                    next[i] = 1;
                }
            }
            std::mem::swap(&mut active, &mut next);
            self.closure(&mut active, budget)?;
            if active[n - 1] != 0 && !self.anchored_end {
                return Ok(true);
            }
        }
        work(budget, 1)?;
        Ok(active[n - 1] != 0)
    }
}
impl Atom {
    fn matches(&self, c: char, budget: &mut Budget) -> Result<bool, RegexError> {
        work(budget, 1)?;
        Ok(match self {
            Self::Literal(want) => c == *want,
            Self::Dot => c != '\n',
            Self::Digit => c.is_ascii_digit(),
            Self::Word => c.is_ascii_alphanumeric() || c == '_',
            Self::Space => matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0c'),
            Self::Class { negated, ranges } => {
                let mut found = false;
                for (first, last) in ranges {
                    work(budget, 1)?;
                    if *first <= c && c <= *last {
                        found = true;
                        break;
                    }
                }
                found != *negated
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finite_unicode_profile_rejects_forbidden_syntax_and_meters_actual_work() {
        let mut budget = Budget::new();
        let regex = SafeRegex::compile("^Привіт [a-z]+.*$", &mut budget).unwrap();
        assert!(regex.is_match("Привіт world!", &mut budget).unwrap());
        assert!(!regex.is_match("привіт world!", &mut budget).unwrap());
        for pattern in ["(?=a)", "(a)\\1", "a{1000000000}", "a**"] {
            assert!(SafeRegex::compile(pattern, &mut Budget::new()).is_err());
        }
        let mut budget = Budget::new();
        let regex = SafeRegex::compile("a*a*a*a*a*b", &mut budget).unwrap();
        assert_eq!(
            regex.is_match(&"a".repeat(4096), &mut budget),
            Err(RegexError::Budget)
        );
        assert!(budget.finish().is_err());
    }
}
