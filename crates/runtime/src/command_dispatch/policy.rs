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
    #[cfg(all(feature="dev07-isolated-harness", debug_assertions, target_os="linux"))]
    pub(crate) fn mfa() -> Self {
        Self { realm: PolicyRealm::Product,lane:DispatchLane::Normal,
        resolver:"dev11.fixture.session.resolve.v1",capability:"dev11.fixture.mfa.demo",
        assurance:"DEV11_SYNTHETIC_NONPRODUCTION",ports:&["dev11.fixture.mfa.transaction.v1"] }
    }
    #[cfg(all(feature="dev07-isolated-harness", debug_assertions, target_os="linux"))]
    pub(crate) fn authority() -> Self {
        Self { realm: PolicyRealm::Product,lane:DispatchLane::Normal,
        resolver:"dev12.fixture.session.resolve.v1",capability:"dev12.fixture.mfa.demo",
        assurance:"DEV12_SYNTHETIC_NONPRODUCTION",ports:&["dev11.fixture.mfa.transaction.v1"] }
    }
    #[cfg(all(feature="dev07-isolated-harness", debug_assertions, target_os="linux"))]
    pub(crate) fn project_team() -> Self {
        Self { realm: PolicyRealm::Product,lane:DispatchLane::Normal,
        resolver:"dev13.fixture.session.resolve.v1",capability:"dev13.fixture.mfa.demo",
        assurance:"DEV13_SYNTHETIC_NONPRODUCTION",ports:&["dev11.fixture.mfa.transaction.v1"] }
    }
    #[cfg(all(feature="dev07-isolated-harness", debug_assertions, target_os="linux"))]
    pub(crate) fn byob() -> Self {
        Self { realm: PolicyRealm::Product,lane:DispatchLane::Normal,
        resolver:"dev14.fixture.session.resolve.v1",capability:"dev14.fixture.mfa.demo",
        assurance:"DEV14_SYNTHETIC_NONPRODUCTION",ports:&["dev11.fixture.mfa.transaction.v1"] }
    }
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    pub(crate) fn byob_intake()->Self {let mut p=Self::byob();p.realm=PolicyRealm::SecretIntake;p.lane=DispatchLane::SecretIntake;p.capability="dev14.fixture.byob.private-intake";p}
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    pub(crate) fn event_inbox()->Self{Self{realm:PolicyRealm::Product,lane:DispatchLane::Normal,resolver:"dev16.fixture.session.resolve.v1",capability:"dev16.fixture.events.demo",assurance:"DEV16_SYNTHETIC_NONPRODUCTION",ports:&["dev11.fixture.mfa.transaction.v1"]}}
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    pub(crate) fn effect_outbox()->Self{Self{realm:PolicyRealm::Product,lane:DispatchLane::Normal,resolver:"dev17.fixture.session.resolve.v1",capability:"dev17.fixture.effects.demo",assurance:"DEV17_SYNTHETIC_NONPRODUCTION",ports:&["dev11.fixture.mfa.transaction.v1"]}}
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    pub(crate) fn rules()->Self{Self{realm:PolicyRealm::Product,lane:DispatchLane::Normal,resolver:"dev18.fixture.session.resolve.v1",capability:"dev18.fixture.rules.demo",assurance:"DEV18_SYNTHETIC_NONPRODUCTION",ports:&["dev11.fixture.mfa.transaction.v1"]}}
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    pub(crate) fn automation()->Self{Self{realm:PolicyRealm::Product,lane:DispatchLane::Normal,resolver:"dev19.fixture.session.resolve.v1",capability:"dev19.fixture.automation.demo",assurance:"DEV19_SYNTHETIC_NONPRODUCTION",ports:&["dev11.fixture.mfa.transaction.v1"]}}
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    pub(crate) fn support()->Self{Self{realm:PolicyRealm::Product,lane:DispatchLane::Normal,resolver:"dev20.fixture.session.resolve.v1",capability:"dev20.fixture.support.demo",assurance:"DEV20_SYNTHETIC_NONPRODUCTION",ports:&["dev11.fixture.mfa.transaction.v1"]}}
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    pub(crate) fn privacy()->Self{Self{realm:PolicyRealm::Product,lane:DispatchLane::Normal,resolver:"dev22.fixture.session.resolve.v1",capability:"dev22.fixture.privacy.demo",assurance:"DEV22_SYNTHETIC_NONPRODUCTION",ports:&["dev11.fixture.mfa.transaction.v1"]}}
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    pub(crate) fn op_auth()->Self{Self{realm:PolicyRealm::OpAuth,lane:DispatchLane::OpAuth,resolver:"dev21.fixture.op.auth.resolve.v1",capability:"dev21.fixture.op.auth",assurance:"DEV21_SYNTHETIC_OP_AUTH",ports:&["dev11.fixture.mfa.transaction.v1"]}}
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    pub(crate) fn op_case()->Self{Self{realm:PolicyRealm::OpCase,lane:DispatchLane::OpCase,resolver:"dev21.fixture.op.session.resolve.v1",capability:"dev21.fixture.op.case",assurance:"DEV21_SYNTHETIC_OP_CASE",ports:&["dev11.fixture.mfa.transaction.v1"]}}
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    pub(crate) fn op_case_read()->Self{Self{realm:PolicyRealm::OpCase,lane:DispatchLane::OpCaseRead,resolver:"dev21.fixture.op.session.resolve.v1",capability:"dev21.fixture.op.case.read",assurance:"DEV21_SYNTHETIC_OP_CASE_READ",ports:&["dev11.fixture.mfa.transaction.v1"]}}
    pub(crate) fn fixture_read() -> Self {
        Self::new(
            PolicyRealm::Product,
            DispatchLane::Normal,
            "dev09.fixture.scope.resolve.v1",
            "dev09.fixture.read",
            "FIXTURE_CURRENT",
            &["dev09.fixture.read.v1"],
        )
        .expect("fixed read policy")
    }
    pub(crate) fn fixture_mutation() -> Self {
        Self::new(
            PolicyRealm::Product,
            DispatchLane::Normal,
            "dev09.fixture.scope.resolve.v1",
            "dev09.fixture.mutation",
            "FIXTURE_CURRENT",
            &["dev08.fixture.transaction.v1"],
        )
        .expect("fixed mutation policy")
    }
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    pub(crate) fn bootstrap_session() -> Self {
        Self {
            realm: PolicyRealm::Bootstrap,
            lane: DispatchLane::Normal,
            resolver: "dev10.fixture.final.resolve.v1",
            capability: "dev10.fixture.bootstrap.consume",
            assurance: "DEV10_FINAL_NONPRODUCTION",
            ports: &["dev10.fixture.session.transaction.v1"],
        }
    }
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    pub(crate) fn application_session() -> Self {
        Self {
            realm: PolicyRealm::Product,
            lane: DispatchLane::Normal,
            resolver: "dev10.fixture.provider.resolve.v1",
            capability: "dev10.fixture.session.establish",
            assurance: "DEV10_PROVIDER_NONPRODUCTION",
            ports: &["dev10.fixture.session.transaction.v1"],
        }
    }
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    pub(crate) fn revoke_session() -> Self {
        Self {
            realm: PolicyRealm::Product,
            lane: DispatchLane::Normal,
            resolver: "dev10.fixture.session.resolve.v1",
            capability: "dev10.fixture.session.revoke",
            assurance: "DEV10_SESSION_NONPRODUCTION",
            ports: &["dev10.fixture.session.transaction.v1"],
        }
    }
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    pub(crate) fn refresh_session() -> Self {
        Self {
            realm: PolicyRealm::Product,
            lane: DispatchLane::Normal,
            resolver: "dev10.fixture.session.resolve.v1",
            capability: "dev10.fixture.session.refresh",
            assurance: "DEV10_REFRESH_NONPRODUCTION",
            ports: &["dev10.fixture.session.transaction.v1"],
        }
    }
    pub(crate) fn current_check(&self) -> &str {
        "CURRENT_REQUIRED"
    }
    fn supported_fixture_requirements(&self) -> bool {
        self == &Self::fixture_read() || self == &Self::fixture_mutation()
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
        let mut ports = self.ports.to_vec();
        ports.sort_unstable();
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
        .chain(ports)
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
    CoreOpsFunctionalTenant,
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    Consumed(Arc<super::identity_session::ConsumedRefreshContext>),
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    Application(
        Arc<crate::identity::audience::ServerVerifiedSubject>,
        Arc<crate::identity::audience::TrustedSessionIngress>,
    ),
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    Bootstrap(
        Arc<crate::identity::audience::BoundBootstrapSubject>,
        Arc<crate::identity::audience::TrustedSessionIngress>,
    ),
    Session(Arc<super::identity_session::SessionCurrentContext>),
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    Fixture(Arc<Mutex<FixtureState>>),
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    OpAuth,
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    OpSession(Arc<crate::op_case::session::OpServerContext>),
}
impl PolicySource {
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    pub(crate) fn bootstrap(
        bound: Arc<crate::identity::audience::BoundBootstrapSubject>,
        ingress: Arc<crate::identity::audience::TrustedSessionIngress>,
    ) -> Self {
        Self {
            kind: SourceKind::Bootstrap(bound, ingress),
        }
    }
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    pub(crate) fn application(
        subject: Arc<crate::identity::audience::ServerVerifiedSubject>,
        ingress: Arc<crate::identity::audience::TrustedSessionIngress>,
    ) -> Self {
        Self {
            kind: SourceKind::Application(subject, ingress),
        }
    }
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    pub(crate) fn consumed(context: Arc<super::identity_session::ConsumedRefreshContext>) -> Self {
        Self {
            kind: SourceKind::Consumed(context),
        }
    }
    pub(crate) fn session_shared(
        context: Arc<super::identity_session::SessionCurrentContext>,
    ) -> Self {
        Self {
            kind: SourceKind::Session(context),
        }
    }
    pub(crate) fn session(context: super::identity_session::SessionCurrentContext) -> Self {
        Self {
            kind: SourceKind::Session(Arc::new(context)),
        }
    }
    pub(crate) fn unavailable() -> Self {
        Self {
            kind: SourceKind::Unavailable,
        }
    }
    #[allow(dead_code)]
    pub(crate) fn core_ops_functional_tenant() -> Self {
        Self {
            kind: SourceKind::CoreOpsFunctionalTenant,
        }
    }
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    pub(crate) fn op_auth() -> Self {
        Self {
            kind: SourceKind::OpAuth,
        }
    }
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    pub(crate) fn op_session(
        context: Arc<crate::op_case::session::OpServerContext>,
    ) -> Self {
        Self {
            kind: SourceKind::OpSession(context),
        }
    }
    fn retained(&self) -> Self {
        Self {
            kind: match &self.kind {
                SourceKind::Unavailable => SourceKind::Unavailable,
                SourceKind::CoreOpsFunctionalTenant => SourceKind::CoreOpsFunctionalTenant,
                #[cfg(all(
                    feature = "dev07-isolated-harness",
                    debug_assertions,
                    target_os = "linux"
                ))]
                SourceKind::Consumed(context) => SourceKind::Consumed(Arc::clone(context)),
                #[cfg(all(
                    feature = "dev07-isolated-harness",
                    debug_assertions,
                    target_os = "linux"
                ))]
                SourceKind::Application(subject, ingress) => {
                    SourceKind::Application(Arc::clone(subject), Arc::clone(ingress))
                }
                #[cfg(all(
                    feature = "dev07-isolated-harness",
                    debug_assertions,
                    target_os = "linux"
                ))]
                SourceKind::Bootstrap(bound, ingress) => {
                    SourceKind::Bootstrap(Arc::clone(bound), Arc::clone(ingress))
                }
                SourceKind::Session(context) => SourceKind::Session(Arc::clone(context)),
                #[cfg(all(
                    feature = "dev07-isolated-harness",
                    debug_assertions,
                    target_os = "linux"
                ))]
                SourceKind::Fixture(state) => SourceKind::Fixture(Arc::clone(state)),
                #[cfg(all(
                    feature = "dev07-isolated-harness",
                    debug_assertions,
                    target_os = "linux"
                ))]
                SourceKind::OpAuth => SourceKind::OpAuth,
                #[cfg(all(
                    feature = "dev07-isolated-harness",
                    debug_assertions,
                    target_os = "linux"
                ))]
                SourceKind::OpSession(ctx) => SourceKind::OpSession(Arc::clone(ctx)),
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
    scope: TrustedScope,
}
#[derive(Clone, Eq, PartialEq)]
enum TrustedScope {
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    Session {
        actor: String,
        scope_id: String,
        scope_kind: String,
    },
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    Application,
    TenantA,
    OwnerA,
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    Bootstrap(String),
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    OpAuth,
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    OpCase {
        principal_id: String,
        #[allow(dead_code)]
        session_id: String,
    },
}
impl TrustedServerContext {
    pub(crate) fn actor_id(&self) -> Option<&str> {
        match &self.scope {
            #[cfg(all(
                feature = "dev07-isolated-harness",
                debug_assertions,
                target_os = "linux"
            ))]
            TrustedScope::Bootstrap(actor) => Some(actor),
            #[cfg(all(
                feature = "dev07-isolated-harness",
                debug_assertions,
                target_os = "linux"
            ))]
            TrustedScope::Session { actor, .. } => Some(actor),
            #[cfg(all(
                feature = "dev07-isolated-harness",
                debug_assertions,
                target_os = "linux"
            ))]
            TrustedScope::Application => None,
            #[cfg(all(
                feature = "dev07-isolated-harness",
                debug_assertions,
                target_os = "linux"
            ))]
            TrustedScope::OpAuth => None,
            #[cfg(all(
                feature = "dev07-isolated-harness",
                debug_assertions,
                target_os = "linux"
            ))]
            TrustedScope::OpCase { principal_id, .. } => Some(principal_id),
            _ => Some("fixture-actor-a"),
        }
    }
    pub(crate) fn scope_kind(&self) -> &str {
        match &self.scope {
            TrustedScope::TenantA => "TENANT",
            #[cfg(all(
                feature = "dev07-isolated-harness",
                debug_assertions,
                target_os = "linux"
            ))]
            TrustedScope::Application => "TENANT",
            TrustedScope::OwnerA => "GLOBAL_OWNER",
            #[cfg(all(
                feature = "dev07-isolated-harness",
                debug_assertions,
                target_os = "linux"
            ))]
            TrustedScope::Bootstrap(_) => "GLOBAL_OWNER",
            #[cfg(all(
                feature = "dev07-isolated-harness",
                debug_assertions,
                target_os = "linux"
            ))]
            TrustedScope::Session { scope_kind, .. } => scope_kind,
            #[cfg(all(
                feature = "dev07-isolated-harness",
                debug_assertions,
                target_os = "linux"
            ))]
            TrustedScope::OpAuth => "OP_AUTH",
            #[cfg(all(
                feature = "dev07-isolated-harness",
                debug_assertions,
                target_os = "linux"
            ))]
            TrustedScope::OpCase { .. } => "OP_CASE",
        }
    }
    pub(crate) fn scope_id(&self) -> &str {
        match &self.scope {
            TrustedScope::TenantA => "fixture-tenant-a",
            #[cfg(all(
                feature = "dev07-isolated-harness",
                debug_assertions,
                target_os = "linux"
            ))]
            TrustedScope::Application => "dev10.fixture.tenant.a",
            TrustedScope::OwnerA => "fixture-owner-a",
            #[cfg(all(
                feature = "dev07-isolated-harness",
                debug_assertions,
                target_os = "linux"
            ))]
            TrustedScope::Bootstrap(actor) => actor,
            #[cfg(all(
                feature = "dev07-isolated-harness",
                debug_assertions,
                target_os = "linux"
            ))]
            TrustedScope::Session { scope_id, .. } => scope_id,
            #[cfg(all(
                feature = "dev07-isolated-harness",
                debug_assertions,
                target_os = "linux"
            ))]
            TrustedScope::OpAuth => "dev21.op.auth",
            #[cfg(all(
                feature = "dev07-isolated-harness",
                debug_assertions,
                target_os = "linux"
            ))]
            TrustedScope::OpCase { .. } => "dev21.op.case",
        }
    }
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    pub(crate) fn fixture_scope_actor(
        &self,
    ) -> Option<(
        crate::postgres::idempotency::FixtureScope,
        crate::postgres::idempotency::FixtureActor,
    )> {
        use crate::postgres::idempotency::{FixtureActor, FixtureScope};
        Some((
            match &self.scope {
                TrustedScope::TenantA => FixtureScope::TenantA,
                TrustedScope::OwnerA => FixtureScope::GlobalOwnerA,
                TrustedScope::Bootstrap(_)
                | TrustedScope::Application
                | TrustedScope::Session { .. }
                | TrustedScope::OpAuth
                | TrustedScope::OpCase { .. } => return None,
            },
            FixtureActor::ActorA,
        ))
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

fn fixture_context(
    state: FixtureState,
    spec: &PolicySpec,
    requested_scope: Option<&str>,
) -> Result<TrustedServerContext, PolicyError> {
    let scope = match state {
        FixtureState::GrantedTenantA => TrustedScope::TenantA,
        FixtureState::GrantedOwnerA => TrustedScope::OwnerA,
        FixtureState::Denied => return Err(PolicyError::Denied),
        FixtureState::Revoked => return Err(PolicyError::Revoked),
        FixtureState::Expired => return Err(PolicyError::Expired),
        FixtureState::MissingSource => return Err(PolicyError::AuthorityUnavailable),
        FixtureState::ForeignScope => return Err(PolicyError::ForeignScope),
        FixtureState::OpAttemptingProduct | FixtureState::ProductAttemptingOp => {
            return Err(PolicyError::WrongRealm);
        }
        FixtureState::NotReady => return Err(PolicyError::NotReady),
        FixtureState::CurrentWatermarkUnavailable => {
            return Err(PolicyError::CurrentWatermarkUnavailable);
        }
    };
    if matches!(spec.realm, PolicyRealm::OpAuth | PolicyRealm::OpCase) {
        return Err(PolicyError::WrongRealm);
    }
    if spec.realm != PolicyRealm::Product || spec.lane != DispatchLane::Normal {
        return Err(PolicyError::UnsupportedLane);
    }
    if !spec.supported_fixture_requirements() {
        return Err(PolicyError::Denied);
    }
    let context = TrustedServerContext { scope };
    if requested_scope.is_some_and(|selector| selector != context.scope_id()) {
        return Err(PolicyError::ForeignScope);
    }
    Ok(context)
}
impl PolicySource {
    fn current_context(
        &self,
        spec: &PolicySpec,
        requested_scope: Option<&str>,
    ) -> Result<TrustedServerContext, PolicyError> {
        match &self.kind {
            SourceKind::Unavailable => Err(PolicyError::AuthorityUnavailable),
            SourceKind::CoreOpsFunctionalTenant => {
                fixture_context(FixtureState::GrantedTenantA, spec, requested_scope)
            }
            #[cfg(all(
                feature = "dev07-isolated-harness",
                debug_assertions,
                target_os = "linux"
            ))]
            SourceKind::Consumed(context) => {
                context
                    .require_current()
                    .map_err(|_| PolicyError::SourceUnavailable)?;
                if spec != &PolicySpec::refresh_session() {
                    return Err(PolicyError::WrongRealm);
                }
                if requested_scope.is_some_and(|s| s != context.scope_id()) {
                    return Err(PolicyError::ForeignScope);
                }
                Ok(TrustedServerContext {
                    scope: TrustedScope::Session {
                        actor: context.actor_id().to_owned(),
                        scope_id: context.scope_id().to_owned(),
                        scope_kind: "TENANT".to_owned(),
                    },
                })
            }
            #[cfg(all(
                feature = "dev07-isolated-harness",
                debug_assertions,
                target_os = "linux"
            ))]
            SourceKind::Application(subject, ingress) => {
                let now = chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now());
                subject
                    .ensure_ingress(ingress, now)
                    .map_err(|_| PolicyError::SourceUnavailable)?;
                if spec != &PolicySpec::application_session()
                    || subject.audience().is_bootstrap()
                    || subject.audience().application_binding().is_none()
                    || subject.provenance()
                        != crate::identity::audience::SourceProvenance::IsolatedNonProduction
                {
                    return Err(PolicyError::WrongRealm);
                }
                if requested_scope.is_some_and(|s| s != "dev10.fixture.tenant.a") {
                    return Err(PolicyError::ForeignScope);
                }
                // Before actual S1 resolution there IS NO internal actor UID.
                Ok(TrustedServerContext {
                    scope: TrustedScope::Application,
                })
            }
            #[cfg(all(
                feature = "dev07-isolated-harness",
                debug_assertions,
                target_os = "linux"
            ))]
            SourceKind::Bootstrap(bound, ingress) => {
                let now = chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now());
                bound
                    .ensure_current(now)
                    .map_err(|_| PolicyError::Revoked)?;
                bound
                    .subject()
                    .ensure_ingress(ingress, now)
                    .map_err(|_| PolicyError::SourceUnavailable)?;
                if spec != &PolicySpec::bootstrap_session()
                    || bound.subject().provenance()
                        != crate::identity::audience::SourceProvenance::IsolatedNonProduction
                {
                    return Err(PolicyError::WrongRealm);
                }
                if requested_scope.is_some_and(|s| s != bound.reserved_identity_id()) {
                    return Err(PolicyError::ForeignScope);
                }
                Ok(TrustedServerContext {
                    scope: TrustedScope::Bootstrap(bound.reserved_identity_id().to_owned()),
                })
            }
            SourceKind::Session(context) => {
                if matches!(spec.realm, PolicyRealm::OpAuth | PolicyRealm::OpCase) {
                    return Err(PolicyError::WrongRealm);
                }
                #[cfg(all(
                    feature = "dev07-isolated-harness",
                    debug_assertions,
                    target_os = "linux"
                ))]
                if spec == &PolicySpec::refresh_session() {
                    context
                        .require_isolated_lifecycle(
                            crate::identity::session::CookiePurpose::Refresh,
                        )
                        .map_err(|_| PolicyError::SourceUnavailable)?;
                    if requested_scope.is_some_and(|s| s != context.scope_id()) {
                        return Err(PolicyError::ForeignScope);
                    }
                    return Ok(TrustedServerContext {
                        scope: TrustedScope::Session {
                            actor: context.actor_id().to_owned(),
                            scope_id: context.scope_id().to_owned(),
                            scope_kind: context.scope_kind().to_owned(),
                        },
                    });
                }
                #[cfg(all(
                    feature = "dev07-isolated-harness",
                    debug_assertions,
                    target_os = "linux"
                ))]
                if spec == &PolicySpec::revoke_session() || spec == &PolicySpec::mfa() || spec == &PolicySpec::authority() || spec == &PolicySpec::project_team() ||spec==&PolicySpec::byob()||spec==&PolicySpec::byob_intake()||spec==&PolicySpec::event_inbox()||spec==&PolicySpec::effect_outbox()||spec==&PolicySpec::rules()||spec==&PolicySpec::automation()||spec==&PolicySpec::support()||spec==&PolicySpec::privacy() {
                    if spec==&PolicySpec::project_team()||spec==&PolicySpec::byob()||spec==&PolicySpec::privacy() {context.require_isolated_project_team()}
                    else if spec==&PolicySpec::authority()||spec==&PolicySpec::byob()||spec==&PolicySpec::byob_intake()||spec==&PolicySpec::event_inbox()||spec==&PolicySpec::effect_outbox()||spec==&PolicySpec::rules()||spec==&PolicySpec::automation()||spec==&PolicySpec::support() {context.require_isolated_authority()}
                    else {context.require_isolated_lifecycle(crate::identity::session::CookiePurpose::Access)}
                        .map_err(|_|PolicyError::SourceUnavailable)?;
                    if requested_scope.is_some_and(|s| s != context.scope_id()) {
                        return Err(PolicyError::ForeignScope);
                    }
                    return Ok(TrustedServerContext {
                        scope: TrustedScope::Session {
                            actor: context.actor_id().to_owned(),
                            scope_id: context.scope_id().to_owned(),
                            scope_kind: context.scope_kind().to_owned(),
                        },
                    });
                }
                context
                    .require_action_authority()
                    .map_err(|_| PolicyError::AuthorityUnavailable)?;
                // There is no positive action-authority constructor in DEV10.
                Err(PolicyError::AuthorityUnavailable)
            }
            #[cfg(all(
                feature = "dev07-isolated-harness",
                debug_assertions,
                target_os = "linux"
            ))]
            SourceKind::Fixture(state) => fixture_context(
                *state.lock().map_err(|_| PolicyError::SourceUnavailable)?,
                spec,
                requested_scope,
            ),
            #[cfg(all(
                feature = "dev07-isolated-harness",
                debug_assertions,
                target_os = "linux"
            ))]
            SourceKind::OpAuth => {
                if spec != &PolicySpec::op_auth() {
                    return Err(PolicyError::WrongRealm);
                }
                if requested_scope.is_some_and(|s| s != "dev21.op.auth") {
                    return Err(PolicyError::ForeignScope);
                }
                Ok(TrustedServerContext {
                    scope: TrustedScope::OpAuth,
                })
            }
            #[cfg(all(
                feature = "dev07-isolated-harness",
                debug_assertions,
                target_os = "linux"
            ))]
            SourceKind::OpSession(ctx) => {
                if spec != &PolicySpec::op_case() && spec != &PolicySpec::op_case_read() {
                    return Err(PolicyError::WrongRealm);
                }
                if requested_scope.is_some_and(|s| s != "dev21.op.case") {
                    return Err(PolicyError::ForeignScope);
                }
                Ok(TrustedServerContext {
                    scope: TrustedScope::OpCase {
                        principal_id: ctx.principal_id().to_owned(),
                        session_id: ctx.session_id().to_owned(),
                    },
                })
            }
        }
    }
}

/// The selected descriptor/input identities are retained; neither is caller JSON.
/// No Clone, serde or exposed constructor; execution consumes this actual admit.
pub(crate) struct PolicyBoundInvocation {
    selected: super::registry::SelectedCommand,
    input_binding: super::execution::InputBinding,
    context: TrustedServerContext,
    source: PolicySource,
}
impl PolicyBoundInvocation {
    pub(crate) fn selected(&self) -> &super::registry::SelectedCommand {
        &self.selected
    }
    pub(crate) fn context(&self) -> &TrustedServerContext {
        &self.context
    }
    pub(crate) fn revalidate(
        &self,
        input: &super::execution::ValidatedInput,
    ) -> Result<(), PolicyError> {
        if !self.selected.same_registration(input.selected())
            || !self.input_binding.matches(&input.binding())
        {
            return Err(PolicyError::BindingMismatch);
        }
        let current = self
            .source
            .current_context(self.selected.descriptor().policy(), input.requested_scope())?;
        if current.scope != self.context.scope {
            return Err(PolicyError::BindingMismatch);
        }
        Ok(())
    }
}
redacted!(PolicyBoundInvocation);

pub(crate) fn admit(
    selected: &super::registry::SelectedCommand,
    input: &super::execution::ValidatedInput,
    source: &PolicySource,
) -> Result<PolicyBoundInvocation, PolicyError> {
    if !selected.same_registration(input.selected()) {
        return Err(PolicyError::BindingMismatch);
    }
    let context =
        source.current_context(selected.descriptor().policy(), input.requested_scope())?;
    Ok(PolicyBoundInvocation {
        selected: selected.clone(),
        input_binding: input.binding(),
        context,
        source: source.retained(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn normal() -> PolicySpec {
        PolicySpec::fixture_read()
    }
    #[test]
    fn static_spec_cannot_downgrade_realms_or_hide_missing_requirements() {
        assert!(
            PolicySpec::new(
                PolicyRealm::OpAuth,
                DispatchLane::Normal,
                "r",
                "c",
                "a",
                &["p"]
            )
            .is_err()
        );
        assert!(
            PolicySpec::new(
                PolicyRealm::Product,
                DispatchLane::SecretIntake,
                "r",
                "c",
                "a",
                &["p"]
            )
            .is_err()
        );
        assert!(
            PolicySpec::new(
                PolicyRealm::Product,
                DispatchLane::Normal,
                "",
                "c",
                "a",
                &["p"]
            )
            .is_err()
        );
        assert!(
            PolicySpec::new(
                PolicyRealm::Product,
                DispatchLane::Normal,
                "r",
                "c",
                "a",
                &[]
            )
            .is_err()
        );
        assert!(
            PolicySpec::new(
                PolicyRealm::Product,
                DispatchLane::Normal,
                "r",
                "c",
                "a",
                &["p", "p"]
            )
            .is_err()
        );
        assert!(
            PolicySpec::new(
                PolicyRealm::OpCase,
                DispatchLane::OpCaseRead,
                "r",
                "c",
                "a",
                &["p"]
            )
            .is_ok()
        );
    }
    #[test]
    fn production_source_never_uses_descriptor_metadata_as_authority() {
        let source = PolicySource::unavailable();
        assert_eq!(
            source.current_context(&normal(), None).unwrap_err(),
            PolicyError::AuthorityUnavailable
        );
        assert_eq!(
            source
                .current_context(&normal(), Some("fixture-tenant-a"))
                .unwrap_err(),
            PolicyError::AuthorityUnavailable
        );
    }
    #[test]
    fn fixed_server_scope_not_selector_controls_fixture_subject() {
        let tenant = fixture_context(
            FixtureState::GrantedTenantA,
            &normal(),
            Some("fixture-tenant-a"),
        )
        .unwrap();
        assert_eq!(tenant.actor_id(), Some("fixture-actor-a"));
        assert_eq!(tenant.scope_kind(), "TENANT");
        assert_eq!(
            fixture_context(
                FixtureState::GrantedTenantA,
                &normal(),
                Some("fixture-tenant-b")
            )
            .unwrap_err(),
            PolicyError::ForeignScope
        );
        let owner = fixture_context(FixtureState::GrantedOwnerA, &normal(), None).unwrap();
        assert_eq!(owner.scope_kind(), "GLOBAL_OWNER");
        assert_eq!(owner.scope_id(), "fixture-owner-a");
        assert_eq!(
            fixture_context(
                FixtureState::GrantedOwnerA,
                &normal(),
                Some("client-owner-uid")
            )
            .unwrap_err(),
            PolicyError::ForeignScope
        );
    }
    #[test]
    fn finite_denials_and_private_lanes_never_turn_into_product_allow() {
        for (state, error) in [
            (FixtureState::Denied, PolicyError::Denied),
            (FixtureState::Revoked, PolicyError::Revoked),
            (FixtureState::Expired, PolicyError::Expired),
            (
                FixtureState::MissingSource,
                PolicyError::AuthorityUnavailable,
            ),
            (FixtureState::ForeignScope, PolicyError::ForeignScope),
            (FixtureState::OpAttemptingProduct, PolicyError::WrongRealm),
            (FixtureState::ProductAttemptingOp, PolicyError::WrongRealm),
            (FixtureState::NotReady, PolicyError::NotReady),
            (
                FixtureState::CurrentWatermarkUnavailable,
                PolicyError::CurrentWatermarkUnavailable,
            ),
        ] {
            assert_eq!(fixture_context(state, &normal(), None).unwrap_err(), error);
        }
        for (realm, lane, error) in [
            (
                PolicyRealm::OpAuth,
                DispatchLane::OpAuth,
                PolicyError::WrongRealm,
            ),
            (
                PolicyRealm::OpCase,
                DispatchLane::OpCase,
                PolicyError::WrongRealm,
            ),
            (
                PolicyRealm::OpCase,
                DispatchLane::OpCaseRead,
                PolicyError::WrongRealm,
            ),
            (
                PolicyRealm::SecretIntake,
                DispatchLane::SecretIntake,
                PolicyError::UnsupportedLane,
            ),
        ] {
            let spec = PolicySpec::new(realm, lane, "r", "c", "a", &["p"]).unwrap();
            assert_eq!(
                fixture_context(FixtureState::GrantedTenantA, &spec, None).unwrap_err(),
                error
            );
        }
    }
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    #[test]
    fn retained_source_rechecks_current_revocation_instead_of_pinning_grant() {
        use isolated::*;
        let fixture = FixturePolicySource::new(FixturePolicyScenario::GrantedTenantA);
        let retained = fixture.source().retained();
        assert!(retained.current_context(&normal(), None).is_ok());
        fixture.transition(FixturePolicyChange::Revoke).unwrap();
        assert_eq!(
            retained.current_context(&normal(), None).unwrap_err(),
            PolicyError::Revoked
        );
        assert!(fixture.transition(FixturePolicyChange::Expire).is_err());
    }
    #[test]
    fn diagnostics_are_redacted_and_fingerprint_has_no_pointer_identity() {
        let source = PolicySource::unavailable();
        assert!(!format!("{source:?}").contains("actor"));
        let context = fixture_context(FixtureState::GrantedTenantA, &normal(), None).unwrap();
        assert!(!format!("{context:?}").contains("fixture-tenant-a"));
        assert_eq!(
            normal().fingerprint_material(),
            normal().fingerprint_material()
        );
        let other = PolicySpec::new(
            PolicyRealm::Product,
            DispatchLane::Normal,
            "different",
            "fixture.read",
            "FIXTURE_CURRENT",
            &["fixture.read"],
        )
        .unwrap();
        assert_ne!(
            normal().fingerprint_material(),
            other.fingerprint_material()
        );
    }
}

#[cfg(test)]
mod requirement_tests {
    use super::*;
    #[test]
    fn granted_fixture_does_not_authorize_unknown_requirement_tuples() {
        assert!(
            fixture_context(
                FixtureState::GrantedTenantA,
                &PolicySpec::fixture_read(),
                None
            )
            .is_ok()
        );
        assert!(
            fixture_context(
                FixtureState::GrantedTenantA,
                &PolicySpec::fixture_mutation(),
                None
            )
            .is_ok()
        );
        for spec in [
            PolicySpec::new(
                PolicyRealm::Product,
                DispatchLane::Normal,
                "dev09.fixture.scope.resolve.v1",
                "unknown.admin",
                "FIXTURE_CURRENT",
                &["dev09.fixture.read.v1"],
            )
            .unwrap(),
            PolicySpec::new(
                PolicyRealm::Product,
                DispatchLane::Normal,
                "dev09.fixture.scope.resolve.v1",
                "dev09.fixture.read",
                "BYPASS_CURRENT",
                &["dev09.fixture.read.v1"],
            )
            .unwrap(),
            PolicySpec::new(
                PolicyRealm::Product,
                DispatchLane::Normal,
                "dev09.fixture.scope.resolve.v1",
                "dev09.fixture.read",
                "FIXTURE_CURRENT",
                &["raw.sql"],
            )
            .unwrap(),
        ] {
            assert_eq!(
                fixture_context(FixtureState::GrantedTenantA, &spec, None).unwrap_err(),
                PolicyError::Denied
            );
        }
    }
}

#[cfg(test)]
mod binding_tests {
    use super::super::{execution, registry};
    use super::*;
    use std::sync::Arc;
    fn snapshot(generation: &str) -> Arc<registry::RegistrySnapshot> {
        Arc::new(
            registry::RegistryCandidate::build(
                execution::fixture_registrations(true, false).unwrap(),
            )
            .unwrap()
            .into_snapshot(generation.parse().unwrap()),
        )
    }
    fn selected(
        snapshot: &Arc<registry::RegistrySnapshot>,
        child: &str,
    ) -> registry::SelectedCommand {
        snapshot
            .lookup(&registry::CommandKey::new(
                registry::ContractManifest::V2,
                registry::CommandId::parse_selector(child.to_owned()).unwrap(),
                registry::ContractVersion::parse_selector("1").unwrap(),
            ))
            .unwrap()
    }
    const WIRE: &[u8] =
        br#"{"request_id":"r","scope_id":"fixture-tenant-a","input":{"text":"hello"}}"#;
    #[test]
    fn selected_descriptor_and_validated_input_must_share_exact_registration() {
        let first = selected(&snapshot("1"), "dev09.fixture.echo.v1");
        let second = selected(&snapshot("2"), "dev09.fixture.echo.v1");
        let input = execution::validate_input(&second, WIRE).unwrap();
        assert_eq!(
            admit(&first, &input, &PolicySource::unavailable()).unwrap_err(),
            PolicyError::BindingMismatch
        );
        assert_eq!(
            admit(&second, &input, &PolicySource::unavailable()).unwrap_err(),
            PolicyError::AuthorityUnavailable
        );
        assert_eq!(input.observer().calls(), 0);
    }
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    #[test]
    fn sealed_invocation_rejects_redecoded_cross_child_and_generation_inputs() {
        use isolated::*;
        let snapshot = snapshot("1");
        let command = selected(&snapshot, "dev09.fixture.echo.v1");
        let input = execution::validate_input(&command, WIRE).unwrap();
        let source = FixturePolicySource::new(FixturePolicyScenario::GrantedTenantA);
        let invocation = admit(&command, &input, source.source()).unwrap();
        assert!(invocation.revalidate(&input).is_ok());
        let same_bytes_new_identity = execution::validate_input(&command, WIRE).unwrap();
        assert_eq!(
            invocation.revalidate(&same_bytes_new_identity),
            Err(PolicyError::BindingMismatch)
        );
        let extension = selected(&snapshot, "dev09.fixture.extension.v1");
        let other = execution::validate_input(&extension, WIRE).unwrap();
        assert_eq!(
            invocation.revalidate(&other),
            Err(PolicyError::BindingMismatch)
        );
        let next = selected(
            &super::binding_tests::snapshot("2"),
            "dev09.fixture.echo.v1",
        );
        let next_input = execution::validate_input(&next, WIRE).unwrap();
        assert_eq!(
            invocation.revalidate(&next_input),
            Err(PolicyError::BindingMismatch)
        );
        source.transition(FixturePolicyChange::Revoke).unwrap();
        assert_eq!(invocation.revalidate(&input), Err(PolicyError::Revoked));
        assert_eq!(input.observer().calls(), 0);
    }
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    #[test]
    fn validated_foreign_scope_never_overrides_fixed_server_context() {
        use isolated::*;
        let command = selected(&snapshot("1"), "dev09.fixture.echo.v1");
        let input = execution::validate_input(
            &command,
            br#"{"request_id":"r","scope_id":"fixture-tenant-b","input":{"text":"hello"}}"#,
        )
        .unwrap();
        let source = FixturePolicySource::new(FixturePolicyScenario::GrantedTenantA);
        assert_eq!(
            admit(&command, &input, source.source()).unwrap_err(),
            PolicyError::ForeignScope
        );
        assert_eq!(input.observer().calls(), 0);
    }
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    #[test]
    fn unknown_capability_is_rejected_by_registry_before_admission() {
        let child = "dev09.fixture.echo.v1";
        let key = registry::CommandKey::new(
            registry::ContractManifest::V2,
            registry::CommandId::parse_selector(child.to_owned()).unwrap(),
            registry::ContractVersion::parse_selector("1").unwrap(),
        );
        let policy = PolicySpec::new(
            PolicyRealm::Product,
            DispatchLane::Normal,
            "dev09.fixture.scope.resolve.v1",
            "unknown.admin",
            "FIXTURE_CURRENT",
            &["dev09.fixture.read.v1"],
        )
        .unwrap();
        let descriptor = registry::CommandDescriptor::new(
            key.clone(),
            "MOD-06",
            DispatchLane::Normal,
            registry::ExecutionKind::Read,
            policy,
            execution::synthetic_contract(child, "1".parse().unwrap()).unwrap(),
        );
        // Final Registry enforces the exact fixture requirement tuple first.
        // A rejected descriptor cannot become a registration/selection/input or
        // sealed invocation, so admission and the handler are unreachable.
        assert!(matches!(
            descriptor,
            Err(registry::RegistryError::InvalidDescriptor)
        ));
    }
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    #[test]
    fn current_expiry_readiness_and_watermark_changes_revoke_real_invocations() {
        use isolated::*;
        let command = selected(&snapshot("1"), "dev09.fixture.echo.v1");
        for (change, error) in [
            (FixturePolicyChange::Expire, PolicyError::Expired),
            (FixturePolicyChange::MakeNotReady, PolicyError::NotReady),
            (
                FixturePolicyChange::RemoveCurrentWatermark,
                PolicyError::CurrentWatermarkUnavailable,
            ),
        ] {
            let input = execution::validate_input(&command, WIRE).unwrap();
            let source = FixturePolicySource::new(FixturePolicyScenario::GrantedTenantA);
            let invocation = admit(&command, &input, source.source()).unwrap();
            source.transition(change).unwrap();
            assert_eq!(invocation.revalidate(&input), Err(error));
            assert_eq!(input.observer().calls(), 0);
        }
    }
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    #[test]
    fn execution_refuses_revoked_sealed_call_before_actual_callback() {
        use isolated::*;
        let command = selected(&snapshot("1"), "dev09.fixture.echo.v1");
        let input = execution::validate_input(&command, WIRE).unwrap();
        let observer = input.observer();
        let source = FixturePolicySource::new(FixturePolicyScenario::GrantedTenantA);
        let invocation = admit(&command, &input, source.source()).unwrap();
        source.transition(FixturePolicyChange::Revoke).unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let error = runtime
            .block_on(execution::execute(
                invocation,
                input,
                execution::ExecutionPorts::read_only(),
                tokio::time::Instant::now() + std::time::Duration::from_secs(5),
            ))
            .err()
            .expect("fresh policy must deny");
        assert_eq!(error.kind(), execution::ExecutionErrorKind::PolicyDenied);
        assert_eq!(error.commit_status(), None);
        assert_eq!(observer.calls(), 0);
    }
}
