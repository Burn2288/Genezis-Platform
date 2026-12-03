//! Mandatory sealed policy path. Synthetic provenance never becomes product authority.
use super::registry::DispatchLane;
use std::{
    fmt,
    sync::{Arc, Mutex},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PolicyRealm {
    Product,
    SecretIntake,
    OpAuth,
    OpCase,
    Bootstrap,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PolicyError {
    AuthorityUnavailable,
    InvalidPolicy,
    BindingMismatch,
    WrongRealm,
    ForeignScope,
    Denied,
    Revoked,
    Expired,
    NotReady,
    CurrentWatermarkUnavailable,
    UnsupportedLane,
    SourceUnavailable,
}
impl fmt::Display for PolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DISPATCH_POLICY_DENIED:{self:?}")
    }
}
impl std::error::Error for PolicyError {}

/// Static descriptor requirements only, never an authorization result.
#[derive(Clone, Eq, PartialEq)]
pub(crate) struct PolicySpec {
    realm: PolicyRealm,
    lane: DispatchLane,
    resolver: &'static str,
    capability: &'static str,
    assurance: &'static str,
    ports: &'static [&'static str],
}
impl PolicySpec {
    pub(crate) fn new(
        realm: PolicyRealm,
        lane: DispatchLane,
        resolver: &'static str,
        capability: &'static str,
        assurance: &'static str,
        ports: &'static [&'static str],
    ) -> Result<Self, PolicyError> {
        let expected = match lane {
            DispatchLane::Normal => PolicyRealm::Product,
            DispatchLane::SecretIntake => PolicyRealm::SecretIntake,
            DispatchLane::OpAuth => PolicyRealm::OpAuth,
            DispatchLane::OpCase | DispatchLane::OpCaseRead => PolicyRealm::OpCase,
        };
        if realm != expected
            || [resolver, capability, assurance]
                .iter()
                .any(|s| s.is_empty())
            || ports.is_empty()
            || ports.iter().any(|p| p.is_empty())
            || ports
                .iter()
                .enumerate()
                .any(|(i, p)| ports[..i].contains(p))
        {
            return Err(PolicyError::InvalidPolicy);
        }
        Ok(Self {
            realm,
            lane,
            resolver,
            capability,
            assurance,
            ports,
        })
    }
    pub(crate) fn realm(&self) -> PolicyRealm {
        self.realm
    }
    pub(crate) fn lane(&self) -> DispatchLane {
        self.lane
    }
    pub(crate) fn selector_resolver(&self) -> &str {
        self.resolver
    }
    pub(crate) fn capability(&self) -> &str {
        self.capability
    }
    pub(crate) fn assurance_policy(&self) -> &str {
        self.assurance
    }
    pub(crate) fn port_ids(&self) -> &[&'static str] {
        self.ports
    }
    pub(crate) fn fingerprint_material(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let realm = match self.realm {
            PolicyRealm::Product => "PRODUCT",
            PolicyRealm::SecretIntake => "SECRET_INTAKE",
            PolicyRealm::OpAuth => "OP_AUTH",
            PolicyRealm::OpCase => "OP_CASE",
            PolicyRealm::Bootstrap => "BOOTSTRAP",
        };
        let lane = match self.lane {
            DispatchLane::Normal => "NORMAL",
            DispatchLane::SecretIntake => "SECRET_INTAKE",
            DispatchLane::OpAuth => "OP_AUTH",
            DispatchLane::OpCase => "OP_CASE",
            DispatchLane::OpCaseRead => "OP_CASE_READ",
        };
        for value in [
            "DEV09_POLICY_V1",
            realm,
            lane,
            self.resolver,
            self.capability,
            self.assurance,
            "CURRENT_REQUIRED",
        ]
        .into_iter()
        .chain(self.ports.iter().copied())
        {
            out.extend_from_slice(&(value.len() as u64).to_be_bytes());
            out.extend_from_slice(value.as_bytes());
        }
        out
    }
}
impl fmt::Debug for PolicySpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PolicySpec([static descriptor requirements])")
    }
}

/// Ordinary construction cannot produce an authenticated principal.
pub(crate) struct PolicySource {
    kind: SourceKind,
}
enum SourceKind {
    Unavailable,
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    Fixture(Arc<Mutex<FixtureState>>),
}
impl PolicySource {
    pub(crate) fn unavailable() -> Self {
        Self {
            kind: SourceKind::Unavailable,
        }
    }
    fn retained(&self) -> Self {
        Self {
            kind: match &self.kind {
                SourceKind::Unavailable => SourceKind::Unavailable,
                #[cfg(all(
                    feature = "dev07-isolated-harness",
                    debug_assertions,
                    target_os = "linux"
                ))]
                SourceKind::Fixture(state) => SourceKind::Fixture(Arc::clone(state)),
            },
        }
    }
}
#[derive(Clone, Copy, Eq, PartialEq)]
enum FixtureState {
    GrantedTenantA,
    GrantedOwnerA,
    Denied,
    Revoked,
    Expired,
    MissingSource,
    ForeignScope,
    ProductAttemptingOp,
    OpAttemptingProduct,
    NotReady,
    CurrentWatermarkUnavailable,
}

/// Immutable context has no externally constructible or serializable fields.
pub(crate) struct TrustedServerContext {
    scope: TrustedFixtureScope,
}
#[derive(Clone, Copy, Eq, PartialEq)]
enum TrustedFixtureScope {
    TenantA,
    OwnerA,
}
impl TrustedServerContext {
    pub(crate) fn actor_id(&self) -> &str {
        "fixture-actor-a"
    }
    pub(crate) fn scope_kind(&self) -> &str {
        match self.scope {
            TrustedFixtureScope::TenantA => "TENANT",
            TrustedFixtureScope::OwnerA => "GLOBAL_OWNER",
        }
    }
    pub(crate) fn scope_id(&self) -> &str {
        match self.scope {
            TrustedFixtureScope::TenantA => "fixture-tenant-a",
            TrustedFixtureScope::OwnerA => "fixture-owner-a",
        }
    }
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    pub(crate) fn fixture_scope_actor(
        &self,
    ) -> (
        crate::postgres::idempotency::FixtureScope,
        crate::postgres::idempotency::FixtureActor,
    ) {
        use crate::postgres::idempotency::{FixtureActor, FixtureScope};
        (
            match self.scope {
                TrustedFixtureScope::TenantA => FixtureScope::TenantA,
                TrustedFixtureScope::OwnerA => FixtureScope::GlobalOwnerA,
            },
            FixtureActor::ActorA,
        )
    }
}
macro_rules! redacted {($($t:ty),*)=>{$(impl fmt::Debug for $t {fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result {f.write_str(concat!(stringify!($t),"([redacted])"))}})*};}
redacted!(PolicySource, TrustedServerContext);

#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
pub mod isolated {
    use super::*;
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub enum FixturePolicyScenario {
        GrantedTenantA,
        GrantedOwnerA,
        Denied,
        Revoked,
        Expired,
        MissingSource,
        ForeignScope,
        ProductAttemptingOp,
        OpAttemptingProduct,
        NotReady,
        CurrentWatermarkUnavailable,
    }
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub enum FixturePolicyChange {
        Revoke,
        Expire,
        MakeNotReady,
        RemoveCurrentWatermark,
    }
    pub struct FixturePolicySource {
        source: PolicySource,
    }
    impl FixturePolicySource {
        pub fn new(scenario: FixturePolicyScenario) -> Self {
            let state = match scenario {
                FixturePolicyScenario::GrantedTenantA => FixtureState::GrantedTenantA,
                FixturePolicyScenario::GrantedOwnerA => FixtureState::GrantedOwnerA,
                FixturePolicyScenario::Denied => FixtureState::Denied,
                FixturePolicyScenario::Revoked => FixtureState::Revoked,
                FixturePolicyScenario::Expired => FixtureState::Expired,
                FixturePolicyScenario::MissingSource => FixtureState::MissingSource,
                FixturePolicyScenario::ForeignScope => FixtureState::ForeignScope,
                FixturePolicyScenario::ProductAttemptingOp => FixtureState::ProductAttemptingOp,
                FixturePolicyScenario::OpAttemptingProduct => FixtureState::OpAttemptingProduct,
                FixturePolicyScenario::NotReady => FixtureState::NotReady,
                FixturePolicyScenario::CurrentWatermarkUnavailable => {
                    FixtureState::CurrentWatermarkUnavailable
                }
            };
            Self {
                source: PolicySource {
                    kind: SourceKind::Fixture(Arc::new(Mutex::new(state))),
                },
            }
        }
        pub fn transition(&self, change: FixturePolicyChange) -> Result<(), PolicyError> {
            let SourceKind::Fixture(state) = &self.source.kind else {
                return Err(PolicyError::SourceUnavailable);
            };
            let mut state = state.lock().map_err(|_| PolicyError::SourceUnavailable)?;
            if !matches!(
                *state,
                FixtureState::GrantedTenantA
                    | FixtureState::GrantedOwnerA
                    | FixtureState::ProductAttemptingOp
            ) {
                return Err(PolicyError::Denied);
            }
            *state = match change {
                FixturePolicyChange::Revoke => FixtureState::Revoked,
                FixturePolicyChange::Expire => FixtureState::Expired,
                FixturePolicyChange::MakeNotReady => FixtureState::NotReady,
                FixturePolicyChange::RemoveCurrentWatermark => {
                    FixtureState::CurrentWatermarkUnavailable
                }
            };
            Ok(())
        }
        pub(crate) fn source(&self) -> &PolicySource {
            &self.source
        }
    }
    redacted!(FixturePolicySource);
}
