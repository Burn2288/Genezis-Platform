//! Register under postgres::connection for test-only access to a disposable
//! Unix socket. No production connection constructor or actor is added.
use super::PostgresConnection;
use crate::{
    authority::model::{Membership, Role, Status},
    core_ops::{ft_access, ft_projects, management_ops::owner_transfer as transfer, telegram_auth},
    identity::{audience, session, store::IdentityUnitOfWork as Uow},
    mfa::{factors, shared::VerifiedActor, step_up, store},
    project_team::model::{MemberRecord, MemberStatus},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{
    Connection, PgConnection,
    postgres::{PgConnectOptions, PgSslMode},
};
use std::{fs, os::unix::fs::PermissionsExt, path::Path, time::Duration};

async fn db() -> PgConnection {
    let options = PgConnectOptions::new_without_environment()
        .socket(std::env::var_os("ST068_PG_SOCKET").expect("fresh isolated socket"))
        .database("postgres")
        .username("st068")
        .ssl_mode(PgSslMode::Disable);
    PgConnection::connect_with(&options).await.unwrap()
}
async fn begin() -> Uow {
    Uow::begin_core_ops_functional(
        PostgresConnection {
            connection: Some(db().await),
        },
        tokio::time::Instant::now() + Duration::from_secs(15),
    )
    .await
    .unwrap()
}
async fn save(mut u: Uow, locked: store::LockedMfa, sid: &str, key: &str) {
    let (done, _) = store::write_op(&mut u, locked, "synthetic.transfer.setup", key.into(), sid)
        .await
        .unwrap();
    u.commit_mfa(done).await.unwrap();
}
struct Login {
    sid: String,
    hash: String,
    subject: String,
}
impl Login {
    async fn actor(&self, u: &mut Uow, root: &Path, id: &str) -> VerifiedActor {
        let parent = u
            .current_telegram_session(&self.sid, &self.hash)
            .await
            .unwrap();
        let actor = ft_projects::transfer_actor(u, &parent, id, root, "pilot")
            .await
            .unwrap();
        assert_eq!(actor.subject_id(), self.subject);
        assert_eq!(actor.tenant_id(), Some(id));
        actor
    }
}
async fn login(uid: u64) -> Login {
    let mut u = begin().await;
    let locked = store::lock_op(&mut u).await.unwrap();
    let now = u.db_utc().await.unwrap().value();
    let token = "123456:synthetic-transfer-only";
    let raw = telegram_auth::sign_telegram_webapp_init_data_for_test(
        &[
            ("user", &json!({"id":uid}).to_string()),
            ("auth_date", &now.timestamp().to_string()),
            ("query_id", &format!("login-{uid}")),
        ],
        token,
    );
    let source =
        audience::verify_platform_telegram(&raw, token, "42", "https://test.invalid", now).unwrap();
    let identity = u.admit_telegram_identity(&source).await.unwrap();
    let clock = u.db_utc().await.unwrap();
    let plan = session::plan_telegram_establish(
        &u,
        &source,
        &identity,
        &clock,
        &[77; 32],
        "1".parse().unwrap(),
    )
    .unwrap();
    let pending = u
        .stage_telegram_session(&source, &identity, plan)
        .await
        .unwrap();
    let (done, _) = store::write_op(
        &mut u,
        locked,
        "telegram.webapp.establish.v1",
        format!("login-{uid}"),
        &source.subject_id(),
    )
    .await
    .unwrap();
    let delivery = pending.release(&u.commit_mfa(done).await.unwrap()).unwrap();
    Login {
        sid: delivery.session_id,
        hash: format!("{:x}", Sha256::digest(delivery.cookie.as_bytes())),
        subject: delivery.subject_id,
    }
}

fn enroll(
    state: &mut factors::FactorState,
    actor: &VerifiedActor,
    reviewer: &VerifiedActor,
    now: i64,
    credential: &str,
) -> String {
    let binding = |a: &VerifiedActor| {
        factors::ActorBinding::new(
            a.subject_id(),
            a.session_id(),
            a.audience(),
            1,
            factors::EnrollmentPurpose::Standard,
        )
        .unwrap()
    };
    let who = binding(actor);
    let permit = state
        .issue_first(
            &who,
            &binding(reviewer),
            &format!("nomination-{}", who.subject),
            now + 600,
            now,
        )
        .unwrap();
    let challenge = state.begin(&who, &permit, None, now).unwrap();
    state
        .complete(
            &who,
            &challenge.enrollment_id,
            &challenge.challenge,
            credential,
            None,
            now,
        )
        .unwrap()
}

#[tokio::test]
#[ignore = "requires UID 10001, GENEZIS_FT_PROFILE=operator-v1 and fresh ST068_PG_SOCKET (-U st068)"]
async fn three_party_transfer_pg() {
    let root = std::env::temp_dir().join(format!("ft-transfer-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    fs::create_dir(root.join("owner_telegram_user_id")).unwrap();
    for path in [root.clone(), root.join("owner_telegram_user_id")] {
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
    }
    for (file, value) in [
        ("owner_telegram_user_id/1", "42"),
        ("ft_allowlist", "42\n43\n44\n"),
    ] {
        fs::write(root.join(file), value).unwrap();
        fs::set_permissions(root.join(file), fs::Permissions::from_mode(0o600)).unwrap();
    }
    let policy = ft_access::load(&root, "pilot").unwrap().unwrap();
    let mut observer = db().await;
    for migration in [
        include_str!(
            "../../../../docs/development/DEV-10/migrations/001_isolated_identity_session.sql"
        ),
        include_str!("../../../../scripts/release/ft_telegram_application_v1.sql"),
        include_str!("../../../../docs/development/DEV-11/migrations/001_isolated_mfa.sql"),
    ] {
        sqlx::raw_sql(migration)
            .execute(&mut observer)
            .await
            .unwrap();
    }
    let owner = login(42).await;
    let reviewer = login(43).await;
    let target = login(44).await;
    let created=ft_projects::execute(begin().await,&owner.sid,&owner.hash,&root,"pilot",
 br#"{"op":"create","name":"Transfer","expected_version":0,"idempotency_key":"create-transfer"}"#).await.unwrap();
    let id = created["created_project_id"].as_str().unwrap();
    ft_projects::execute(
        begin().await,
        &owner.sid,
        &owner.hash,
        &root,
        "pilot",
        &serde_json::to_vec(&json!({"op":"activate","project_id":id,"expected_version":1}))
            .unwrap(),
    )
    .await
    .unwrap();

    // Fixture boundary: two existing active members. No owner, grant, approval,
    // proof, project session or transfer result is injected.
    let mut u = begin().await;
    let mut locked = store::lock_op(&mut u).await.unwrap();
    let now = u.db_utc().await.unwrap().value().timestamp();
    for person in [&reviewer, &target] {
        let key = format!("member-{}", person.subject);
        let subject = &person.subject;
        locked.state.authority.memberships.insert(
            key.clone(),
            Membership {
                id: key.clone(),
                subject_id: subject.clone(),
                project_id: id.into(),
                role: Role::Member,
                epoch: 1,
                version: 1,
                status: Status::Active,
            },
        );
        locked.state.project_team.members.insert(
            key.clone(),
            MemberRecord {
                id: key,
                subject_id: subject.clone(),
                project_id: id.into(),
                role: Role::Member,
                epoch: 1,
                version: 1,
                status: MemberStatus::Active,
                source_invitation_id: None,
                joined_at: now,
            },
        );
    }
    locked.state.authority.version += 1;
    locked.state.project_team.version += 1;
    save(u, locked, &owner.sid, "members").await;
    for person in [&owner, &reviewer, &target] {
        let mut u = begin().await;
        let parent = u
            .current_telegram_session(&person.sid, &person.hash)
            .await
            .unwrap();
        ft_projects::enter_transfer(u, &parent, id, &root, "pilot")
            .await
            .unwrap();
    }

    let mut u = begin().await;
    let source = owner.actor(&mut u, &root, id).await;
    let judge = reviewer.actor(&mut u, &root, id).await;
    let recipient = target.actor(&mut u, &root, id).await;
    let mut locked = store::lock_op(&mut u).await.unwrap();
    let state = &mut locked.state;
    let now = u.db_utc().await.unwrap().value().timestamp();
    let owner_key = "synthetic-owner-credential";
    let review_key = "synthetic-review-credential";
    let target_key = "synthetic-target-credential";
    let first = enroll(&mut state.factors, &source, &judge, now, owner_key);
    let second = enroll(&mut state.factors, &judge, &source, now, review_key);
    let third = enroll(&mut state.factors, &recipient, &judge, now, target_key);
    let version = state.authority.projects[id].version;
    save(u, locked, &owner.sid, "factors").await;

    let mut selector = target.subject.clone();
    for (person, cmd, key, expected, factor, credential) in [
        (&owner, transfer::STAGE, "stage", version, first, owner_key),
        (&target, transfer::ACCEPT, "accept", 1, third, target_key),
    ] {
        let mut u = begin().await;
        let actor = person.actor(&mut u, &root, id).await;
        let approver = reviewer.actor(&mut u, &root, id).await;
        let mut locked = store::lock_op(&mut u).await.unwrap();
        let state = &mut locked.state;
        assert_eq!(state.authority.projects[id].owner_subject_id, owner.subject);
        let clock = u.db_utc().await.unwrap();
        let now = clock.value();
        let expiry = actor.not_after();
        let intent =
            transfer::intent(state, &actor, &u, &clock, cmd, id, &selector, expected, key).unwrap();
        let step = &mut state.step_up;
        let confirmation = step
            .confirm_action(&actor, intent.clone(), expiry, now)
            .unwrap();
        let challenge = step
            .begin(&actor, &confirmation.id, &intent, expiry, now)
            .unwrap();
        let proof = step
            .issue_proof(
                &actor,
                &intent,
                &state.factors,
                &challenge.id,
                &factor,
                credential,
                expiry,
                now,
            )
            .unwrap();
        let input = if cmd == transfer::STAGE {
            let request = step
                .request_approval(&actor, &approver, &intent, expiry, now)
                .unwrap();
            let decision = step
                .decide_approval(
                    &approver,
                    &step_up::ActorBinding::from_actor(&approver).unwrap(),
                    &state.factors,
                    &request.id,
                    &second,
                    review_key,
                    true,
                    expiry,
                    now,
                )
                .unwrap();
            json!({"recipient_selector":selector,"approval_id":decision.id,"proof_id":proof.id})
        } else {
            json!({"transfer_id":selector,"proof_id":proof.id})
        };
        save(u, locked, actor.session_id(), &format!("proof-{key}")).await;
        let raw = json!({"request_id":format!("request-{key}"),"expected_version":expected,"idempotency_key":key,
 "scope":{"kind":"TENANT","tenant_id":id},"input":input});
        let mut u = begin().await;
        let actor = person.actor(&mut u, &root, id).await;
        let locked = store::lock_op(&mut u).await.unwrap();
        let out = u
            .execute_bound_owner_transfer(
                locked,
                &actor,
                &policy,
                cmd,
                &raw,
                &format!("corr-{key}"),
            )
            .await
            .unwrap();
        let result = &out["result"];
        if cmd == transfer::STAGE {
            assert_eq!(result["state"], "PENDING_ACCEPTANCE");
            selector = result["transfer_id"].as_str().unwrap().into();
        } else {
            assert_eq!(
                result,
                &json!({"transfer_id":selector,"state":"COMPLETED","version":2,"ownership_epoch":2})
            );
        }
    }
    let mut u = begin().await;
    let locked = store::lock_op(&mut u).await.unwrap();
    let state = &locked.state;
    ft_projects::verify_personal(
        state,
        &target.subject,
        id,
        recipient.audience(),
        u.db_utc().await.unwrap().value().timestamp(),
    )
    .unwrap();
    assert_eq!(state.authority.projects[id].ownership_epoch, 2);
    for (person, role) in [
        (&owner, Role::Member),
        (&target, Role::Owner),
        (&reviewer, Role::Member),
    ] {
        assert_eq!(
            state
                .authority
                .membership(id, &person.subject)
                .unwrap()
                .role,
            role
        );
    }
    let nav = serde_json::to_value(&state.ft_projects).unwrap();
    assert!(nav.get("transfer_sessions").is_none() && nav.get("sessions").is_none());
    u.rollback().await.unwrap();
    let events:Vec<String>=sqlx::query_scalar("SELECT operation FROM dev11_mfa.audit WHERE operation LIKE 'OwnerTransfer%' ORDER BY state_version").fetch_all(&mut observer).await.unwrap();
    assert_eq!(
        events,
        ["OwnerTransferStaged.v1", "OwnerTransferCompleted.v1"]
    );
    let revoked:i64=sqlx::query_scalar("SELECT count(*) FROM dev10_identity.session WHERE tenant_id=$1 AND state='REVOKED' AND subject_id IN ('subj-tg-42','subj-tg-44')").bind(id).fetch_one(&mut observer).await.unwrap();
    assert_eq!(revoked, 2);
    fs::remove_dir_all(root).unwrap();
}
