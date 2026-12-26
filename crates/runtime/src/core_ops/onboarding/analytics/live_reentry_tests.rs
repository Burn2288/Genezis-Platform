#[test]
fn ft_live_reentry_analytics_counts_returns_without_campaign() {
    use super::super::reentry::record_live_transition;
    use super::touches::breakdown;
    use serde_json::json;

    let mut mfa = crate::mfa::MfaState::default();
    super::super::model::ensure_synthetic_dev27_fixtures(&mut mfa);
    let state = &mut mfa.onboarding;
    for (present, at) in [(true, 10), (false, 20), (true, 30)] {
        for i in 0..3 {
            let subject = format!("s{i}");
            let key = format!("event-{at}-{i}");
            assert!(record_live_transition(
                state,
                "proj-alpha",
                "comm-gamma",
                &subject,
                present,
                &key,
                at + i,
            ));
        }
    }

    assert_eq!(
        breakdown(state, &mfa.privacy, "proj-alpha", "comm-gamma", 1, 33, 33),
        json!({"rows":[{"kind":"REENTRY","campaign_id":null,"revision":null,"people":3}],
            "suppressed":false})
    );
    assert_eq!(
        breakdown(state, &mfa.privacy, "proj-alpha", "comm-gamma", 30, 32, 33),
        json!({"rows":[],"suppressed":true})
    );
}
