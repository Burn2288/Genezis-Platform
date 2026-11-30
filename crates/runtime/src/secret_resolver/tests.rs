use super::*;
#[test]
fn exact_raw_reference_grammar_and_unbounded_decimal_version() {
    for key in ["a".into(), "AZ_09-".into(), "x".repeat(128)] {
        let r = SecretRef::parse(&format!("file:///{key}?version=18446744073709551616")).unwrap();
        assert_eq!(
            r.version(),
            &PositiveInteger::from_str("18446744073709551616").unwrap()
        );
    }
    let huge = "9".repeat(2048);
    assert!(SecretRef::parse(&format!("file:///key?version={huge}")).is_ok());
    for raw in [
        "file:///key?version=0",
        "file:///key?version=01",
        "file:///key?version=1.0",
        "file:///key?version=1e2",
        "file:///key?version=+1",
        "file:///key?version=-1",
        "file:///key?version=١",
        "file:///key?version=1#x",
        "file:///key?version=1&x=2",
        "file:///key?version=1?version=2",
        "file:///key?version=1\n",
        "file:///key?version=",
        "file:////key?version=1",
        "file:///../key?version=1",
        "file:///a/b?version=1",
        "file:///k%65y?version=1",
        "FILE:///key?version=1",
        "file://host/key?version=1",
        "file:///é?version=1",
        "file:///?version=1",
    ] {
        assert_eq!(
            SecretRef::parse(raw).unwrap_err(),
            SecretError::InvalidReference
        );
    }
    assert!(SecretRef::parse(&format!("file:///{}?version=1", "x".repeat(129))).is_err());
}
#[test]
fn diagnostics_never_include_reference_or_value() {
    let reference = SecretRef::parse("file:///synthetic_sensitive_name?version=918273645").unwrap();
    let value = SecretValue("synthetic-sensitive-value".into());
    assert_eq!(format!("{reference:?}"), "SecretRef([REDACTED])");
    assert_eq!(format!("{value:?}"), "SecretValue([REDACTED])");
    assert_eq!(value.expose(|s| s.len()), 25);
    assert_eq!(SecretError::Io.to_string(), "SECRET_UNAVAILABLE:Io");
}
