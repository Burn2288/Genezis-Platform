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
    ob.attribution_touches.insert("other".into(), AttributionTouchRecord {
        touch_id: "private-touch".into(), submission_id: "other".into(),
        tenant_id: tenant.into(), community_id: cid.into(), subject_id: "member".into(),
        observed_invite: Some("private-link".into()), campaign_id: Some("private-campaign".into()),
        campaign_revision: Some(1), observed_synthetic: false, observed_at_secs: Some(now),
        self_report: Some(answer), self_reported_at_secs: Some(now), created_at_secs: now,
    });
    // A new edition can reuse the same choice ID with a different label and order.
    let mut published = ob.get_form_version("form-alpha-v1", 5).unwrap().clone();
    published.version = 6;
    published.state = FormVersionState::Published;
    published.choices[0].label = "Новый канал".into();
    published.choices[0].label_i18n = Some(LocalizedText {
        ru: "Новый канал".into(), en: Some("New channel".into()),
    });
    published.choices.swap(0, 1);
    ob.forms.insert(OnboardingState::form_version_key(&published.form_id, 6), published);
    ob.communities.get_mut(cid).unwrap().current_form_version = Some(6);
    let read = |s: &MfaState, id| project(s, &ctx, tenant, cid, id);
    let list = read(&state, None).unwrap();
    assert_eq!(list["items"].as_array().unwrap().len(), 1);
    assert_eq!(list["items"][0]["id"], "mine");
    assert!(list["items"][0].get("answer").is_none());
    let mine = read(&state, Some("mine")).unwrap();
    assert!(list["items"][0].get("acquisition").is_none());
    assert_eq!(mine["card"]["acquisition"], json!({
        "category":null, "invite":false, "campaign":false, "reported":false
    }));
    assert_eq!(mine["card"]["form_version"], 5);
    assert_eq!(mine["card"]["answer"]["label"], label);
    let english = OnboardingContext { locale: "en", security_references: None, audit_events: vec![], ..ctx };
    let old = project(&state, &english, tenant, cid, Some("mine")).unwrap();
    assert_eq!(old["card"]["answer"]["label"], "Telegram Channel");
    let mut ambiguous = state.clone();
    let frozen = ambiguous.onboarding.get_form_version_mut("form-alpha-v1", 5).unwrap();
    let mut duplicate = frozen.choices[0].clone();
    duplicate.label_i18n = None;
    duplicate.label = "Conflicting label".into();
    frozen.choices.push(duplicate);
    assert!(read(&ambiguous, Some("mine")).unwrap()["card"].get("answer").is_none());
    ambiguous.onboarding.forms.remove(&OnboardingState::form_version_key("form-alpha-v1", 5));
    assert!(read(&ambiguous, Some("mine")).unwrap()["card"].get("answer").is_none());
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
    assert!(read(&state, Some("other")).unwrap()["card"].get("acquisition").is_none());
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
    let detail = read(&state, Some("other")).unwrap();
    assert!(!detail.to_string().contains("private-"));
    assert_eq!(detail["card"]["acquisition"], json!({
        "category":null, "invite":true, "campaign":true, "reported":true
    }));
    state.onboarding.attribution_touches.get_mut("other").unwrap().observed_synthetic = true;
    assert_eq!(read(&state, Some("other")).unwrap()["card"]["acquisition"]["invite"], false);
    state.onboarding.attribution_touches.get_mut("other").unwrap().subject_id = "wrong".into();
    assert_eq!(read(&state, Some("other")).unwrap()["card"]["acquisition"], mine["card"]["acquisition"]);
    state
        .access_queue
        .revoke_capability(tenant, ctx.subject_id, "access.read");
    assert!(read(&state, Some("other")).is_err());
}

#[test]
fn linked_application_decisions() {
    use crate::core_ops::access_queue::{
        AccessContext, decide::handle_request_decide, queue::enqueue_from_onboarding_submission,
    };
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
    let actor = AccessContext {
        subject_id: ctx.subject_id,
        session_id: ctx.session_id,
        session_purpose: ctx.session_purpose,
        session_expires_at_secs: ctx.session_expires_at_secs,
        audience_bot_id: ctx.audience_bot_id,
        locale: ctx.locale,
        correlation_id: ctx.correlation_id,
        now_secs: now,
        idempotency_key: None,
        expected_version: None,
        security_references: None,
    };
    for (decision, expected) in [("APPROVE", "APPROVED"), ("DECLINE", "DECLINED")] {
        let mut state = MfaState::default();
        ensure_synthetic_dev27_fixtures(&mut state);
        let tenant = "proj-alpha";
        let cid = "comm-alpha";
        let sub = OnboardingSubmissionRecord {
            submission_id: "sent".into(),
            tenant_id: tenant.into(),
            community_id: cid.into(),
            subject_id: "member".into(),
            form_id: "form-alpha-v1".into(),
            form_version: 5,
            rules_version: 1,
            entry_generation: 1,
            state: SubmissionState::Submitted,
            version: 7,
            answer: None,
            accepted_rules: true,
            rules_accepted_at_secs: Some(now),
            initial_space_policy_id: "policy".into(),
            initial_space_policy_revision: 1,
            expiry_reason: None,
            created_at_secs: now,
            last_activity_at_secs: now,
            expires_at_secs: now + 500,
            submitted_at_secs: Some(now),
        };
        state.onboarding.submissions.insert("sent".into(), sub);
        let id = enqueue_from_onboarding_submission(
            &mut state.access_queue,
            &state.onboarding,
            &state.entry,
            "member",
            &json!({"input":{"submission_id":"sent"}}),
            &json!({"result":{"submission_id":"sent"}}),
            now,
        )
        .unwrap();
        let read = |s: &MfaState| {
            project(s, &ctx, tenant, cid, Some("sent")).unwrap()["card"]["decision"].clone()
        };
        state
            .access_queue
            .grant_capabilities(tenant, "reviewer", &["access.read"]);
        assert_eq!(read(&state)["can_decide"], false);
        let decide = |s: &mut MfaState, reason: &str, idem: &str| {
            handle_request_decide(
                &s.authority,
                &mut s.onboarding,
                &mut s.entry,
                &mut s.access_queue,
                &actor,
                &json!({"scope":{"kind":"TENANT","tenant_id":tenant},
            "request_id":"test","expected_version":1,"idempotency_key":idem,
            "input":{"request_id":id,"decision":decision,"reason":reason}}),
            )
        };
        assert!(decide(&mut state, "reason", "denied").is_err());
        state
            .access_queue
            .grant_capabilities(tenant, "reviewer", &["request.decide"]);
        assert_eq!(
            join_status(&state, "member", now, "sent").unwrap()["state"],
            "PENDING"
        );
        assert!(join_status(&state, "reviewer", now, "sent").is_none());
        let before = read(&state);
        assert_eq!(before["request_id"], id);
        assert_eq!(before["version"], 1);
        assert_eq!(before["can_decide"], true);
        if decision == "DECLINE" {
            assert!(decide(&mut state, "  ", "empty").is_err());
        }
        decide(&mut state, "  reason  ", "apply").unwrap();
        assert!(decide(&mut state, "reason", "stale").is_err());
        let restored: MfaState =
            serde_json::from_slice(&serde_json::to_vec(&state).unwrap()).unwrap();
        let status = join_status(&restored, "member", now, "sent").unwrap();
        assert_eq!(status["state"], expected);
        assert_eq!(status["operation"], "QUEUED");
        assert_ne!(status["observation"], "PRESENT");
        assert_eq!(
            status["reason"].as_str(),
            (expected == "DECLINED").then_some("reason")
        );
        assert_eq!(status.as_object().unwrap().len(), 4);
        state
            .access_queue
            .requests
            .get_mut(&id)
            .unwrap()
            .submission_id = Some("previous".into());
        assert!(join_status(&state, "member", now, "sent").is_none());
        state
            .access_queue
            .requests
            .get_mut(&id)
            .unwrap()
            .submission_id = Some("sent".into());
        state
            .access_queue
            .revoke_capability(tenant, "member", "access.self");
        assert!(join_status(&state, "member", now, "sent").is_none());
        let after = read(&restored);
        assert_eq!(after["state"], expected);
        assert_eq!(after["can_decide"], false);
        assert_eq!(after["history"].as_array().unwrap().len(), 1);
        assert_eq!(after["history"][0]["reason"], "reason");
    }
}
