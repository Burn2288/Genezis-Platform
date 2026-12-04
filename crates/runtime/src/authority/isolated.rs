//! Isolated facade over the accepted authenticated Session/Dispatcher/UOW.
use crate::{
    command_dispatch::{
        dispatcher::{DispatchError, DispatchRequest, DispatchResponse},
        mfa::{MfaHarness, PeerSession, SyntheticRoster},
        registry::RegistryError,
    },
    identity::audience::{ServerVerifiedSubject, TrustedSessionIngress},
    postgres::PostgresConnection,
    secret_resolver::SecretResolver,
};
pub const COMMAND: &str = "dev12.fixture.authority.execute.v1";
pub struct AuthorityHarness {
    inner: MfaHarness,
}
impl AuthorityHarness {
    pub fn new(roster: SyntheticRoster) -> Result<Self, RegistryError> {
        Ok(Self {
            inner: MfaHarness::authority(roster)?,
        })
    }
    #[allow(clippy::too_many_arguments)]
    pub async fn dispatch(
        &self,
        request: DispatchRequest,
        subject: ServerVerifiedSubject,
        ingress: TrustedSessionIngress,
        cookie_name: &str,
        cookie_value: &str,
        connection: PostgresConnection,
        resolver: SecretResolver,
        deadline: tokio::time::Instant,
    ) -> Result<DispatchResponse, DispatchError> {
        self.inner
            .dispatch(
                request,
                subject,
                ingress,
                cookie_name,
                cookie_value,
                connection,
                resolver,
                deadline,
            )
            .await
    }
    #[allow(clippy::too_many_arguments)]
    pub async fn dispatch_with_peer(
        &self,
        request: DispatchRequest,
        subject: ServerVerifiedSubject,
        ingress: TrustedSessionIngress,
        cookie_name: &str,
        cookie_value: &str,
        connection: PostgresConnection,
        resolver: SecretResolver,
        peer: Option<PeerSession>,
        deadline: tokio::time::Instant,
    ) -> Result<DispatchResponse, DispatchError> {
        self.inner
            .dispatch_with_peer(
                request,
                subject,
                ingress,
                cookie_name,
                cookie_value,
                connection,
                resolver,
                peer,
                deadline,
            )
            .await
    }
}
