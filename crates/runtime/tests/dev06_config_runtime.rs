//! S5 DEV06 integration surface. Static checks use the accepted loader.
//! Runtime resolver/snapshot imports are added only after Chief API_SEAMS freeze.
//! Never print configuration or resolved secret bytes, including assertion failures.
use genezis_runtime::config::{self, ConfigErrorCode, Provenance};
use serde_json::Value;
use std::{cell::Cell, io::Read, rc::Rc};

const BASE: &[u8] = include_bytes!("../../../docs/development/DEV-06/fixtures/synthetic.json");
const CORPUS: &str = include_str!("../../../docs/development/DEV-06/fixtures/config_cases.json");

#[test]
fn dev06_a_h_independent_static_corpus() {
    let rows: Value = serde_json::from_str(CORPUS).unwrap();
    for row in rows.as_array().unwrap() {
        let hex = row["input_hex"].as_str().unwrap();
        let bytes: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect();
        let accepted = config::from_bytes(&bytes).is_ok();
        // Only fixed case IDs appear on failure, never input or resolved values.
        assert!(
            accepted == row["expected_static_accept"].as_bool().unwrap(),
            "static case {}",
            row["id"]
        );
    }
}

#[test]
fn dev06_b_all_defaults_have_independent_schema_provenance() {
    let loaded = config::from_bytes(BASE).unwrap();
    let schema: Value = serde_json::from_str(include_str!(
        "../../../docs/d2/v2/schemas/deployment-config.schema.json"
    ))
    .unwrap();
    for (field, rule) in schema["properties"].as_object().unwrap() {
        if rule.get("default").is_some() {
            assert!(
                loaded.provenance(field) == Some(Provenance::Default),
                "default provenance {field}"
            );
        } else if schema["required"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == field)
        {
            assert!(
                loaded.provenance(field) == Some(Provenance::File),
                "file provenance {field}"
            );
        }
    }
    assert!(loaded.ingress_bind() == "127.0.0.1:8080");
    assert!(loaded.health_bind() == "127.0.0.1:8081");
    assert!(!loaded.external_effects_enabled());
    assert!(loaded.audit_required());
    assert!(loaded.operations_profile() == "OPS-DAILY-UTC-1");
    assert!(loaded.retry_seconds() == [1, 5, 30, 120, 600]);
    assert!(loaded.provenance("unknown_private_field").is_none());
}

#[test]
fn dev06_d_reader_consumes_at_most_65537_bytes() {
    struct Counted {
        count: Rc<Cell<usize>>,
    }
    impl Read for Counted {
        fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
            out.fill(b' ');
            self.count.set(self.count.get() + out.len());
            Ok(out.len())
        }
    }
    let count = Rc::new(Cell::new(0));
    let result = config::from_reader(Counted {
        count: count.clone(),
    });
    assert!(matches!(result,Err(e)if e.code==ConfigErrorCode::TooLarge));
    assert!(count.get() == 65537);
}

#[test]
fn dev06_m_static_debug_and_errors_never_retain_private_markers() {
    let loaded = config::from_bytes(BASE).unwrap();
    let debug = format!("{loaded:?}");
    assert!(!debug.contains("file:///"));
    assert!(!debug.contains("/run/genezis-s5"));
    let bytes = br#"{"DEV06_S5_PRIVATE_UNKNOWN_KEY":"DEV06_S5_PRIVATE_VALUE_ALPHA"}"#;
    let error = config::from_bytes(bytes).err().unwrap();
    let diagnostic = format!("{error:?}{error}");
    assert!(
        !diagnostic.contains("DEV06_S5_PRIVATE"),
        "redaction failed; raw diagnostic intentionally suppressed"
    );
}
