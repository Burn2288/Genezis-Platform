use super::*;
use crate::core_ops::access_queue::model::AccessRequestRecord;

#[test]
fn owner_application_review_v5() {
    let mut state = MfaState::default();
    ensure_synthetic_dev27_fixtures(&mut state);
    let now = DEV27_SEED_TS_SECS;
    let ctx = OnboardingContext {
        subject_id: "reviewer",
        provider_subject: "fixture",
        audience_bot_id: "bot",
        session_id: "session",
        session_purpose: "STANDARD",
        session_expires_at_secs: now + 100,
        locale: "ru",
        correlation_id: "test",
        now_secs: now,
        idempotency_key: None,
        expected_version: None,
        security_references: None,
        audit_events: vec![],
    };
    let tenant = "proj-alpha";
    let cid = "comm-alpha";
    let ob = &mut state.onboarding;
    let mut form = ob.get_form_version("form-alpha-v1", 1).unwrap().clone();
    form.version = 5;
    form.state = FormVersionState::Retired;
    let label = resolve_choice_label(&form.choices[0], "ru");
    let answer = SourceAnswer {
        choice_id: form.choices[0].choice_id.clone(),
        other_text: None,
    };
    ob.forms
        .insert(OnboardingState::form_version_key(&form.form_id, 5), form);
    for (id, subject) in [
        ("mine", "reviewer"),
        ("other", "member"),
        ("hidden", "reviewer"),
        ("draft", "reviewer"),
    ] {
        ob.submissions.insert(
            id.into(),
            OnboardingSubmissionRecord {
                submission_id: id.into(),
                tenant_id: tenant.into(),
                community_id: cid.into(),
                subject_id: subject.into(),
                form_id: "form-alpha-v1".into(),
                form_version: 5,
                rules_version: 1,
                entry_generation: 1,
                state: if id == "draft" {
                    SubmissionState::InProgress
                } else {
                    SubmissionState::Submitted
                },
                version: 2,
                answer: Some(answer.clone()),
                accepted_rules: true,
                rules_accepted_at_secs: Some(now),
                initial_space_policy_id: "policy".into(),
                initial_space_policy_revision: 1,
                expiry_reason: None,
                created_at_secs: now,
                last_activity_at_secs: now,
                expires_at_secs: now + 100,
                submitted_at_secs: Some(now),
            },
        );
    }
    ob.ensure_sub_ext_mut("hidden").deletion_status = SubmissionPrivacyStatus::DeletionPending;
    let read = |s: &MfaState, id| project(s, &ctx, tenant, cid, id);
    let list = read(&state, None).unwrap();
    assert_eq!(list["items"].as_array().unwrap().len(), 1);
    assert_eq!(list["items"][0]["id"], "mine");
    assert!(list["items"][0].get("answer").is_none());
    let mine = read(&state, Some("mine")).unwrap();
    assert_eq!(mine["card"]["form_version"], 5);
    assert_eq!(mine["card"]["answer"]["label"], label);
    for id in ["hidden", "other", "draft"] {
        assert!(read(&state, Some(id)).is_err());
    }
    state.access_queue.requests.insert(
        "request".into(),
        AccessRequestRecord {
            id: "request".into(),
            tenant_id: tenant.into(),
            community_id: cid.into(),
            subject_id: "member".into(),
            submission_id: Some("other".into()),
            ..Default::default()
        },
    );
    state
        .access_queue
        .grant_capabilities(tenant, ctx.subject_id, &["access.read"]);
    assert!(
        read(&state, Some("other")).unwrap()["card"]
            .get("answer")
            .is_none()
    );
    grant_capabilities(
        &mut state.onboarding,
        tenant,
        cid,
        ctx.subject_id,
        &[OnboardingCapability::SourceAnswerRead],
    );
    assert!(
        read(&state, Some("other")).unwrap()["card"]
            .get("answer")
            .is_none()
    );
    grant_capabilities(
        &mut state.onboarding,
        tenant,
        cid,
        ctx.subject_id,
        &[OnboardingCapability::SubmissionPrivacyAgent],
    );
    assert_eq!(
        read(&state, Some("other")).unwrap()["card"]["answer"]["label"],
        label
    );
    state
        .access_queue
        .revoke_capability(tenant, ctx.subject_id, "access.read");
    assert!(read(&state, Some("other")).is_err());
}
