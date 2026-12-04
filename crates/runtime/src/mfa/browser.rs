//! Loopback-only SYNTHETIC/NO REAL DATA client backing. Actual PG/Session/dispatch.
use crate::{
    command_dispatch::{
        dispatcher::DispatchRequest,
        mfa::{MfaHarness, PeerSession, SyntheticRoster},
        registry::{CommandId, CommandKey, ContractManifest, ContractVersion},
    },
    identity::{
        audience::isolated::{FixtureAuthority, FixtureProbe},
        isolated::SessionHarness,
    },
    postgres::{ConnectionParameters, PostgresConnection, PrimaryTarget, TlsPolicy},
    secret_resolver::{SecretRef, SecretResolver},
};
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    net::TcpListener,
    path::PathBuf,
};
use tokio::time::Instant;
const HTML: &str = include_str!("../../../../docs/development/DEV-11/browser/index.html");
type Result<T> = std::result::Result<T, &'static str>;
struct Account {
    authority: FixtureAuthority,
    access: String,
    subject: String,
}
/// Private credentials never leave this server-owned object or appear in diagnostics.
pub struct BrowserApp {
    root: PathBuf,
    ca: Vec<u8>,
    host: String,
    port: u16,
    db: String,
    accounts: Vec<Account>,
    harness: MfaHarness,
}
impl BrowserApp {
    fn resolver(&self) -> Result<SecretResolver> {
        SecretResolver::open(&self.root, "1".parse().map_err(|_| "CONFIG")?)
            .map_err(|_| "SECRET_CUSTODY")
    }
    async fn connect(&self) -> Result<PostgresConnection> {
        let mut resolver = self.resolver()?;
        let credential = resolver
            .resolve(
                &SecretRef::parse("file:///database?version=1").map_err(|_| "CONFIG")?,
                &"1".parse().map_err(|_| "CONFIG")?,
            )
            .map_err(|_| "SECRET_CUSTODY")?;
        let target = PrimaryTarget::new(&self.host, self.port, &self.db).map_err(|_| "CONFIG")?;
        let tls = TlsPolicy::verify_full(&self.ca).map_err(|_| "TLS")?;
        let parameters = ConnectionParameters::from_resolved(&credential, &target, &tls)
            .map_err(|_| "CONFIG")?;
        PostgresConnection::connect(parameters)
            .await
            .map_err(|_| "DB_UNAVAILABLE")
    }
    /// Environment contains paths/hostnames only; credentials are mounted files.
    pub async fn from_environment() -> Result<Self> {
        let root = PathBuf::from(
            std::env::var("DEV11_SECRET_ROOT").unwrap_or("/run/dev10-secrets".into()),
        );
        let ca = std::fs::read(std::env::var("DEV11_CA_FILE").unwrap_or("/ca.crt".into()))
            .map_err(|_| "CA_FILE")?;
        let host = std::env::var("DEV11_DB_HOST").unwrap_or("dev10-s4-db".into());
        let port = std::env::var("DEV11_DB_PORT")
            .unwrap_or("5432".into())
            .parse()
            .map_err(|_| "PORT")?;
        let db = std::env::var("DEV11_DB_NAME").unwrap_or("postgres".into());
        let dummy = SyntheticRoster {
            target: "uninitialized-target".into(),
            reviewer_one: "uninitialized-one".into(),
            reviewer_two: "uninitialized-two".into(),
            invited: "uninitialized-invited".into(),
        };
        let mut app = Self {
            root,
            ca,
            host,
            port,
            db,
            accounts: vec![],
            harness: MfaHarness::new(dummy).map_err(|_| "REGISTRY")?,
        };
        for slot in 0..4 {
            app.accounts.push(Account {
                authority: FixtureAuthority::dev11_participant(slot).map_err(|_| "PROVIDER")?,
                access: String::new(),
                subject: String::new(),
            });
            app.login(slot as usize).await?;
        }
        app.harness = MfaHarness::new(SyntheticRoster {
            target: app.accounts[0].subject.clone(),
            reviewer_one: app.accounts[1].subject.clone(),
            reviewer_two: app.accounts[2].subject.clone(),
            invited: app.accounts[3].subject.clone(),
        })
        .map_err(|_| "REGISTRY")?;
        Ok(app)
    }
    /// Explicit synthetic login creates a genuine new DEV10 Session, never resurrects old ones.
    pub async fn login(&mut self, slot: usize) -> Result<Value> {
        if slot >= 4 || slot >= self.accounts.len() {
            return Err("SLOT");
        }
        let authority = FixtureAuthority::dev11_participant(slot as u8).map_err(|_| "PROVIDER")?;
        let subject = authority
            .verify_case(FixtureProbe::Valid)
            .map_err(|_| "PROVIDER")?;
        let ingress = authority.ingress().map_err(|_| "PROVIDER")?;
        let nonce = super::service::fresh("browser-login").map_err(|_| "ENTROPY")?;
        let request = request(
            "dev10.fixture.session.establish.v1",
            json!({"request_id":nonce,"idempotency_key":nonce}),
        )?;
        let response = SessionHarness::new()
            .map_err(|_| "REGISTRY")?
            .dispatch_application(
                request,
                subject,
                ingress,
                self.connect().await?,
                self.connect().await?,
                self.resolver()?,
                deadline(),
            )
            .await
            .map_err(|_| "SESSION_ESTABLISH")?;
        let safe: Value =
            serde_json::from_slice(response.response().wire()).map_err(|_| "OUTPUT")?;
        let subject = safe["result"]["session_id"].as_str().ok_or("OUTPUT")?;
        // Identity is returned by a separately authenticated status below, not guessed from session ID.
        let session_id = subject.to_owned();
        let mut access = String::new();
        response.deliver(|a, _| {
            access = a
                .split(';')
                .next()
                .and_then(|v| v.split_once('='))
                .map(|(_, v)| v.to_owned())
                .unwrap_or_default();
        });
        if access.is_empty() {
            return Err("PRIVATE_DELIVERY");
        }
        let identity = Self::authenticated_subject(
            &authority,
            &access,
            self.connect().await?,
            self.resolver()?,
        )
        .await?;
        self.accounts[slot] = Account {
            authority,
            access,
            subject: identity,
        };
        // session ID retained only inside the private response scope; never published.
        drop(session_id);
        Ok(json!({"status":"SYNTHETIC_LOGIN_ESTABLISHED","slot":slot}))
    }
    async fn authenticated_subject(
        authority: &FixtureAuthority,
        access: &str,
        connection: PostgresConnection,
        mut resolver: SecretResolver,
    ) -> Result<String> {
        use crate::identity::{
            session::{CookiePurpose, PreparedSessionMac, PrivateCookieFrame, authenticate_access},
            store::{CookiePreflight, IdentityUnitOfWork},
        };
        let subject = authority
            .verify_case(FixtureProbe::Valid)
            .map_err(|_| "PROVIDER")?;
        let ingress = authority.ingress().map_err(|_| "PROVIDER")?;
        let preflight = CookiePreflight::from_ingress(&ingress).map_err(|_| "PREFLIGHT")?;
        let service = PreparedSessionMac::prepare(preflight, &mut resolver).map_err(|_| "MAC")?;
        let frame =
            PrivateCookieFrame::decode(access, CookiePurpose::Access).map_err(|_| "COOKIE")?;
        let mut uow = IdentityUnitOfWork::begin_isolated(connection, deadline())
            .await
            .map_err(|_| "UOW")?;
        let sources = uow
            .lock_identity_sources(&subject)
            .await
            .map_err(|_| "SOURCE")?;
        let locked = uow
            .lock_session(frame.session_id().as_str())
            .await
            .map_err(|_| "SESSION")?
            .ok_or("SESSION")?;
        let clock = uow.db_utc().await.map_err(|_| "CLOCK")?;
        let config = uow
            .cookie_configuration(&sources, &ingress)
            .map_err(|_| "CONFIG")?;
        let auth = authenticate_access(
            &uow, &sources, &locked, &clock, &ingress, &frame, &service, &config,
        )
        .map_err(|_| "AUTH")?;
        let id = auth.subject_id().as_str().to_owned();
        uow.rollback().await.map_err(|_| "ROLLBACK")?;
        Ok(id)
    }
    pub async fn call(&self, slot: usize, operation: Value) -> Result<Value> {
        let account = self.accounts.get(slot).ok_or("SLOT")?;
        let peer = if operation["op"] == "prepare_action" {
            let p = &self.accounts[1];
            Some(PeerSession {
                subject: p
                    .authority
                    .verify_case(FixtureProbe::Valid)
                    .map_err(|_| "PROVIDER")?,
                ingress: p.authority.ingress().map_err(|_| "PROVIDER")?,
                cookie_name: "__Host-dev10-access".into(),
                cookie_value: p.access.clone(),
            })
        } else {
            None
        };
        let request = request(
            "dev11.fixture.mfa.execute.v1",
            json!({"request_id":super::service::fresh("browser-request").map_err(|_|"ENTROPY")?,"argument":operation.to_string()}),
        )?;
        match self
            .harness
            .dispatch_with_peer(
                request,
                account
                    .authority
                    .verify_case(FixtureProbe::Valid)
                    .map_err(|_| "PROVIDER")?,
                account.authority.ingress().map_err(|_| "PROVIDER")?,
                "__Host-dev10-access",
                &account.access,
                self.connect().await?,
                self.resolver()?,
                peer,
                deadline(),
            )
            .await
        {
            Ok(response) => {
                let mut result: Value =
                    serde_json::from_slice(response.wire()).map_err(|_| "OUTPUT")?;
                let detail: Value =
                    serde_json::from_str(result["result"]["detail"].as_str().ok_or("OUTPUT")?)
                        .map_err(|_| "OUTPUT")?;
                result["result"]["detail"] = detail;
                Ok(result)
            }
            Err(error) => {
                use crate::postgres::unit_of_work::CommitStatus;
                let knowledge = error.commit_knowledge();
                let status = match knowledge {
                    CommitStatus::NotAttempted | CommitStatus::Rejected => "DENIED",
                    _ => "COMMIT_OUTCOME_UNAVAILABLE",
                };
                Ok(json!({"status":status,"commit_knowledge":format!("{knowledge:?}")}))
            }
        }
    }
    /// Reuse private finite fixture Sessions for DEV12 CLI/HTTP integration, no GUI.
    pub async fn authority_call(&self, slot: usize, command: Value) -> Result<Value> {
        use crate::authority::isolated::{AuthorityHarness, COMMAND};
        let account = self.accounts.get(slot).ok_or("SLOT")?;
        let roster = SyntheticRoster {
            target: self.accounts[0].subject.clone(),
            reviewer_one: self.accounts[1].subject.clone(),
            reviewer_two: self.accounts[2].subject.clone(),
            invited: self.accounts[3].subject.clone(),
        };
        let harness = AuthorityHarness::new(roster).map_err(|_| "REGISTRY")?;
        let peer = if command["kind"] == "prepare" || command["kind"] == "mutate" {
            let p = &self.accounts[if slot == 1 { 2 } else { 1 }];
            Some(PeerSession {
                subject: p
                    .authority
                    .verify_case(FixtureProbe::Valid)
                    .map_err(|_| "PROVIDER")?,
                ingress: p.authority.ingress().map_err(|_| "PROVIDER")?,
                cookie_name: "__Host-dev10-access".into(),
                cookie_value: p.access.clone(),
            })
        } else {
            None
        };
        let request = request(
            COMMAND,
            json!({"request_id":super::service::fresh("authority-request").map_err(|_|"ENTROPY")?,"argument":json!({"op":"authority","command":command}).to_string()}),
        )?;
        match harness
            .dispatch_with_peer(
                request,
                account
                    .authority
                    .verify_case(FixtureProbe::Valid)
                    .map_err(|_| "PROVIDER")?,
                account.authority.ingress().map_err(|_| "PROVIDER")?,
                "__Host-dev10-access",
                &account.access,
                self.connect().await?,
                self.resolver()?,
                peer,
                deadline(),
            )
            .await
        {
            Ok(response) => {
                let mut result: Value =
                    serde_json::from_slice(response.wire()).map_err(|_| "OUTPUT")?;
                let detail: Value =
                    serde_json::from_str(result["result"]["detail"].as_str().ok_or("OUTPUT")?)
                        .map_err(|_| "OUTPUT")?;
                result["result"]["detail"] = detail;
                Ok(result)
            }
            Err(error) => {
                use crate::postgres::unit_of_work::CommitStatus;
                let knowledge = error.commit_knowledge();
                let status = match knowledge {
                    CommitStatus::NotAttempted | CommitStatus::Rejected => "DENIED",
                    _ => "COMMIT_OUTCOME_UNAVAILABLE",
                };
                Ok(json!({"status":status,"commit_knowledge":format!("{knowledge:?}")}))
            }
        }
    }
    pub async fn serve(mut self, port: u16) -> Result<()> {
        let listener =
            TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port)).map_err(|_| "BIND")?;
        println!("DEV11_SYNTHETIC_BROWSER_READY http://127.0.0.1:{port}/");
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(5)));
            let mut raw = Vec::new();
            let mut buf = [0u8; 4096];
            let mut header_end = None;
            while raw.len() < 32768 {
                let Ok(n) = stream.read(&mut buf) else { break };
                if n == 0 {
                    break;
                };
                raw.extend_from_slice(&buf[..n]);
                if let Some(i) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                    header_end = Some(i + 4);
                    break;
                }
            }
            let mut status = "400 Bad Request";
            let mut mime = "application/json";
            let mut body = json!({"status":"INVALID_REQUEST"}).to_string();
            if let Some(end) = header_end {
                let headers = String::from_utf8_lossy(&raw[..end]).to_string();
                let first = headers.lines().next().unwrap_or("");
                let host = format!("127.0.0.1:{port}");
                let host_ok = headers
                    .lines()
                    .any(|h| h.to_ascii_lowercase() == format!("host: {host}"));
                let origin_ok = headers
                    .lines()
                    .filter(|h| h.to_ascii_lowercase().starts_with("origin:"))
                    .all(|h| {
                        h.trim()
                            .eq_ignore_ascii_case(&format!("Origin: http://{host}"))
                    });
                if host_ok && origin_ok && first == "GET / HTTP/1.1" {
                    status = "200 OK";
                    mime = "text/html; charset=utf-8";
                    body = HTML.into();
                } else if host_ok
                    && origin_ok
                    && first.starts_with("POST /api/")
                    && headers
                        .lines()
                        .any(|h| h.eq_ignore_ascii_case("Content-Type: application/json"))
                    && !headers.to_ascii_lowercase().contains("transfer-encoding:")
                {
                    let len = headers.lines().find_map(|h| {
                        h.split_once(':')
                            .filter(|(k, _)| k.eq_ignore_ascii_case("content-length"))
                            .and_then(|(_, v)| v.trim().parse::<usize>().ok())
                    });
                    if let Some(len) = len.filter(|len| *len <= 16384) {
                        while raw.len() < end + len {
                            let Ok(n) = stream.read(&mut buf) else { break };
                            if n == 0 {
                                break;
                            };
                            raw.extend_from_slice(&buf[..n]);
                            if raw.len() > 32768 {
                                break;
                            };
                        }
                        if raw.len() == end + len {
                            let slot = first
                                .split_whitespace()
                                .nth(1)
                                .and_then(|p| p.strip_prefix("/api/"))
                                .and_then(|s| s.parse::<usize>().ok())
                                .filter(|s| *s < 4);
                            if let (Some(slot), Ok(op)) =
                                (slot, serde_json::from_slice::<Value>(&raw[end..]))
                            {
                                let result = if op["op"] == "login" {
                                    self.login(slot).await
                                } else {
                                    self.call(slot, op).await
                                };
                                status = "200 OK";
                                body=result.unwrap_or_else(|_|json!({"status":"UNAVAILABLE","hint":"Synthetic provider receipts last five minutes; restart isolated demo if expired."})).to_string();
                            }
                        }
                    }
                }
            }
            let response = format!(
                "HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'self'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'; frame-ancestors 'none'\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(response.as_bytes());
        }
        Ok(())
    }
}
fn deadline() -> Instant {
    Instant::now() + std::time::Duration::from_secs(20)
}
fn request(command: &str, body: Value) -> Result<DispatchRequest> {
    Ok(DispatchRequest::new(
        CommandKey::new(
            ContractManifest::V2,
            CommandId::parse_selector(command.into()).map_err(|_| "COMMAND")?,
            ContractVersion::parse_selector("1").map_err(|_| "COMMAND")?,
        ),
        serde_json::to_vec(&body).map_err(|_| "JSON")?,
    ))
}
