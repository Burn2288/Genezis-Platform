//! DEV18 S2 pure evaluator seam, no DB/network/filesystem/secret/execution ports.
//! S1 ValidatedRule -> private typed safe expression IR; S4 verified typed input
//! is borrowed READONLY, never Deserialize client facts/authority. S3 Budget is
//! shared across compilation, text/regex evaluation and whole-plan construction.
//! Regex engine selected in regex.rs: bounded finite RE2 subset, NO dependency.
//! All/any/not use normal Boolean semantics; a missing LEAF returns false, then
//! not inverts it. Exact u64 integer/boolean/text variants; no float/string cast.
//! Compile/evaluate must fail on real units/deadline/owned-allocation exhaustion;
//! no prepared budget-result flag, no partial action plan or Outbox producer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum EvalError {
    InvalidInput,
    UnsupportedRegex,
    Budget,
}
