fn valid_link(claim: &str, aggregate: &str, version: i64, digest: &str) -> bool {
    opaque(claim)
        && opaque(aggregate)
        && version > 0
        && digest.len() == 64
        && digest
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn opaque(value: &str) -> bool {
    let n = value.chars().count();
    (1..=128).contains(&n) && !value.contains('\0')
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn audit_link_rejects_invalid_physical_versions_and_digest() {
        let digest = "a".repeat(64);
        assert!(valid_link("claim", "record", 1, &digest));
        assert!(valid_link("claim", "record", i64::MAX, &digest));
        assert!(!valid_link("claim", "record", 0, &digest));
        assert!(!valid_link("claim", "record", -1, &digest));
        assert!(!valid_link("claim", "record", 1, &"A".repeat(64)));
        assert!(!valid_link("claim", "record", 1, &"a".repeat(63)));
        assert!(!valid_link("claim", "record", 1, &"g".repeat(64)));
    }
    #[test]
    fn audit_opaque_ids_count_characters_and_reject_nul() {
        assert!(opaque(&"я".repeat(128)));
        assert!(!opaque(&"я".repeat(129)));
        assert!(!opaque(""));
        assert!(!opaque("claim\0other"));
    }
}
