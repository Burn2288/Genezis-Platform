use super::*;
fn known() -> Vec<KnownStep<'static>> {
    vec![KnownStep {
        sequence: 1,
        checksum: "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        transactional: true,
        sql: b"",
    }]
}
fn row(status: &str) -> LedgerRow {
    LedgerRow {
        version: 1,
        checksum: known()[0].checksum.into(),
        release_id: "synthetic-release".into(),
        started: Some(10),
        finished: if status == "APPLIED" { Some(20) } else { None },
        status: status.into(),
    }
}
#[test]
fn empty_never_serves_and_range_boundaries_are_inclusive() {
    let x = evaluate(vec![], &known(), 30, false, |_| true).unwrap();
    assert_eq!(x.current_version(), 0);
    assert_eq!(
        x.require_serve_compatible(),
        Err(MigrationError::IncompatibleSchema)
    );
    let x = evaluate(vec![row("APPLIED")], &known(), 30, false, |v| v == 1).unwrap();
    assert_eq!(x.current_version(), 1);
    assert!(x.require_serve_compatible().is_ok());
    let x = evaluate(vec![row("APPLIED")], &known(), 30, false, |_| false).unwrap();
    assert_eq!(
        x.require_serve_compatible(),
        Err(MigrationError::IncompatibleSchema)
    );
}
#[test]
fn invalid_rows_never_make_a_prefix() {
    assert!(matches!(
        evaluate(
            vec![row("APPLIED"), row("APPLIED")],
            &known(),
            30,
            false,
            |_| true
        ),
        Err(MigrationError::InvalidLedger)
    ));
    let mut r = row("APPLIED");
    r.version = 2;
    assert!(matches!(
        evaluate(vec![r], &known(), 30, false, |_| true),
        Err(MigrationError::SequenceGap)
    ));
    let mut r = row("APPLIED");
    r.checksum = "a".repeat(64);
    assert!(matches!(
        evaluate(vec![r], &known(), 30, false, |_| true),
        Err(MigrationError::ChecksumDrift)
    ));
    assert!(matches!(
        evaluate(vec![row("APPLIED")], &[], 30, false, |_| true),
        Err(MigrationError::MissingTrustedHistory)
    ));
    for r in [
        LedgerRow {
            version: 0,
            ..row("APPLIED")
        },
        LedgerRow {
            status: "OTHER".into(),
            ..row("APPLIED")
        },
    ] {
        assert!(matches!(
            evaluate(vec![r], &known(), 30, false, |_| true),
            Err(MigrationError::InvalidLedger)
        ));
    }
}
#[test]
fn progress_is_closed_and_missing_live_lock_is_stale_not_an_age_guess() {
    let x = evaluate(vec![row("IN_PROGRESS")], &known(), 30, true, |_| true).unwrap();
    assert_eq!(x.state(), MigrationState::InProgress);
    assert_eq!(
        x.require_serve_compatible(),
        Err(MigrationError::InProgress)
    );
    let x = evaluate(vec![row("IN_PROGRESS")], &known(), 30, false, |_| true).unwrap();
    assert_eq!(x.state(), MigrationState::StaleNeedsInspection);
    assert_eq!(
        x.require_serve_compatible(),
        Err(MigrationError::StaleNeedsInspection)
    );
}
#[test]
fn contradictory_or_nonfinite_timestamps_are_rejected() {
    for r in [
        LedgerRow {
            started: None,
            ..row("APPLIED")
        },
        LedgerRow {
            finished: None,
            ..row("APPLIED")
        },
        LedgerRow {
            finished: Some(9),
            ..row("APPLIED")
        },
        LedgerRow {
            finished: Some(31),
            ..row("APPLIED")
        },
        LedgerRow {
            finished: Some(20),
            ..row("IN_PROGRESS")
        },
    ] {
        assert!(matches!(
            evaluate(vec![r], &known(), 30, false, |_| true),
            Err(MigrationError::InvalidTimestamp)
        ));
    }
}
#[test]
fn advisory_namespace_is_deployment_scoped_and_unambiguous() {
    assert_ne!(lock_key("ab"), lock_key("a"));
    assert_eq!(lock_key("opaque Δ"), lock_key("opaque Δ"));
    assert_ne!(lock_key("A"), lock_key("a"));
}
#[test]
fn fixture_grammar_handles_comments_but_never_transaction_escape() {
    assert!(fixture_sql(b"/* outer /* nested */ done */ CREATE TABLE public.dev07_fixture_one (id BIGINT PRIMARY KEY, value TEXT NOT NULL); -- tail\nCREATE TABLE dev07_fixture_two (active BOOLEAN);").is_ok());
    for sql in [
        b"COMMIT;".as_slice(),
        b"CREATE TABLE dev07_fixture_x(id BIGINT); COMMIT;",
        b"BEGIN;",
        b"ROLLBACK TO SAVEPOINT x;",
        b"PREPARE TRANSACTION 'x';",
    ] {
        assert_eq!(fixture_sql(sql), Err(MigrationError::TransactionControl));
    }
    for sql in [
        b"DO $$ BEGIN COMMIT; END $$;".as_slice(),
        b"CALL anything();",
        b"COPY dev07_fixture_x FROM STDIN;",
        b"SET ROLE x;",
        b"CREATE TABLE schema_migrations(id BIGINT);",
        b"CREATE TABLE dev07_fixture_x(id TEXT DEFAULT 'COMMIT');",
        b"CREATE TABLE dev07_fixture_x(\"commit\" BIGINT);",
        b"CREATE INDEX CONCURRENTLY x ON y(z);",
        b"CREATE TABLE dev07_fixture_x(id BIGINT); /* unterminated",
        b"DO $tag$ COMMIT $other$;",
    ] {
        assert!(fixture_sql(sql).is_err());
    }
}
#[test]
fn lexer_dollar_and_quoted_contents_are_not_executable_tokens() {
    assert_eq!(
        lex("$body$COMMIT; /* content */$body$").unwrap(),
        vec![Token::Literal]
    );
    assert_eq!(
        lex("'a''COMMIT' \"COMMIT\"").unwrap(),
        vec![Token::Literal, Token::Quoted]
    );
    assert!(lex("/*x/*y*/").is_err());
    assert!(lex("'unterminated").is_err());
}
#[test]
fn untrusted_sql_bytes_and_nontransactional_inventory_fail_closed() {
    let k = vec![KnownStep {
        transactional: false,
        ..known().remove(0)
    }];
    assert!(matches!(
        evaluate(vec![], &k, 30, false, |_| true),
        Err(MigrationError::NonTransactional)
    ));
    let k = vec![KnownStep {
        sql: b"changed",
        ..known().remove(0)
    }];
    assert!(matches!(
        evaluate(vec![], &k, 30, false, |_| true),
        Err(MigrationError::ChecksumDrift)
    ));
}
#[test]
fn uncommitted_progress_is_visible_through_live_lock_not_only_ledger_rows() {
    let x = evaluate(vec![row("APPLIED")], &known(), 30, true, |_| true).unwrap();
    assert_eq!(x.state(), MigrationState::InProgress);
    assert_eq!(
        x.require_serve_compatible(),
        Err(MigrationError::InProgress)
    );
}
#[test]
fn full_history_is_not_permission_to_execute_outside_signed_plan_suffix() {
    assert_eq!(
        next_plan_sequence(0, 1, 3),
        Err(MigrationError::SequenceGap)
    );
    assert_eq!(
        next_plan_sequence(4, 1, 3),
        Err(MigrationError::MissingTrustedHistory)
    );
    assert_eq!(next_plan_sequence(1, 1, 3), Ok(Some(2)));
    assert_eq!(next_plan_sequence(2, 1, 3), Ok(Some(3)));
    assert_eq!(next_plan_sequence(3, 1, 3), Ok(None));
}
