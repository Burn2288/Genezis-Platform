//! Closed JSON request/response dispatch for OP_AUTH, OP_CASE, and OP_CASE_READ lanes.
//! All domain enforcement lives in `identity`, `session`, `jit`, `policy`, `diagnostics`, `redact`.
use super::{
    diagnostics, identity,
    jit::{self, DecideJitInput, OpenCaseInput, RequestJitInput, RevokeJitInput},
    model::{
        MAX_DIAGNOSTIC_ROWS, OpActionBinding, OpChallengePurpose, OpProofAction, OpProofPhase,
        OpRole,
    },
    policy,
    session::{self, OpInitiatorHandle, OpServerContext, OpSessionHandle},
    shared::{AssertionOverrides, build_synthetic_assertion, synthetic_trust_bundle},
    store,
};
use crate::{
    identity::store::IdentityUnitOfWork,
    mfa::{
        shared::{MfaError, MfaResult},
        store::LockedMfa,
    },
};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum AuthRequest {
    OpAuth { command: AuthCommand },
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum AuthCommand {
    SeedTrust {
        tenant_ids: Vec<String>,
        resource_ids: Vec<String>,
        #[serde(default)]
        version: Option<u64>,
        #[serde(default)]
        auth_generation: Option<u64>,
        #[serde(default)]
        issuer_epoch: Option<u64>,
        #[serde(default)]
        provider_key_id: Option<String>,
        #[serde(default)]
        deployment_id: Option<String>,
    },
    LoginBegin {
        roster_id: String,
    },
    LoginComplete {
        challenge_id: String,
        #[serde(default)]
        roster_id: Option<String>,
        #[serde(default)]
        assertion_id: Option<String>,
        #[serde(default)]
        uv: Option<bool>,
        #[serde(default)]
        audience: Option<String>,
        #[serde(default)]
        deployment_id: Option<String>,
        #[serde(default)]
        provider_subject: Option<String>,
        #[serde(default)]
        credential_fingerprint: Option<String>,
        #[serde(default)]
        tamper_nonce: bool,
        #[serde(default)]
        tamper_init_secret: bool,
        #[serde(default)]
        expired_by_secs: Option<i64>,
    },
    SessionRead {},
    SessionRevoke {},
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum CaseRequest {
    OpCase { command: CaseCommand },
}

#[derive(Deserialize)]
#[serde(tag = "target", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum StepUpIntent {
    JitRequest {
        case_id: String,
        requested_duration_seconds: i64,
        expected_version: u64,
    },
    JitDecide {
        case_id: String,
        grant_id: String,
        approve: bool,
        expected_version: u64,
    },
    JitRevoke {
        case_id: String,
        grant_id: String,
        expected_version: u64,
    },
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum CaseCommand {
    StepUpBegin {
        intent: StepUpIntent,
    },
    StepUpComplete {
        challenge_id: String,
        #[serde(default)]
        assertion_id: Option<String>,
        #[serde(default)]
        uv: Option<bool>,
        #[serde(default)]
        audience: Option<String>,
        #[serde(default)]
        deployment_id: Option<String>,
        #[serde(default)]
        provider_subject: Option<String>,
        #[serde(default)]
        credential_fingerprint: Option<String>,
        #[serde(default)]
        tamper_nonce: bool,
        #[serde(default)]
        tamper_init_secret: bool,
        #[serde(default)]
        expired_by_secs: Option<i64>,
    },
    OpenCase {
        input: OpenCaseInput,
    },
    RequestJit {
        input: RequestJitInput,
    },
    DecideJit {
        input: DecideJitInput,
    },
    RevokeJit {
        input: RevokeJitInput,
    },
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum ReadRequest {
    OpCaseRead { command: ReadCommand },
}

fn default_diag_limit() -> usize {
    MAX_DIAGNOSTIC_ROWS
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum ReadCommand {
    JitStatus {
        case_id: String,
        #[serde(default)]
        grant_id: Option<String>,
    },
    DiagnosticsRead {
        case_id: String,
        grant_id: String,
        ticket_id: String,
        #[serde(default)]
        resource_id: Option<String>,
        #[serde(default = "default_diag_limit")]
        limit: usize,
        #[serde(default)]
        cursor: Option<String>,
    },
    HistoryRead {
        case_id: String,
        #[serde(default)]
        grant_id: Option<String>,
    },
}

pub(crate) struct AuthOutcome {
    pub(crate) detail: Value,
    pub(crate) mutated: bool,
    pub(crate) actor_session: String,
    pub(crate) init_delivery: Option<(OpInitiatorHandle, String)>,
    pub(crate) session_delivery: Option<OpSessionHandle>,
}

pub(crate) struct CaseOutcome {
    pub(crate) detail: Value,
    pub(crate) mutated: bool,
    pub(crate) init_delivery: Option<(OpInitiatorHandle, String)>,
}

pub(crate) struct ReadOutcome {
    pub(crate) detail: Value,
    pub(crate) mutated: bool,
}

pub(crate) async fn apply_auth(
    uow: &mut IdentityUnitOfWork,
    locked: &mut LockedMfa,
    mac_key: &[u8],
    init_handle: Option<(OpInitiatorHandle, String)>,
    session_handle: Option<OpSessionHandle>,
    request: AuthRequest,
) -> MfaResult<AuthOutcome> {
    if !locked.matches_uow(uow) {
        return Err(MfaError::Denied);
    }
    let clock = uow
        .db_utc()
        .await
        .map_err(|_| MfaError::StorageUnavailable)?;
    let now = clock.value().timestamp();
    let AuthRequest::OpAuth { command } = request;

    match command {
        AuthCommand::SeedTrust {
            tenant_ids,
            resource_ids,
            version,
            auth_generation,
            issuer_epoch,
            provider_key_id,
            deployment_id,
        } => {
            let (head, roster) = synthetic_trust_bundle(
                locked.state.op_case.trust_head.as_ref(),
                tenant_ids,
                resource_ids,
                version,
                auth_generation,
                issuer_epoch,
                provider_key_id,
                deployment_id,
            );
            let roster_ids: Vec<String> = roster.iter().map(|r| r.roster_id.clone()).collect();
            let head_out = head.clone();
            identity::seed_synthetic_trust(&mut locked.state.op_case, head, roster)?;
            Ok(AuthOutcome {
                detail: json!({
                    "trust_head": head_out,
                    "roster_ids": roster_ids,
                }),
                mutated: true,
                actor_session: "op-auth:seed-trust".to_owned(),
                init_delivery: None,
                session_delivery: None,
            })
        }
        AuthCommand::LoginBegin { roster_id } => {
            let (handle, nonce) =
                session::begin_login(&mut locked.state.op_case, mac_key, &roster_id, now)?;
            let challenge_id = handle.challenge_id.clone();
            Ok(AuthOutcome {
                detail: json!({
                    "challenge_id": challenge_id,
                    "roster_id": roster_id,
                }),
                mutated: true,
                actor_session: "op-auth:login-begin".to_owned(),
                init_delivery: Some((handle, nonce)),
                session_delivery: None,
            })
        }
        AuthCommand::LoginComplete {
            challenge_id,
            roster_id,
            assertion_id,
            uv,
            audience,
            deployment_id,
            provider_subject,
            credential_fingerprint,
            tamper_nonce,
            tamper_init_secret,
            expired_by_secs,
        } => {
            store::validate_id(&challenge_id)?;
            let (mut init, nonce) = init_handle.ok_or(MfaError::Denied)?;
            if init.challenge_id != challenge_id {
                return Err(MfaError::Denied);
            }
            if tamper_init_secret {
                init.init_secret = "f".repeat(64);
            }
            let effective_roster = roster_id.unwrap_or_else(|| {
                locked
                    .state
                    .op_case
                    .challenges
                    .get(&challenge_id)
                    .map(|c| c.roster_id.clone())
                    .unwrap_or_default()
            });
            let assertion = build_synthetic_assertion(
                &locked.state.op_case,
                &effective_roster,
                &challenge_id,
                &nonce,
                OpChallengePurpose::Login,
                now,
                AssertionOverrides {
                    assertion_id,
                    uv,
                    audience,
                    deployment_id,
                    provider_subject,
                    credential_fingerprint,
                    tamper_nonce,
                    expired_by_secs,
                },
            )?;
            let (session_out, principal) = session::establish_session(
                &mut locked.state.op_case,
                mac_key,
                &init,
                &assertion,
                now,
            )?;
            let session_id = session_out.session_id.clone();
            Ok(AuthOutcome {
                detail: json!({
                    "session_id": session_id,
                    "principal_id": principal.id,
                    "roster_id": principal.roster_id,
                    "role": principal.role,
                }),
                mutated: true,
                actor_session: session_id,
                init_delivery: None,
                session_delivery: Some(session_out),
            })
        }
        AuthCommand::SessionRead {} => {
            let handle = session_handle.ok_or(MfaError::Denied)?;
            let ctx = session::authenticate_session(
                &mut locked.state.op_case,
                mac_key,
                &handle,
                now,
                uow.binding(),
            )?;
            Ok(AuthOutcome {
                detail: json!({
                    "active": true,
                    "session_id": ctx.session_id(),
                    "principal_id": ctx.principal_id(),
                    "roster_id": ctx.roster_id(),
                    "role": ctx.role(),
                    "issuer_epoch": ctx.issuer_epoch(),
                    "identity_epoch": ctx.identity_epoch(),
                    "role_epoch": ctx.role_epoch(),
                    "auth_generation": ctx.auth_generation(),
                    "expires_at": ctx.session_expires_at(),
                }),
                mutated: false,
                actor_session: ctx.session_id().to_owned(),
                init_delivery: None,
                session_delivery: None,
            })
        }
        AuthCommand::SessionRevoke {} => {
            let handle = session_handle.ok_or(MfaError::Denied)?;
            let ctx = session::authenticate_session(
                &mut locked.state.op_case,
                mac_key,
                &handle,
                now,
                uow.binding(),
            )?;
            session::revoke_session(&mut locked.state.op_case, &ctx, now)?;
            Ok(AuthOutcome {
                detail: json!({
                    "revoked": true,
                    "session_id": ctx.session_id(),
                    "principal_id": ctx.principal_id(),
                }),
                mutated: true,
                actor_session: ctx.session_id().to_owned(),
                init_delivery: None,
                session_delivery: None,
            })
        }
    }
}

pub(crate) async fn apply_case(
    uow: &mut IdentityUnitOfWork,
    ctx: &OpServerContext,
    locked: &mut LockedMfa,
    mac_key: &[u8],
    init_handle: Option<(OpInitiatorHandle, String)>,
    request: CaseRequest,
) -> MfaResult<CaseOutcome> {
    if !ctx.matches_uow(uow) || !locked.matches_uow(uow) {
        return Err(MfaError::Denied);
    }
    let clock = uow
        .db_utc()
        .await
        .map_err(|_| MfaError::StorageUnavailable)?;
    let now = clock.value().timestamp();
    let CaseRequest::OpCase { command } = request;

    match command {
        CaseCommand::StepUpBegin { intent } => {
            let binding = match intent {
                StepUpIntent::JitRequest {
                    case_id,
                    requested_duration_seconds,
                    expected_version,
                } => {
                    let digest =
                        jit::request_jit_intent_digest(&case_id, requested_duration_seconds)?;
                    OpActionBinding {
                        action: OpProofAction::OpJitRequest,
                        phase: OpProofPhase::JitRequest,
                        case_id: case_id.clone(),
                        target_id: case_id,
                        expected_version,
                        intent_digest: digest,
                    }
                }
                StepUpIntent::JitDecide {
                    case_id,
                    grant_id,
                    approve,
                    expected_version,
                } => {
                    let digest =
                        jit::decide_jit_intent_digest(&grant_id, approve, expected_version)?;
                    OpActionBinding {
                        action: OpProofAction::OpJitDecide,
                        phase: OpProofPhase::JitDecide,
                        case_id,
                        target_id: grant_id,
                        expected_version,
                        intent_digest: digest,
                    }
                }
                StepUpIntent::JitRevoke {
                    case_id,
                    grant_id,
                    expected_version,
                } => {
                    let digest = jit::revoke_jit_intent_digest(&grant_id, expected_version)?;
                    OpActionBinding {
                        action: OpProofAction::OpJitRevoke,
                        phase: OpProofPhase::JitRevoke,
                        case_id,
                        target_id: grant_id,
                        expected_version,
                        intent_digest: digest,
                    }
                }
            };
            let binding_out = binding.clone();
            let (handle, nonce) =
                session::begin_step_up(&mut locked.state.op_case, mac_key, ctx, binding, now)?;
            let challenge_id = handle.challenge_id.clone();
            Ok(CaseOutcome {
                detail: json!({
                    "challenge_id": challenge_id,
                    "action_binding": binding_out,
                }),
                mutated: true,
                init_delivery: Some((handle, nonce)),
            })
        }
        CaseCommand::StepUpComplete {
            challenge_id,
            assertion_id,
            uv,
            audience,
            deployment_id,
            provider_subject,
            credential_fingerprint,
            tamper_nonce,
            tamper_init_secret,
            expired_by_secs,
        } => {
            store::validate_id(&challenge_id)?;
            let (mut init, nonce) = init_handle.ok_or(MfaError::Denied)?;
            if init.challenge_id != challenge_id {
                return Err(MfaError::Denied);
            }
            if tamper_init_secret {
                init.init_secret = "f".repeat(64);
            }
            let assertion = build_synthetic_assertion(
                &locked.state.op_case,
                ctx.roster_id(),
                &challenge_id,
                &nonce,
                OpChallengePurpose::StepUp,
                now,
                AssertionOverrides {
                    assertion_id,
                    uv,
                    audience,
                    deployment_id,
                    provider_subject,
                    credential_fingerprint,
                    tamper_nonce,
                    expired_by_secs,
                },
            )?;
            let proof = session::establish_proof(
                &mut locked.state.op_case,
                mac_key,
                ctx,
                &init,
                &assertion,
                now,
            )?;
            Ok(CaseOutcome {
                detail: json!({
                    "proof_id": proof.id,
                    "expires_at": proof.expires_at,
                    "action_binding": proof.action_binding,
                }),
                mutated: true,
                init_delivery: None,
            })
        }
        CaseCommand::OpenCase { input } => {
            let op_case = jit::open_case(&mut locked.state, ctx, input, now)?;
            Ok(CaseOutcome {
                detail: json!({ "case": op_case }),
                mutated: true,
                init_delivery: None,
            })
        }
        CaseCommand::RequestJit { input } => {
            let (grant, approval, receipt) = jit::request_jit(&mut locked.state, ctx, input, now)?;
            Ok(CaseOutcome {
                detail: json!({
                    "grant": grant,
                    "approval": approval,
                    "receipt": receipt,
                }),
                mutated: true,
                init_delivery: None,
            })
        }
        CaseCommand::DecideJit { input } => {
            let (grant, approval, receipt) = jit::decide_jit(&mut locked.state, ctx, input, now)?;
            Ok(CaseOutcome {
                detail: json!({
                    "grant": grant,
                    "approval": approval,
                    "receipt": receipt,
                }),
                mutated: true,
                init_delivery: None,
            })
        }
        CaseCommand::RevokeJit { input } => {
            let (grant, receipt) = jit::revoke_jit(&mut locked.state, ctx, input, now)?;
            Ok(CaseOutcome {
                detail: json!({
                    "grant": grant,
                    "receipt": receipt,
                }),
                mutated: true,
                init_delivery: None,
            })
        }
    }
}

pub(crate) async fn apply_read(
    uow: &mut IdentityUnitOfWork,
    ctx: &OpServerContext,
    locked: &mut LockedMfa,
    mac_key: &[u8],
    request: ReadRequest,
) -> MfaResult<ReadOutcome> {
    if !ctx.matches_uow(uow) || !locked.matches_uow(uow) {
        return Err(MfaError::Denied);
    }
    let clock = uow
        .db_utc()
        .await
        .map_err(|_| MfaError::StorageUnavailable)?;
    let now = clock.value().timestamp();
    let ReadRequest::OpCaseRead { command } = request;

    match command {
        ReadCommand::JitStatus { case_id, grant_id } => {
            let status =
                policy::read_own_jit_status(&locked.state, ctx, &case_id, grant_id.as_deref(), now)?;
            Ok(ReadOutcome {
                detail: json!({ "status": status }),
                mutated: false,
            })
        }
        ReadCommand::DiagnosticsRead {
            case_id,
            grant_id,
            ticket_id,
            resource_id,
            limit,
            cursor,
        } => {
            let page = diagnostics::read_scoped_diagnostics(
                &mut locked.state,
                mac_key,
                ctx,
                &case_id,
                &grant_id,
                &ticket_id,
                resource_id.as_deref(),
                limit,
                cursor.as_deref(),
                now,
            )?;
            Ok(ReadOutcome {
                detail: json!({ "page": page }),
                mutated: true,
            })
        }
        ReadCommand::HistoryRead { case_id, grant_id } => {
            store::validate_id(&case_id)?;
            if let Some(gid) = &grant_id {
                store::validate_id(gid)?;
            }
            let op_case = locked
                .state
                .op_case
                .cases
                .get(&case_id)
                .ok_or(MfaError::NotFound)?;
            let is_owner = op_case.operator_principal_id == ctx.principal_id();
            let is_assigned_authorizer = ctx.role() == OpRole::Authorizer
                && locked
                    .state
                    .op_case
                    .approvals
                    .values()
                    .any(|a| a.case_id == case_id && a.approver_principal_id == ctx.principal_id());
            if !is_owner && !is_assigned_authorizer {
                return Err(MfaError::NotFound);
            }
            let grants: Vec<_> = locked
                .state
                .op_case
                .grants
                .values()
                .filter(|g| {
                    g.case_id == case_id
                        && grant_id.as_deref().is_none_or(|gid| g.id == gid)
                })
                .collect();
            let approvals: Vec<_> = locked
                .state
                .op_case
                .approvals
                .values()
                .filter(|a| {
                    a.case_id == case_id
                        && grant_id.as_deref().is_none_or(|gid| a.grant_id == gid)
                })
                .collect();
            let history: Vec<_> = locked
                .state
                .op_case
                .history
                .iter()
                .filter(|h| {
                    h.case_id == case_id
                        && grant_id
                            .as_deref()
                            .is_none_or(|gid| h.grant_id.as_deref() == Some(gid))
                })
                .collect();
            let audit: Vec<_> = locked
                .state
                .op_case
                .audit
                .iter()
                .filter(|a| {
                    a.case_id.as_deref() == Some(case_id.as_str())
                        && grant_id
                            .as_deref()
                            .is_none_or(|gid| a.grant_id.as_deref() == Some(gid))
                })
                .collect();
            Ok(ReadOutcome {
                detail: json!({
                    "case": op_case,
                    "grants": grants,
                    "approvals": approvals,
                    "history": history,
                    "audit": audit,
                }),
                mutated: false,
            })
        }
    }
}
