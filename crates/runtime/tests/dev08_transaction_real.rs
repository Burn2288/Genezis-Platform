//! Explicit DEV08 qualification target; ordinary inherited discovery remains unchanged.
#![cfg(all(
    target_os = "linux",
    feature = "dev07-isolated-harness",
    debug_assertions,
    dev08_real_qualification
))]
use genezis_runtime::{
    postgres::{
        ConnectionParameters, PostgresConnection, PrimaryTarget, TlsPolicy,
        unit_of_work::{
            self, TransactionError,
            isolated::{
                self, FixtureActor, FixtureFault, FixtureScope, FixtureTransactionRequest,
                FixtureTransactionResult,
            },
        },
    },
    secret_resolver::{SecretRef, SecretResolver},
};
use serde_json::{Value, json};
use std::{path::Path, time::Duration};
async fn connect(port: u16) -> PostgresConnection {
    let mut resolver = SecretResolver::open(Path::new("/run/dev08/secrets"), "1".parse().unwrap())
        .expect("fixed secret root");
    let secret = resolver
        .resolve(
            &SecretRef::parse(if port == 6543 {
                "file:///database_proxy?version=1"
            } else {
                "file:///database?version=1"
            })
            .unwrap(),
            &"1".parse().unwrap(),
        )
        .expect("resolved fixed credential");
    let target = PrimaryTarget::new("dev07-s1-db", port, "synthetic").unwrap();
    let tls = TlsPolicy::verify_full(&std::fs::read("/inputs/ca.pem").unwrap()).unwrap();
    PostgresConnection::connect(
        ConnectionParameters::from_resolved(&secret, &target, &tls).unwrap(),
    )
    .await
    .expect("accepted verify-full connection")
}
fn request(v: &Value, last: Option<&str>) -> Result<FixtureTransactionRequest, TransactionError> {
    let scope = match v["scope"].as_str().unwrap_or("TENANT_A") {
        "TENANT_A" => FixtureScope::TenantA,
        "TENANT_B" => FixtureScope::TenantB,
        "OWNER_A" => FixtureScope::GlobalOwnerA,
        "OWNER_B" => FixtureScope::GlobalOwnerB,
        _ => panic!("invalid fixed scope"),
    };
    let actor = match v["actor"].as_str().unwrap_or("A") {
        "A" => FixtureActor::ActorA,
        "B" => FixtureActor::ActorB,
        _ => panic!("invalid fixed actor"),
    };
    let key = v["key"].as_str().expect("fixture key").to_owned();
    let value = v["value"].as_i64().expect("exact fixture value");
    let r = if v["operation"] == "create" {
        FixtureTransactionRequest::create(scope, actor, key, value)?
    } else {
        let target = v["target"].as_str().expect("fixed target");
        let target = if target == "$last" {
            last.expect("prior confirmed output")
        } else {
            target
        };
        FixtureTransactionRequest::update(
            scope,
            actor,
            key,
            target.to_owned(),
            v["expected"].as_str().expect("exact version").to_owned(),
            value,
        )?
    };
    let fault = match v["fault"].as_str().unwrap_or("none") {
        "none" => FixtureFault::None,
        "rollback" => FixtureFault::RollbackAfterMutation,
        "drop" => FixtureFault::DropAfterMutation,
        "drop-claim" => FixtureFault::DropClaim,
        "drop-obligation" => FixtureFault::DropObligationBeforeCommit,
        "sql-error" => FixtureFault::StatementErrorBeforeCommit,
        "swallowed-sql-error" => FixtureFault::SwallowedStatementErrorBeforeCommit,
        "wait" => FixtureFault::WaitDuringQuery,
        "cancel" => FixtureFault::CancelDuringQuery,
        _ => panic!("invalid fixed fault"),
    };
    Ok(r.with_fault(fault))
}
fn observation(r: Result<FixtureTransactionResult, TransactionError>) -> Value {
    match r {
        Ok(FixtureTransactionResult::Committed(v)) => {
            json!({"outcome":"Committed","receipt_id":v.receipt_id(),"record_id":v.aggregate_id(),"version":v.aggregate_version(),"replay":v.is_replay()})
        }
        Ok(FixtureTransactionResult::RolledBack) => json!({"outcome":"RolledBack"}),
        Ok(FixtureTransactionResult::DroppedWithoutCommit) => {
            json!({"outcome":"DroppedWithoutCommit"})
        }
        Err(e) => {
            json!({"outcome":"Error","kind":format!("{:?}",e.kind()),"commit_status":format!("{:?}",e.commit_status())})
        }
    }
}
async fn execute(
    v: &Value,
    last: Option<&str>,
    barrier: Option<std::sync::Arc<tokio::sync::Barrier>>,
) -> Value {
    let request = match request(v, last) {
        Ok(r) => r,
        Err(e) => return observation(Err(e)),
    };
    let port = if v["proxy"] == true { 6543 } else { 5432 };
    let connection = connect(port).await;
    if let Some(barrier) = barrier {
        barrier.wait().await;
    }
    let ms = v["deadline_ms"].as_u64().unwrap_or(15000);
    assert!((1..=60000).contains(&ms));
    let deadline = tokio::time::Instant::now() + Duration::from_millis(ms);
    if v["cross_completion"] == true {
        observation(
            isolated::probe_cross_completion(connection, connect(5432).await, request, deadline)
                .await,
        )
    } else {
        let timing_mode = match v["fault"].as_str() {
            Some("wait") => {
                assert!(ms == 100, "fixed deadline timing budget");
                Some("deadline")
            }
            Some("cancel") => {
                assert!(ms == 15000, "fixed cancellation timing budget");
                Some("cancellation")
            }
            _ => None,
        };
        let started = std::time::Instant::now();
        let result = isolated::execute_fixture(connection, request, deadline).await;
        let elapsed = started.elapsed();
        if let Some(mode) = timing_mode {
            println!(
                "\nDEV08_UOW_TIMING scope=execute_fixture mode={} elapsed_us={} bound_us=2000000",
                mode,
                elapsed.as_micros()
            );
            assert!(
                matches!(&result,Err(error) if error.kind()==unit_of_work::TransactionErrorKind::DeadlineExceeded && error.commit_status()==unit_of_work::CommitStatus::NotAttempted),
                "fixed timing probe requires precommit deadline refusal"
            );
            assert!(
                elapsed < Duration::from_secs(2),
                "fixed UoW timing upper bound exceeded"
            );
        }
        observation(result)
    }
}
#[test]
#[ignore = "requires fixed DEV08 disposable PG16.8 TLS and sealed fixture context"]
fn dev08_transaction_real() {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            let input: Value =
                serde_json::from_slice(&std::fs::read("/inputs/dev08-request.json").unwrap())
                    .unwrap();
            let case = input["case_id"].as_str().expect("fixed case identity");
            assert!(
                case.len() <= 80 && case.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
            );
            let mut last: Option<String> = None;
            let mut observations = Vec::new();
            for (group_index, group) in input["groups"]
                .as_array()
                .expect("fixed groups")
                .iter()
                .enumerate()
            {
                if input["pause_before_group"].as_u64() == Some(group_index as u64) {
                    std::fs::write(
                        format!("/evidence/{case}-phase-{group_index}.ready"),
                        b"READY\n",
                    )
                    .unwrap();
                    let cutoff = tokio::time::Instant::now() + Duration::from_secs(20);
                    while !Path::new(&format!("/tools/control/release-{group_index}")).exists() {
                        assert!(
                            tokio::time::Instant::now() < cutoff,
                            "bounded fixture phase barrier"
                        );
                        tokio::time::sleep(Duration::from_millis(10)).await;
                    }
                }
                let ops = group.as_array().unwrap();
                assert!(!ops.is_empty() && ops.len() <= 2);
                let values = if ops.len() == 2 {
                    let barrier = std::sync::Arc::new(tokio::sync::Barrier::new(2));
                    let (a, b) = tokio::join!(
                        execute(&ops[0], last.as_deref(), Some(barrier.clone())),
                        execute(&ops[1], last.as_deref(), Some(barrier))
                    );
                    println!("DEV08_CONCURRENT_CONNECTED_BARRIER participants=2");
                    vec![a, b]
                } else {
                    vec![execute(&ops[0], last.as_deref(), None).await]
                };
                for value in values {
                    if let Some(id) = value["record_id"].as_str() {
                        last = Some(id.to_owned());
                    }
                    observations.push(value);
                }
            }
            let authority = unit_of_work::require_product_transaction_authority()
                .expect_err("production authority unavailable");
            assert_eq!(format!("{:?}", authority.commit_status()), "NotAttempted");
            println!(
                "DEV08_OUTCOMES {}",
                serde_json::to_string(&observations).unwrap()
            );
            println!(
                "DEV08_PRODUCTION_AUTHORITY {:?} {:?}",
                authority.kind(),
                authority.commit_status()
            );
        });
}
