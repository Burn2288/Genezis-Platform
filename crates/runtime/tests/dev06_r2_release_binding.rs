//! A2-01 external acceptance entry. Actual installed custody only; no synthetic
//! release port, context/time/root override or direct secret reads in this test.
#![cfg(target_os = "linux")]

use genezis_contracts::{OpaqueId, PositiveInteger};
use genezis_runtime::{
    config,
    config_snapshot::{
        AuthorityPorts, PortState, ReleasePort, SecretPort, SnapshotError, SnapshotManager,
        prepare_startup,
    },
    installed_release_verifier::verify_installed_release,
};
use serde::Deserialize;
use std::path::Path;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Case {
    Matched,
    Mismatch,
    InvalidMatched,
    InvalidMismatch,
    ExpiredMatched,
    ExpiredMismatch,
    ExactWhitespace,
    TrimMismatch,
    UnicodeMismatch,
}
impl Case {
    fn name(self) -> &'static str {
        match self {
            Self::Matched => "matched",
            Self::Mismatch => "mismatch",
            Self::InvalidMatched => "invalid_matched",
            Self::InvalidMismatch => "invalid_mismatch",
            Self::ExpiredMatched => "expired_matched",
            Self::ExpiredMismatch => "expired_mismatch",
            Self::ExactWhitespace => "exact_whitespace",
            Self::TrimMismatch => "trim_mismatch",
            Self::UnicodeMismatch => "unicode_mismatch",
        }
    }
    fn release_valid(self) -> bool {
        !matches!(
            self,
            Self::InvalidMatched
                | Self::InvalidMismatch
                | Self::ExpiredMatched
                | Self::ExpiredMismatch
        )
    }
    fn identity_matches(self) -> bool {
        matches!(
            self,
            Self::Matched | Self::InvalidMatched | Self::ExpiredMatched | Self::ExactWhitespace
        )
    }
    fn prepared(self) -> bool {
        matches!(self, Self::Matched | Self::ExactWhitespace)
    }
}

/// Written by the isolated fixture producer, not a production config/context.
/// IDs are independent expectations from provisioning; never printed.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fixture {
    case: Case,
    protected_deployment_id: String,
    config_deployment_id: String,
    forbidden_markers: Vec<String>,
}

fn assert_redacted(text: &str, fixture: &Fixture) {
    for value in std::iter::once(&fixture.protected_deployment_id)
        .chain(std::iter::once(&fixture.config_deployment_id))
        .chain(fixture.forbidden_markers.iter())
    {
        assert!(!value.is_empty(), "invalid redaction fixture");
        assert!(
            !text.contains(value),
            "A2-01 diagnostics disclosed fixture material"
        );
    }
}

#[test]
#[ignore = "requires real installed context, signed release, read-only isolated volumes and actual UID10001/0600 secrets"]
fn dev06_r2_a201_real_installed_release_deployment_binding() {
    let fixture_bytes = std::fs::read("/inputs/r2-release-binding.json")
        .unwrap_or_else(|_| panic!("A2-01 fixture unavailable"));
    let fixture: Fixture =
        serde_json::from_slice(&fixture_bytes).unwrap_or_else(|_| panic!("A2-01 fixture invalid"));
    assert!(
        !fixture.forbidden_markers.is_empty(),
        "A2-01 redaction fixture missing"
    );
    assert!(
        OpaqueId::try_from(fixture.protected_deployment_id.clone()).is_ok(),
        "A2-01 protected fixture ID invalid"
    );
    assert!(
        OpaqueId::try_from(fixture.config_deployment_id.clone()).is_ok(),
        "A2-01 config fixture ID invalid"
    );
    assert!(
        (fixture.protected_deployment_id == fixture.config_deployment_id)
            == fixture.case.identity_matches(),
        "A2-01 fixture does not exercise requested identity relation"
    );
    match fixture.case {
        Case::ExactWhitespace => {
            assert!(
                fixture.protected_deployment_id.trim() != fixture.protected_deployment_id,
                "A2-01 whitespace control missing"
            );
        }
        Case::TrimMismatch => {
            assert!(
                fixture.protected_deployment_id.trim() == fixture.config_deployment_id,
                "A2-01 trim mismatch fixture missing"
            );
        }
        Case::UnicodeMismatch => {
            assert!(
                fixture.protected_deployment_id.contains('\u{e9}')
                    && fixture.config_deployment_id.contains("e\u{301}"),
                "A2-01 Unicode control missing"
            );
            assert!(
                fixture
                    .protected_deployment_id
                    .replace('\u{e9}', "e\u{301}")
                    == fixture.config_deployment_id,
                "A2-01 Unicode fixture relation missing"
            );
        }
        _ => {}
    }
    let bytes = std::fs::read("/inputs/config.json")
        .unwrap_or_else(|_| panic!("A2-01 config fixture unavailable"));
    let valid_config = config::from_bytes(&bytes)
        .unwrap_or_else(|_| panic!("A2-01 requires independently valid config"));
    assert!(
        valid_config.deployment_id().as_str() == fixture.config_deployment_id,
        "A2-01 loaded ID differs from expected config"
    );
    let authorization = Path::new("/inputs/authorization.json");
    let trust = Path::new("/etc/genezis/release-trust/registry.json");
    // Same production entry used by standalone DEV-05 CLI. This independent
    // control proves mismatch cases do not merely carry an invalid release.
    let standalone = verify_installed_release(authorization, trust);
    assert!(
        standalone.is_ok() == fixture.case.release_valid(),
        "A2-01 standalone release control failed"
    );
    if let Err(error) = &standalone {
        assert_redacted(&format!("{error:?} {error}"), &fixture);
    }
    let release = ReleasePort::Installed {
        authorization,
        release_trust: trust,
    };
    let mut secrets = SecretPort::mounted("1".parse::<PositiveInteger>().unwrap());
    // No fixture code has opened secrets_root or a secret file. The S5 driver
    // checks actual syscall evidence over the entire process, including this call.
    let result = prepare_startup(&bytes, None, &release, &mut secrets);
    if fixture.case.prepared() {
        let prepared = result
            .unwrap_or_else(|_| panic!("A2-01 matching installed release failed preparation"));
        assert!(
            prepared.snapshot().config().deployment_id().as_str() == fixture.config_deployment_id,
            "A2-01 prepared ID changed"
        );
        assert!(prepared.remaining_ports().len() == 8);
        assert!(
            prepared
                .remaining_ports()
                .iter()
                .all(|(_, state)| *state == PortState::Unavailable)
        );
        assert!(
            matches!(
                prepared.complete_startup(),
                Err(SnapshotError::DependencyUnavailable)
            ),
            "A2-01 invented READY"
        );
        let debug = format!("{:?}", prepared.snapshot());
        assert_redacted(&debug, &fixture);
        assert!(
            debug == "ConfigSnapshot([redacted])",
            "A2-01 snapshot diagnostic not closed"
        );
        let manager = SnapshotManager::new();
        assert!(
            matches!(
                manager.activate_initial(prepared, &AuthorityPorts::unavailable()),
                Err(SnapshotError::AuthorityUnavailable)
            ),
            "A2-01 invented activation authority"
        );
        assert!(
            matches!(manager.load(), Err(SnapshotError::SnapshotUnavailable)),
            "A2-01 published unauthorised snapshot"
        );
    } else {
        let error = match result {
            Err(error) => error,
            Ok(_) => panic!("A2-01 unbound or invalid release reached secret preparation"),
        };
        assert!(
            error == SnapshotError::ReleaseInvalid,
            "A2-01 failure did not occur at release stage"
        );
        assert!(
            error.to_string() == "RELEASE_INVALID",
            "A2-01 unsafe release diagnostic"
        );
        assert_redacted(&format!("{error:?} {error}"), &fixture);
        assert!(matches!(
            SnapshotManager::new().load(),
            Err(SnapshotError::SnapshotUnavailable)
        ));
    }
    println!(
        "{}",
        serde_json::json!({"case": fixture.case.name(), "config_valid": true,
        "standalone_release_valid": fixture.case.release_valid(), "prepared": fixture.case.prepared(), "ready": false})
    );
}
