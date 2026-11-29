use genezis_contracts::{OpaqueId, OpaqueIdError};

#[test]
fn construction_and_deserialization_enforce_both_length_boundaries() {
    for (text, expected) in [
        (String::new(), Err(OpaqueIdError::Empty)),
        ("a".to_owned(), Ok(())),
        ("a".repeat(128), Ok(())),
        ("a".repeat(129), Err(OpaqueIdError::TooLong)),
    ] {
        let constructed = OpaqueId::try_from(text.clone());
        assert_eq!(
            constructed.as_ref().map(|_| ()).map_err(|error| *error),
            expected
        );
        let json = serde_json::to_string(&text).unwrap();
        let deserialized = serde_json::from_str::<OpaqueId>(&json);
        assert_eq!(deserialized.is_ok(), expected.is_ok());
        if let Ok(id) = deserialized {
            assert_eq!(id.as_str(), text);
        }
    }
}

#[test]
fn length_counts_unicode_scalars_instead_of_bytes_or_graphemes() {
    for text in ["я".repeat(128), "🦀".repeat(128), "e\u{301}".repeat(64)] {
        assert_eq!(text.chars().count(), 128);
        let json = serde_json::to_string(&text).unwrap();
        assert_eq!(
            serde_json::from_str::<OpaqueId>(&json).unwrap().as_str(),
            text
        );
    }
    for text in ["🦀".repeat(129), "e\u{301}".repeat(65)] {
        assert_eq!(
            OpaqueId::try_from(text.clone()),
            Err(OpaqueIdError::TooLong)
        );
        assert!(serde_json::from_value::<OpaqueId>(serde_json::json!(text)).is_err());
    }
}

#[test]
fn round_trip_preserves_whitespace_controls_and_normalization() {
    // These are valid strings under OpaqueId; it has no pattern or trim rule.
    for text in [" ", "  alpha  ", "a\n\0b", "é", "e\u{301}"] {
        let id = OpaqueId::try_from(text.to_owned()).unwrap();
        let json = serde_json::to_string(&id).unwrap();
        assert_eq!(json, serde_json::to_string(text).unwrap());
        let decoded: OpaqueId = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, id);
        assert_eq!(decoded.into_string(), text);
    }
}

#[test]
fn json_non_strings_and_unpaired_surrogates_cannot_construct_an_id() {
    for json in ["null", "true", "1", "1.5", "[]", "{}", r#""\ud800""#] {
        assert!(serde_json::from_str::<OpaqueId>(json).is_err(), "{json}");
    }
}

#[test]
fn validation_errors_do_not_echo_the_rejected_string() {
    let rejected = "synthetic-rejected-value".repeat(10);
    let json = serde_json::to_string(&rejected).unwrap();
    let error = serde_json::from_str::<OpaqueId>(&json).unwrap_err();
    assert!(!error.to_string().contains("synthetic-rejected-value"));
    assert_eq!(
        OpaqueIdError::Empty.to_string(),
        "opaque ID must not be empty"
    );
}
