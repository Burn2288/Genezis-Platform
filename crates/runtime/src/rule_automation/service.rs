//! DEV19 two actual calls: reserve(E1) MUST commit before complete(E2) computes.
//! S4 gateway persists each mutation through existing GLOBAL MFA UOW/audit/receipt.
//! Reserve accepts saved selectors only; complete accepts only saved evaluation ID.
//! No caller root, tenant, subject, plan, budget result or kill/confirmed boolean.
use crate::rules::model::RuleVersion;
use serde::Deserialize;
use serde_json::Value;

pub(crate) enum Request {
    Reserve {
        rule_id: String,
        version: RuleVersion,
        input_id: String,
        grant_id: String,
    },
    Complete {
        evaluation_id: String,
    },
    Read {
        evaluation_id: String,
    },
    List {
        resource_id: String,
    },
}
/// Decode RuleVersion directly from its original JSON, NEVER tagged Content.
impl<'de> Deserialize<'de> for Request {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let raw = Box::<serde_json::value::RawValue>::deserialize(d)?;
        Self::decode(raw.get()).map_err(serde::de::Error::custom)
    }
}
impl Request {
    fn decode(raw: &str) -> Result<Self, serde_json::Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "snake_case")]
        enum Kind {
            Reserve,
            Complete,
            Read,
            List,
        }
        #[derive(Deserialize)]
        struct Probe {
            kind: Kind,
        }
        macro_rules! fields {
            ($name:ident {$($field:ident:$ty:ty),*})=>{
                #[derive(Deserialize)] #[serde(deny_unknown_fields)]
                struct $name {kind:Kind,$($field:$ty),*}
                let $name {kind:_,$($field),*}=serde_json::from_str(raw)?;
            }
        }
        Ok(match serde_json::from_str::<Probe>(raw)?.kind {
            Kind::Reserve => {
                fields!(Reserve {
                    rule_id: String,
                    version: RuleVersion,
                    input_id: String,
                    grant_id: String
                });
                Self::Reserve {
                    rule_id,
                    version,
                    input_id,
                    grant_id,
                }
            }
            Kind::Complete => {
                fields!(Complete {
                    evaluation_id: String
                });
                Self::Complete { evaluation_id }
            }
            Kind::Read => {
                fields!(Read {
                    evaluation_id: String
                });
                Self::Read { evaluation_id }
            }
            Kind::List => {
                fields!(List {
                    resource_id: String
                });
                Self::List { resource_id }
            }
        })
    }
}
pub(crate) struct Outcome {
    pub(crate) detail: Value,
    pub(crate) mutated: bool,
}
// S4 callable facade will be apply(&mut IdentityUnitOfWork,&VerifiedActor,
// &command_dispatch::rules::Adapters,&mut LockedMfa,Request)->MfaResult<Outcome>.
// S1 canonical state and S2 reserve/settle API are the only ledger; bridge.rs
// stages actual per-item Outbox records in a clone and publishes whole candidate.

// Concrete commit seam for S4: E1 Outcome.pending is a PendingReservation.
// AFTER the SAME kernel commit, release it using the actual CommitReceipt and
// keep the resulting CommittedReservation in a finite SERVER-owned cache keyed
// by evaluation ID. Complete selects and TAKES that move-only work once; pass
// it as Option<CommittedReservation> to apply. Never reconstruct work from the
// client evaluation ID. Lost work conservatively expires in S2; no re-evaluate.
