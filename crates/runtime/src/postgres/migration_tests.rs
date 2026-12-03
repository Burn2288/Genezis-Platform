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

#[test]
fn applied_effects_preserve_exact_types_order_and_effective_constraints() {
    let sql = b"CREATE TABLE public.dev07_fixture_shape (id BIGINT PRIMARY KEY, n INTEGER NOT NULL, label TEXT, enabled BOOLEAN);";
    let tables = supported_effects(sql).unwrap();
    assert_eq!(tables.len(), 1);
    let table = &tables[0];
    assert_eq!(table.schema(), "public");
    assert_eq!(table.name(), "dev07_fixture_shape");
    let columns = table.columns();
    assert_eq!(
        columns.iter().map(|c| c.name()).collect::<Vec<_>>(),
        vec!["id", "n", "label", "enabled"]
    );
    assert_eq!(
        columns.iter().map(|c| c.column_type()).collect::<Vec<_>>(),
        vec![
            AppliedColumnType::BigInt,
            AppliedColumnType::Integer,
            AppliedColumnType::Text,
            AppliedColumnType::Boolean
        ]
    );
    assert_eq!(
        columns.iter().map(|c| c.not_null()).collect::<Vec<_>>(),
        vec![true, true, false, false]
    );
    assert_eq!(
        columns.iter().map(|c| c.primary_key()).collect::<Vec<_>>(),
        vec![true, false, false, false]
    );
    assert_eq!(fixture_sql(sql).unwrap().as_bytes(), sql);
}

#[test]
fn unsupported_structural_effects_do_not_expand_or_change_execution_grammar() {
    for sql in [
        "CREATE TABLE dev07_fixture_dup (id BIGINT, id TEXT)",
        "CREATE TABLE dev07_fixture_keys (a BIGINT PRIMARY KEY, b BIGINT PRIMARY KEY)",
        "CREATE TABLE dev07_fixture_twice (id BIGINT); CREATE TABLE dev07_fixture_twice (id BIGINT)",
    ] {
        assert_eq!(fixture_sql(sql.as_bytes()).err(), Some(MigrationError::UnsupportedSql));
        assert!(matches!(supported_effects(sql.as_bytes()), Err(MigrationError::UnsupportedSql)));
    }
    let sql = format!("CREATE TABLE dev07_fixture_{} (id BIGINT)", "a".repeat(64));
    assert_eq!(
        fixture_sql(sql.as_bytes()).err(),
        Some(MigrationError::UnsupportedSql)
    );
    assert!(matches!(
        supported_effects(sql.as_bytes()),
        Err(MigrationError::UnsupportedSql)
    ));
    for sql in [
        "COMMIT",
        "CREATE TABLE dev07_fixture_x (id BIGINT DEFAULT 1)",
    ] {
        assert_eq!(
            fixture_sql(sql.as_bytes()).err(),
            supported_effects(sql.as_bytes()).err()
        );
    }
}

#[test]
fn additive_effects_keep_multiple_statements_and_ignore_literal_comment_text() {
    let sql = b"/* COMMIT /* nested */ */ CREATE TABLE dev07_fixture_a (id BIGINT); -- ROLLBACK\n CREATE TABLE public.dev07_fixture_b (label TEXT NOT NULL);";
    let tables = supported_effects(sql).unwrap();
    assert_eq!(
        tables.iter().map(|t| t.name()).collect::<Vec<_>>(),
        vec!["dev07_fixture_a", "dev07_fixture_b"]
    );
    assert!(!tables[0].columns()[0].not_null());
    assert!(tables[1].columns()[0].not_null());
}

#[cfg(target_os = "linux")]
#[test]
fn observation_binding_distinguishes_scopes_even_with_same_release_lifetime() {
    let first = ObservationBinding {
        identity: std::sync::Arc::new(()),
    };
    let retained = ObservationBinding {
        identity: std::sync::Arc::clone(&first.identity),
    };
    let second = ObservationBinding {
        identity: std::sync::Arc::new(()),
    };
    assert!(std::sync::Arc::ptr_eq(&first.identity, &retained.identity));
    assert!(!std::sync::Arc::ptr_eq(&first.identity, &second.identity));
}

#[test]
fn sql_admission_table_identifier_boundary_is_63_bytes_without_truncation() {
    for length in [63, 64] {
        let name = format!(
            "dev07_fixture_{}",
            "t".repeat(length - "dev07_fixture_".len())
        );
        assert_eq!(name.len(), length);
        let sql = format!("CREATE TABLE public.{name} (id BIGINT PRIMARY KEY)");
        if length == 63 {
            assert_eq!(fixture_sql(sql.as_bytes()).unwrap(), sql);
            let effects = supported_effects(sql.as_bytes()).unwrap();
            assert_eq!(effects[0].name(), name);
            assert_eq!(effects[0].name().len(), 63);
        } else {
            assert_eq!(
                fixture_sql(sql.as_bytes()).err(),
                Some(MigrationError::UnsupportedSql)
            );
            assert_eq!(
                supported_effects(sql.as_bytes()).err(),
                Some(MigrationError::UnsupportedSql)
            );
        }
    }
}

#[test]
fn sql_admission_column_identifier_boundary_is_63_bytes_without_truncation() {
    for length in [63, 64] {
        let name = "c".repeat(length);
        assert_eq!(name.len(), length);
        let sql = format!("CREATE TABLE dev07_fixture_column ({name} TEXT NOT NULL)");
        if length == 63 {
            assert_eq!(fixture_sql(sql.as_bytes()).unwrap(), sql);
            let effects = supported_effects(sql.as_bytes()).unwrap();
            assert_eq!(effects[0].columns()[0].name(), name);
            assert_eq!(effects[0].columns()[0].name().len(), 63);
        } else {
            assert_eq!(
                fixture_sql(sql.as_bytes()).err(),
                Some(MigrationError::UnsupportedSql)
            );
            assert_eq!(
                supported_effects(sql.as_bytes()).err(),
                Some(MigrationError::UnsupportedSql)
            );
        }
    }
}

#[test]
fn sql_admission_uses_normalized_identifier_identity_for_duplicates() {
    for sql in [
        "CREATE TABLE dev07_fixture_columns (ID BIGINT, id TEXT)",
        "CREATE TABLE dev07_fixture_table (id BIGINT); CREATE TABLE public.DEV07_FIXTURE_TABLE (id BIGINT)",
        "CREATE TABLE dev07_fixture_keys (a BIGINT PRIMARY KEY NOT NULL, b TEXT PRIMARY KEY)",
    ] {
        assert_eq!(fixture_sql(sql.as_bytes()).err(), Some(MigrationError::UnsupportedSql));
        assert_eq!(supported_effects(sql.as_bytes()).err(), Some(MigrationError::UnsupportedSql));
    }
    let sql = b"CREATE TABLE dev07_fixture_one (id BIGINT PRIMARY KEY); CREATE TABLE dev07_fixture_two (id BIGINT PRIMARY KEY)";
    assert!(fixture_sql(sql).is_ok());
    assert_eq!(supported_effects(sql).unwrap().len(), 2);
}

#[test]
fn sql_admission_per_table_column_boundary_is_256_without_truncation() {
    for count in [256, 257] {
        let columns = (0..count)
            .map(|i| format!("c{i} BIGINT"))
            .collect::<Vec<_>>()
            .join(", ");
        let sql = format!("CREATE TABLE dev07_fixture_column_budget ({columns})");
        if count == 256 {
            assert_eq!(fixture_sql(sql.as_bytes()).unwrap(), sql);
            let effects = supported_effects(sql.as_bytes()).unwrap();
            assert_eq!(effects.len(), 1);
            assert_eq!(effects[0].columns().len(), count);
            for (i, column) in effects[0].columns().iter().enumerate() {
                assert_eq!(column.name(), format!("c{i}"));
                assert_eq!(column.column_type(), AppliedColumnType::BigInt);
                assert!(!column.not_null());
                assert!(!column.primary_key());
            }
        } else {
            assert_eq!(
                fixture_sql(sql.as_bytes()).err(),
                Some(MigrationError::UnsupportedSql)
            );
            assert_eq!(
                supported_effects(sql.as_bytes()).err(),
                Some(MigrationError::UnsupportedSql)
            );
        }
    }
}
