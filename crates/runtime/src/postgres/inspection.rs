//! Bounded, read-only PostgreSQL observations. Never installation authority.
use super::connection::PostgresConnection;
use genezis_contracts::OpaqueId;
use sha2::{Digest, Sha256};
use sqlx::{Connection, PgConnection, Row};
use std::{fmt, time::Duration};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PermissionProfile {
    InstallPhase0,
    MaintenanceMigrate,
    Runtime,
}
pub struct InspectionRequest {
    database: String,
    deployment: String,
    checksum: String,
    profile: PermissionProfile,
    schemas: Vec<String>,
}
impl fmt::Debug for InspectionRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("InspectionRequest([REDACTED])")
    }
}
impl InspectionRequest {
    pub fn new(
        database: &str,
        deployment: &OpaqueId,
        checksum: &str,
        profile: PermissionProfile,
        declared_schemas: &[&str],
    ) -> Result<Self, InspectionError> {
        if database.is_empty()
            || database.chars().count() > 128
            || database.contains('\0')
            || !hex(checksum, 64)
            || declared_schemas.is_empty()
            || declared_schemas.len() > 16
            || declared_schemas.iter().any(|s| {
                s.is_empty()
                    || s.len() > 63
                    || s.contains('\0')
                    || s.starts_with("pg_")
                    || *s == "information_schema"
            })
            || declared_schemas
                .iter()
                .enumerate()
                .any(|(i, s)| declared_schemas[..i].contains(s))
        {
            return Err(InspectionError::InvalidRequest);
        }
        Ok(Self {
            database: database.into(),
            deployment: deployment.as_str().into(),
            checksum: checksum.into(),
            profile,
            schemas: declared_schemas.iter().map(|s| s.to_string()).collect(),
        })
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InspectionError {
    InvalidRequest,
    ConnectionClosed,
    QueryFailed,
    Timeout,
    ObservationLimit,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DatabaseState {
    Blank,
    Phase0Ready,
    Installed,
    Migrating,
    Ready,
    RestoreLocked,
    UnexpectedNonempty,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservationMatch {
    Matches,
    Mismatch,
    Unavailable,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrivilegeAssessment {
    WithinObservedProfile,
    Denied,
    Incomplete,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProductionAdmission {
    DescriptorAuthorityUnavailable,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InspectionIssue {
    DatabaseNameMismatch,
    DeploymentMismatch,
    Phase0ChecksumMismatch,
    UnexpectedObjects,
    InvalidPhase0Shape,
    InvalidMarker,
    MissingMarker,
    Superuser,
    BypassRls,
    CreateDatabase,
    CreateRole,
    Replication,
    DangerousMembership,
    DatabaseOwnership,
    DatabaseCreate,
    SchemaOwnership,
    UndeclaredSchemaCreate,
    RuntimeSchemaCreate,
    RuntimeRelationOwnership,
    MaintenanceOpPrivateDdl,
    PublicCreate,
    ExcessObjectPrivilege,
    IncompletePrivilegeCoverage,
}
pub struct DatabaseInspection {
    state: DatabaseState,
    database: ObservationMatch,
    deployment: ObservationMatch,
    checksum: ObservationMatch,
    privileges: PrivilegeAssessment,
    issues: Vec<InspectionIssue>,
    temporary_objects_allowed: bool,
}
impl fmt::Debug for DatabaseInspection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DatabaseInspection")
            .field("state", &self.state)
            .field("privileges", &self.privileges)
            .field("issues", &self.issues)
            .finish()
    }
}
impl DatabaseInspection {
    pub fn state(&self) -> DatabaseState {
        self.state
    }
    pub fn database_name_match(&self) -> ObservationMatch {
        self.database
    }
    pub fn deployment_match(&self) -> ObservationMatch {
        self.deployment
    }
    pub fn phase0_checksum_match(&self) -> ObservationMatch {
        self.checksum
    }
    pub fn privileges(&self) -> PrivilegeAssessment {
        self.privileges
    }
    pub fn issues(&self) -> &[InspectionIssue] {
        &self.issues
    }
    pub fn production_admission(&self) -> ProductionAdmission {
        ProductionAdmission::DescriptorAuthorityUnavailable
    }
    /// TEMP is an observation, not an application-DDL privilege or a denial by itself.
    pub fn temporary_objects_allowed(&self) -> bool {
        self.temporary_objects_allowed
    }
    fn issue(&mut self, issue: InspectionIssue) {
        if !self.issues.contains(&issue) {
            self.issues.push(issue);
        }
    }
    fn deny(&mut self, issue: InspectionIssue) {
        self.issue(issue);
        self.privileges = PrivilegeAssessment::Denied;
    }
    fn incomplete(&mut self) {
        self.issue(InspectionIssue::IncompletePrivilegeCoverage);
        if self.privileges != PrivilegeAssessment::Denied {
            self.privileges = PrivilegeAssessment::Incomplete;
        }
    }
}
fn hex(s: &str, n: usize) -> bool {
    s.len() == n
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn phase0_sha256() -> String {
    format!(
        "{:x}",
        Sha256::digest(include_bytes!("../../../../migrations/phase0.sql"))
    )
}
fn query_error(_: sqlx::Error) -> InspectionError {
    InspectionError::QueryFailed
}
fn limited(n: usize, max: usize) -> Result<(), InspectionError> {
    if n > max {
        Err(InspectionError::ObservationLimit)
    } else {
        Ok(())
    }
}

/// The selectors above do not authenticate a descriptor or authorize any write.
pub async fn inspect_database(
    connection: &mut PostgresConnection,
    request: &InspectionRequest,
) -> Result<DatabaseInspection, InspectionError> {
    let conn = connection
        .connection_mut()
        .map_err(|_| InspectionError::ConnectionClosed)?;
    inspect_connection(conn, request).await
}
async fn inspect_connection(
    conn: &mut PgConnection,
    request: &InspectionRequest,
) -> Result<DatabaseInspection, InspectionError> {
    // SQLx Transaction queues rollback on drop, including timeout/cancellation/error.
    // SET LOCAL and read-only state never escape the inspection transaction.
    tokio::time::timeout(Duration::from_secs(30), async {
        let mut tx = conn.begin().await.map_err(query_error)?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
            .execute(&mut *tx)
            .await
            .map_err(query_error)?;
        sqlx::query("SET LOCAL search_path = pg_catalog")
            .execute(&mut *tx)
            .await
            .map_err(query_error)?;
        sqlx::query("SET LOCAL statement_timeout = '29000ms'")
            .execute(&mut *tx)
            .await
            .map_err(query_error)?;
        let result = observe(&mut tx, request).await;
        tx.rollback().await.map_err(query_error)?;
        result
    })
    .await
    .map_err(|_| InspectionError::Timeout)?
}

async fn observe(
    conn: &mut PgConnection,
    r: &InspectionRequest,
) -> Result<DatabaseInspection, InspectionError> {
    let mut out = observe_identity_privileges(conn, r).await?;
    inspect_shape(conn, r, &mut out).await?;
    Ok(out)
}

async fn observe_identity_privileges(
    conn: &mut PgConnection,
    r: &InspectionRequest,
) -> Result<DatabaseInspection, InspectionError> {
    let db=sqlx::query("SELECT current_database()::text AS name, has_database_privilege(current_database(),'TEMP') AS temp").fetch_one(&mut *conn).await.map_err(query_error)?;
    let mut out = DatabaseInspection {
        state: DatabaseState::UnexpectedNonempty,
        database: if db.get::<String, _>("name") == r.database {
            ObservationMatch::Matches
        } else {
            ObservationMatch::Mismatch
        },
        deployment: ObservationMatch::Unavailable,
        checksum: ObservationMatch::Unavailable,
        privileges: PrivilegeAssessment::WithinObservedProfile,
        issues: Vec::new(),
        temporary_objects_allowed: db.get("temp"),
    };
    if out.database == ObservationMatch::Mismatch {
        out.issue(InspectionIssue::DatabaseNameMismatch);
    }
    let version = sqlx::query_scalar::<_, String>("SELECT current_setting('server_version_num')")
        .fetch_one(&mut *conn)
        .await
        .map_err(query_error)?;
    if version != "160008" {
        out.incomplete();
    }
    inspect_privileges(conn, r, &mut out).await?;
    Ok(out)
}

async fn inspect_privileges(
    conn: &mut PgConnection,
    r: &InspectionRequest,
    out: &mut DatabaseInspection,
) -> Result<(), InspectionError> {
    // MEMBER conservatively covers reachable SET ROLE as well as inherited USAGE.
    // All roles are bounded before evaluating the reachable role set.
    let roles=sqlx::query("SELECT oid::bigint AS oid, rolname::text AS name, rolsuper, rolbypassrls, rolcreatedb, rolcreaterole, rolreplication, pg_has_role(session_user,oid,'MEMBER') OR pg_has_role(current_user,oid,'MEMBER') AS reachable FROM pg_catalog.pg_roles LIMIT 1025").fetch_all(&mut *conn).await.map_err(query_error)?;
    limited(roles.len(), 1024)?;
    let mut reachable = Vec::<i64>::new();
    for role in roles {
        if !role.get::<bool, _>("reachable") {
            continue;
        }
        reachable.push(role.get("oid"));
        for (field, issue) in [
            ("rolsuper", InspectionIssue::Superuser),
            ("rolbypassrls", InspectionIssue::BypassRls),
            ("rolcreatedb", InspectionIssue::CreateDatabase),
            ("rolcreaterole", InspectionIssue::CreateRole),
            ("rolreplication", InspectionIssue::Replication),
        ] {
            if role.get::<bool, _>(field) {
                out.deny(issue);
            }
        }
        if [
            "pg_read_all_data",
            "pg_write_all_data",
            "pg_read_server_files",
            "pg_write_server_files",
            "pg_execute_server_program",
            "pg_signal_backend",
            "pg_checkpoint",
            "pg_maintain",
            "pg_create_subscription",
        ]
        .contains(&role.get::<String, _>("name").as_str())
        {
            out.deny(InspectionIssue::DangerousMembership);
        }
    }
    let databases=sqlx::query("SELECT datdba::bigint AS owner, EXISTS(SELECT 1 FROM unnest($1::bigint[]) x WHERE has_database_privilege(x::oid,oid,'CREATE')) AS create_allowed FROM pg_catalog.pg_database LIMIT 257").bind(&reachable).fetch_all(&mut *conn).await.map_err(query_error)?;
    limited(databases.len(), 256)?;
    for db in databases {
        if reachable.contains(&db.get("owner")) {
            out.deny(InspectionIssue::DatabaseOwnership);
        }
        if db.get::<bool, _>("create_allowed") {
            out.deny(InspectionIssue::DatabaseCreate);
        }
    }
    let schemas=sqlx::query("SELECT oid::bigint AS oid,nspname::text AS name,nspowner::bigint AS owner,EXISTS(SELECT 1 FROM unnest($1::bigint[]) x WHERE has_schema_privilege(x::oid,oid,'CREATE')) AS create_allowed, EXISTS(SELECT 1 FROM pg_catalog.aclexplode(COALESCE(nspacl,pg_catalog.acldefault('n',nspowner))) a WHERE a.grantee=0 AND a.privilege_type='CREATE') AS public_create FROM pg_catalog.pg_namespace WHERE nspname !~ '^pg_' AND nspname <> 'information_schema' LIMIT 257").bind(&reachable).fetch_all(&mut *conn).await.map_err(query_error)?;
    limited(schemas.len(), 256)?;
    let mut creatable_schemas = Vec::new();
    for schema in schemas {
        let name: String = schema.get("name");
        let owner = reachable.contains(&schema.get("owner"));
        let create: bool = schema.get("create_allowed");
        if create {
            creatable_schemas.push(name.clone());
        }
        if schema.get::<bool, _>("public_create") {
            out.deny(InspectionIssue::PublicCreate);
        }
        if owner {
            out.deny(InspectionIssue::SchemaOwnership);
        }
        if create && !r.schemas.contains(&name) {
            out.deny(InspectionIssue::UndeclaredSchemaCreate);
        }
        if create && r.profile == PermissionProfile::Runtime {
            out.deny(InspectionIssue::RuntimeSchemaCreate);
        }
        if (create || owner)
            && name == "op_private"
            && r.profile == PermissionProfile::MaintenanceMigrate
        {
            out.deny(InspectionIssue::MaintenanceOpPrivateDdl);
        }
    }
    if r.profile != PermissionProfile::Runtime
        && r.schemas
            .iter()
            .any(|name| !creatable_schemas.contains(name))
    {
        out.incomplete();
    }
    let relations=sqlx::query("SELECT c.oid::bigint AS oid,c.relname::text AS name,n.nspname::text AS schema,c.relowner::bigint AS owner,c.relkind::text AS kind, EXISTS(SELECT 1 FROM unnest($1::bigint[]) x WHERE CASE WHEN c.relkind='S' THEN has_sequence_privilege(x::oid,c.oid,'UPDATE,USAGE') ELSE (has_table_privilege(x::oid,c.oid,'INSERT,UPDATE,DELETE,TRUNCATE,REFERENCES,TRIGGER') OR has_any_column_privilege(x::oid,c.oid,'INSERT,UPDATE,REFERENCES')) END) AS write_allowed FROM pg_catalog.pg_class c JOIN pg_catalog.pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname !~ '^pg_' AND n.nspname<>'information_schema' AND c.relkind IN ('r','p','v','m','f','S') LIMIT 4097").bind(&reachable).fetch_all(&mut *conn).await.map_err(query_error)?;
    limited(relations.len(), 4096)?;
    for rel in relations {
        let schema: String = rel.get("schema");
        let name: String = rel.get("name");
        let owner = reachable.contains(&rel.get("owner"));
        let write: bool = rel.get("write_allowed");
        if r.profile == PermissionProfile::Runtime && owner {
            out.deny(InspectionIssue::RuntimeRelationOwnership);
        }
        if r.profile == PermissionProfile::MaintenanceMigrate && schema == "op_private" && owner {
            out.deny(InspectionIssue::MaintenanceOpPrivateDdl);
        }
        if (owner || write)
            && (!r.schemas.contains(&schema)
                || (r.profile == PermissionProfile::Runtime
                    && [
                        "schema_migrations",
                        "bootstrap_metadata",
                        "installation_permit_consumption",
                        "config_revision",
                        "config_audit",
                    ]
                    .contains(&name.as_str())))
        {
            out.deny(InspectionIssue::ExcessObjectPrivilege);
        }
    }
    // Any reachable user-defined routine is conservatively incomplete: SECURITY
    // DEFINER and extension bodies cannot be authenticated by catalog flags.
    let routines=sqlx::query("SELECT EXISTS(SELECT 1 FROM unnest($1::bigint[]) x WHERE has_function_privilege(x::oid,p.oid,'EXECUTE')) AS executable FROM pg_catalog.pg_proc p JOIN pg_catalog.pg_namespace n ON n.oid=p.pronamespace WHERE n.nspname !~ '^pg_' AND n.nspname<>'information_schema' LIMIT 4097").bind(&reachable).fetch_all(&mut *conn).await.map_err(query_error)?;
    limited(routines.len(), 4096)?;
    if routines.iter().any(|p| p.get::<bool, _>("executable")) {
        out.incomplete();
    }
    Ok(())
}

#[derive(Debug, Eq, PartialEq, Ord, PartialOrd)]
struct ConstraintShape {
    kind: String,
    keys: Vec<i16>,
    target: String,
    target_keys: Vec<i16>,
    check: String,
}
fn normalize_check(s: &str) -> String {
    // Compare PostgreSQL16 canonical expression spelling, preserving parentheses,
    // casts, operator precedence and every quoted byte. Only exterior whitespace
    // is insignificant. A different equivalent spelling is conservatively denied.
    let mut out = String::new();
    let mut quoted = false;
    for c in s.chars() {
        if c == '\'' {
            quoted = !quoted;
            out.push(c);
        } else if quoted || !c.is_whitespace() {
            out.push(c);
        }
    }
    out
}

struct TableSpec {
    name: &'static str,
    columns: &'static [(&'static str, &'static str, i32, bool)],
    constraints: &'static [(
        &'static str,
        &'static [i16],
        &'static str,
        &'static [i16],
        &'static str,
    )],
}

// Owned facts, never a public expected-object list or a reusable positive proof.
struct ColumnFacts {
    name: String,
    type_name: String,
    type_schema: String,
    type_modifier: i32,
    not_null: bool,
    unsupported: bool,
}
struct TableFacts {
    columns: Vec<ColumnFacts>,
    constraints: Vec<ConstraintShape>,
    hazards: bool,
}
struct RelationFacts {
    schema: String,
    name: String,
    ordinary: bool,
    table: Option<TableFacts>,
}
struct CatalogFacts {
    relations: Vec<RelationFacts>,
    forbidden_extra: bool,
    public_declared: bool,
    bootstrap_exact: bool,
}
impl CatalogFacts {
    fn is_blank(&self) -> bool {
        self.relations.is_empty() && !self.forbidden_extra
    }
    fn standalone_complete(&self) -> bool {
        self.public_declared
            && !self.forbidden_extra
            && self.relations.len() == TABLES.len()
            && self
                .relations
                .iter()
                .all(|o| o.schema == "public" && TABLES.iter().any(|t| t.name == o.name))
    }
    fn phase0_exact(&self) -> bool {
        self.public_declared
            && TABLES.iter().all(|spec| {
                let mut matching = self
                    .relations
                    .iter()
                    .filter(|o| o.schema == "public" && o.name == spec.name);
                let Some(object) = matching.next() else {
                    return false;
                };
                matching.next().is_none()
                    && object.ordinary
                    && object
                        .table
                        .as_ref()
                        .is_some_and(|table| table_matches_spec(table, spec))
            })
    }
}

async fn collect_catalog(
    conn: &mut PgConnection,
    r: &InspectionRequest,
) -> Result<CatalogFacts, InspectionError> {
    let objects=sqlx::query("SELECT c.oid::bigint AS oid,c.relname::text AS name,n.nspname::text AS schema,c.relkind::text AS kind,c.relpersistence::text AS persistence,c.relrowsecurity,c.relforcerowsecurity,c.relispartition FROM pg_catalog.pg_class c JOIN pg_catalog.pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname !~ '^pg_' AND n.nspname<>'information_schema' AND c.relkind NOT IN ('i','I','t') LIMIT 4097").fetch_all(&mut *conn).await.map_err(query_error)?;
    limited(objects.len(), 4096)?;
    let extras=sqlx::query("SELECT (SELECT count(*) FROM (SELECT 1 FROM pg_catalog.pg_extension WHERE extname<>'plpgsql' LIMIT 257) x)::bigint AS extensions, (SELECT count(*) FROM (SELECT 1 FROM pg_catalog.pg_proc p JOIN pg_catalog.pg_namespace n ON n.oid=p.pronamespace WHERE n.nspname !~ '^pg_' AND n.nspname<>'information_schema' LIMIT 4097) x)::bigint AS routines, (SELECT count(*) FROM (SELECT 1 FROM pg_catalog.pg_type t JOIN pg_catalog.pg_namespace n ON n.oid=t.typnamespace WHERE n.nspname !~ '^pg_' AND n.nspname<>'information_schema' AND t.typrelid=0 AND t.typelem=0 LIMIT 257) x)::bigint AS types").fetch_one(&mut *conn).await.map_err(query_error)?;
    for (name, max) in [("extensions", 256), ("routines", 4096), ("types", 256)] {
        limited(extras.get::<i64, _>(name) as usize, max)?;
    }
    // Namespace-scoped objects without pg_class rows can also make a target
    // nonempty (for example an operator backed by an existing built-in function).
    // Never read FDW/subscription options or other credential-bearing columns.
    let other_objects = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM (         SELECT oprnamespace AS namespace FROM pg_catalog.pg_operator UNION ALL          SELECT collnamespace FROM pg_catalog.pg_collation UNION ALL          SELECT connamespace FROM pg_catalog.pg_conversion UNION ALL          SELECT cfgnamespace FROM pg_catalog.pg_ts_config UNION ALL          SELECT dictnamespace FROM pg_catalog.pg_ts_dict UNION ALL          SELECT prsnamespace FROM pg_catalog.pg_ts_parser UNION ALL          SELECT tmplnamespace FROM pg_catalog.pg_ts_template UNION ALL          SELECT opcnamespace FROM pg_catalog.pg_opclass UNION ALL          SELECT opfnamespace FROM pg_catalog.pg_opfamily) o          JOIN pg_catalog.pg_namespace n ON n.oid=o.namespace          WHERE n.nspname !~ '^pg_' AND n.nspname<>'information_schema')          OR EXISTS(SELECT 1 FROM pg_catalog.pg_foreign_data_wrapper)          OR EXISTS(SELECT 1 FROM pg_catalog.pg_foreign_server)          OR EXISTS(SELECT 1 FROM pg_catalog.pg_event_trigger)          OR EXISTS(SELECT 1 FROM pg_catalog.pg_publication)          OR EXISTS(SELECT oid FROM pg_catalog.pg_subscription)          OR EXISTS(SELECT 1 FROM pg_catalog.pg_language WHERE lanname NOT IN ('internal','c','sql','plpgsql'))"
    ).fetch_one(&mut *conn).await.map_err(query_error)?;
    let namespaces = sqlx::query_scalar::<_, String>("SELECT nspname::text FROM pg_catalog.pg_namespace WHERE nspname !~ '^pg_' AND nspname<>'information_schema' LIMIT 257")
        .fetch_all(&mut *conn).await.map_err(query_error)?;
    limited(namespaces.len(), 256)?;
    #[cfg(target_os = "linux")]
    let bootstrap_exact = if objects
        .iter()
        .any(|o| o.get::<String, _>("schema") == "identity_private")
        && objects.iter().any(|o| {
            o.get::<String, _>("schema") == "public"
                && o.get::<String, _>("name") == "schema_migrations"
        }) {
        observe_bootstrap_catalog(conn).await?
    } else {
        false
    };
    #[cfg(not(target_os = "linux"))]
    let bootstrap_exact = false;
    let undeclared_namespace = namespaces.iter().any(|n| {
        n != "public" && !r.schemas.contains(n) && !(bootstrap_exact && n == "identity_private")
    });
    let forbidden_extra = other_objects
        || undeclared_namespace
        || extras.get::<i64, _>("extensions") > 0
        || extras.get::<i64, _>("routines") != i64::from(bootstrap_exact)
        || extras.get::<i64, _>("types") > 0;
    let mut relations = Vec::with_capacity(objects.len());
    let mut catalog_bytes = 0usize;
    for object in objects {
        let kind: String = object.get("kind");
        let ordinary = kind == "r"
            && object.get::<String, _>("persistence") == "p"
            && !object.get::<bool, _>("relrowsecurity")
            && !object.get::<bool, _>("relforcerowsecurity")
            && !object.get::<bool, _>("relispartition");
        // Unsupported relation kinds are retained and cannot pass comparison.
        let table = if kind == "r" {
            Some(collect_table(conn, object.get("oid")).await?)
        } else {
            None
        };
        // Bound total retained facts as well as rows per catalog/table. String
        // expressions are capped in SQL before transfer; over-limit is denial.
        let bytes = table.as_ref().map_or(0, |t| {
            t.columns
                .iter()
                .map(|c| 128 + c.name.len() + c.type_name.len() + c.type_schema.len())
                .sum::<usize>()
                + t.constraints
                    .iter()
                    .map(|c| {
                        128 + c.kind.len()
                            + c.target.len()
                            + c.check.len()
                            + 2 * (c.keys.len() + c.target_keys.len())
                    })
                    .sum::<usize>()
        });
        catalog_bytes = catalog_bytes
            .checked_add(bytes + 256)
            .ok_or(InspectionError::ObservationLimit)?;
        limited(catalog_bytes, 16 * 1024 * 1024)?;
        relations.push(RelationFacts {
            schema: object.get("schema"),
            name: object.get("name"),
            ordinary,
            table,
        });
    }
    Ok(CatalogFacts {
        relations,
        forbidden_extra,
        public_declared: r.schemas.iter().any(|s| s == "public"),
        bootstrap_exact,
    })
}

async fn inspect_shape(
    conn: &mut PgConnection,
    r: &InspectionRequest,
    out: &mut DatabaseInspection,
) -> Result<(), InspectionError> {
    let facts = collect_catalog(conn, r).await?;
    if facts.is_blank() {
        out.state = DatabaseState::Blank;
        return Ok(());
    }
    // Preserve the public standalone exact-eight contract and early denial.
    if !facts.standalone_complete() {
        reject_catalog(out);
        return Ok(());
    }
    if !facts.phase0_exact() {
        reject_phase0(out);
        return Ok(());
    }
    read_marker(conn, r, out).await
}
fn reject_catalog(out: &mut DatabaseInspection) {
    out.state = DatabaseState::UnexpectedNonempty;
    out.issue(InspectionIssue::UnexpectedObjects);
    out.incomplete();
}
fn reject_phase0(out: &mut DatabaseInspection) {
    out.state = DatabaseState::UnexpectedNonempty;
    out.issue(InspectionIssue::InvalidPhase0Shape);
    out.incomplete();
}
async fn read_marker(
    conn: &mut PgConnection,
    r: &InspectionRequest,
    out: &mut DatabaseInspection,
) -> Result<(), InspectionError> {
    // Fixed qualified relation, never an interpolated name or caller view.
    let markers=sqlx::query("SELECT deployment_id::text AS deployment, phase0_checksum::text AS checksum,state::text AS state,version, isfinite(created_at) AS finite FROM public.bootstrap_metadata LIMIT 2").fetch_all(&mut *conn).await.map_err(query_error)?;
    if markers.is_empty() {
        out.issue(InspectionIssue::MissingMarker);
        return Ok(());
    }
    if markers.len() != 1 {
        out.issue(InspectionIssue::InvalidMarker);
        return Ok(());
    }
    let m = &markers[0];
    let deployment: String = m.get("deployment");
    let checksum: String = m.get("checksum");
    let state = match m.get::<String, _>("state").as_str() {
        "PHASE0_READY" => DatabaseState::Phase0Ready,
        "INSTALLED" => DatabaseState::Installed,
        "MIGRATING" => DatabaseState::Migrating,
        "READY" => DatabaseState::Ready,
        "RESTORE_LOCKED" => DatabaseState::RestoreLocked,
        _ => {
            out.issue(InspectionIssue::InvalidMarker);
            return Ok(());
        }
    };
    if deployment.is_empty()
        || deployment.chars().count() > 128
        || !hex(&checksum, 64)
        || m.get::<i64, _>("version") <= 0
        || !m.get::<bool, _>("finite")
    {
        out.issue(InspectionIssue::InvalidMarker);
        return Ok(());
    }
    out.deployment = if deployment == r.deployment {
        ObservationMatch::Matches
    } else {
        out.issue(InspectionIssue::DeploymentMismatch);
        ObservationMatch::Mismatch
    };
    // Bind recognition to this source's actual SQL bytes as well as the release
    // selector and stored marker. Equal caller/marker hashes alone prove nothing.
    out.checksum = if checksum == r.checksum && r.checksum == phase0_sha256() {
        ObservationMatch::Matches
    } else {
        out.issue(InspectionIssue::Phase0ChecksumMismatch);
        ObservationMatch::Mismatch
    };
    if out.deployment == ObservationMatch::Matches && out.checksum == ObservationMatch::Matches {
        out.state = state;
    }
    Ok(())
}

async fn collect_table(conn: &mut PgConnection, oid: i64) -> Result<TableFacts, InspectionError> {
    let columns=sqlx::query("SELECT a.attname::text AS name,t.typname::text AS type,n.nspname::text AS type_schema,a.atttypmod,a.attnotnull,a.atthasdef,a.attisdropped,a.attidentity::text AS identity,a.attgenerated::text AS generated,a.attcollation=t.typcollation AS default_collation FROM pg_catalog.pg_attribute a JOIN pg_catalog.pg_type t ON t.oid=a.atttypid JOIN pg_catalog.pg_namespace n ON n.oid=t.typnamespace WHERE a.attrelid=$1::bigint::oid AND a.attnum>0 ORDER BY a.attnum LIMIT 257").bind(oid).fetch_all(&mut *conn).await.map_err(query_error)?;
    limited(columns.len(), 256)?;
    let columns = columns
        .into_iter()
        .map(|c| ColumnFacts {
            name: c.get("name"),
            type_name: c.get("type"),
            type_schema: c.get("type_schema"),
            type_modifier: c.get("atttypmod"),
            not_null: c.get("attnotnull"),
            unsupported: c.get::<bool, _>("atthasdef")
                || c.get::<bool, _>("attisdropped")
                || !c.get::<bool, _>("default_collation")
                || !c.get::<String, _>("identity").is_empty()
                || !c.get::<String, _>("generated").is_empty(),
        })
        .collect();
    let constraints=sqlx::query("SELECT c.contype::text AS kind,c.conkey,c.confkey,COALESCE(t.relname::text,'') AS target,COALESCE(n.nspname::text,'') AS target_schema,left(COALESCE(pg_catalog.pg_get_expr(c.conbin,c.conrelid),''),8193) AS expression,c.convalidated,c.condeferrable,c.condeferred,c.confupdtype::text AS update_action,c.confdeltype::text AS delete_action,c.confmatchtype::text AS match FROM pg_catalog.pg_constraint c LEFT JOIN pg_catalog.pg_class t ON t.oid=c.confrelid LEFT JOIN pg_catalog.pg_namespace n ON n.oid=t.relnamespace WHERE c.conrelid=$1::bigint::oid LIMIT 257").bind(oid).fetch_all(&mut *conn).await.map_err(query_error)?;
    limited(constraints.len(), 256)?;
    let mut constraint_hazards = false;
    let mut shapes = Vec::with_capacity(constraints.len());
    for c in constraints {
        let kind: String = c.get("kind");
        constraint_hazards |= !c.get::<bool, _>("convalidated")
            || c.get::<bool, _>("condeferrable")
            || c.get::<bool, _>("condeferred")
            || (kind == "f"
                && (c.get::<String, _>("target_schema") != "public"
                    || c.get::<String, _>("update_action") != "a"
                    || c.get::<String, _>("delete_action") != "a"
                    || c.get::<String, _>("match") != "s"));
        let expression: String = c.get("expression");
        limited(expression.len(), 8192)?;
        shapes.push(ConstraintShape {
            kind,
            keys: c.get::<Option<Vec<i16>>, _>("conkey").unwrap_or_default(),
            target: c.get("target"),
            target_keys: c.get::<Option<Vec<i16>>, _>("confkey").unwrap_or_default(),
            check: normalize_check(&expression),
        });
    }
    shapes.sort();
    let hazards=sqlx::query("SELECT EXISTS(SELECT 1 FROM pg_catalog.pg_attribute WHERE attrelid=$1::bigint::oid AND attisdropped) OR EXISTS(SELECT 1 FROM pg_catalog.pg_trigger WHERE tgrelid=$1::bigint::oid AND NOT tgisinternal) OR EXISTS(SELECT 1 FROM pg_catalog.pg_inherits WHERE inhrelid=$1::bigint::oid OR inhparent=$1::bigint::oid) OR EXISTS(SELECT 1 FROM pg_catalog.pg_rewrite WHERE ev_class=$1::bigint::oid) OR EXISTS(SELECT 1 FROM pg_catalog.pg_index WHERE indrelid=$1::bigint::oid AND (NOT indisvalid OR NOT indisready OR NOT EXISTS(SELECT 1 FROM pg_catalog.pg_constraint c WHERE c.conindid=indexrelid AND c.conrelid=indrelid))) AS present").bind(oid).fetch_one(&mut *conn).await.map_err(query_error)?;
    Ok(TableFacts {
        columns,
        constraints: shapes,
        hazards: constraint_hazards || hazards.get::<bool, _>("present"),
    })
}
fn table_matches_spec(table: &TableFacts, spec: &TableSpec) -> bool {
    let mut expected: Vec<_> = spec
        .constraints
        .iter()
        .map(|(kind, keys, target, target_keys, check)| ConstraintShape {
            kind: kind.to_string(),
            keys: keys.to_vec(),
            target: target.to_string(),
            target_keys: target_keys.to_vec(),
            check: normalize_check(check),
        })
        .collect();
    expected.sort();
    table_matches_parts(table, spec.columns, &expected)
}
fn table_matches_parts(
    table: &TableFacts,
    columns: &[(&str, &str, i32, bool)],
    constraints: &[ConstraintShape],
) -> bool {
    !table.hazards
        && table.columns.len() == columns.len()
        && table.constraints == constraints
        && table.columns.iter().zip(columns).all(|(actual, expected)| {
            !actual.unsupported
                && actual.name == expected.0
                && actual.type_name == expected.1
                && actual.type_schema == "pg_catalog"
                && actual.type_modifier == expected.2
                && actual.not_null == expected.3
        })
}

/// Scope-bound captured observations. Base getters cannot prove catalog completeness.
#[cfg(target_os = "linux")]
pub(crate) struct CatalogObservation {
    binding: super::migration::ObservationBinding,
    base: DatabaseInspection,
    catalog: CatalogFacts,
    phase0_exact: bool,
}
#[cfg(target_os = "linux")]
impl CatalogObservation {
    pub(crate) fn phase0_exact(&self) -> bool {
        self.phase0_exact
    }
    pub(crate) fn is_blank(&self) -> bool {
        self.catalog.is_blank()
    }
    pub(crate) fn base_inspection(&self) -> &DatabaseInspection {
        &self.base
    }
}
#[cfg(target_os = "linux")]
pub(crate) async fn observe_in_scope(
    scope: &mut super::migration::SchemaObservation<'_>,
    request: &InspectionRequest,
) -> Result<CatalogObservation, InspectionError> {
    let binding = scope.binding();
    let conn = scope
        .connection_mut()
        .map_err(|_| InspectionError::ConnectionClosed)?;
    // The owner already fenced before BEGIN and selected the read-only snapshot.
    // No nested transaction, lock acquisition, new deadline or reconnection here.
    let mut base = observe_identity_privileges(conn, request).await?;
    let catalog = collect_catalog(conn, request).await?;
    let phase0_exact = catalog.phase0_exact();
    if catalog.is_blank() {
        base.state = DatabaseState::Blank;
    } else if !phase0_exact {
        reject_phase0(&mut base);
    } else {
        read_marker(conn, request, &mut base).await?;
    }
    // Additional-object completeness is deliberately deferred, NOT assigned to
    // base.privileges and later erased. Real privilege issues survive unchanged.
    Ok(CatalogObservation {
        binding,
        base,
        catalog,
        phase0_exact,
    })
}
#[cfg(target_os = "linux")]
pub(crate) fn validate_applied_catalog(
    scope: &super::migration::SchemaObservation<'_>,
    observation: CatalogObservation,
) -> Result<DatabaseInspection, InspectionError> {
    if !scope.matches_binding(&observation.binding) {
        return Err(InspectionError::InvalidRequest);
    }
    let prefix = scope
        .applied_prefix()
        .map_err(|_| InspectionError::InvalidRequest)?;
    let mut out = observation.base;
    let catalog = observation.catalog;
    if !observation.phase0_exact || !catalog.phase0_exact() {
        reject_phase0(&mut out);
        return Ok(out);
    }
    if prefix.has_bootstrap() != catalog.bootstrap_exact {
        reject_catalog(&mut out);
        return Ok(out);
    }
    let effects = prefix.tables();
    let private_count = if prefix.has_bootstrap() {
        BOOTSTRAP_TABLES.len()
    } else {
        0
    };
    let expected_count = TABLES
        .len()
        .checked_add(effects.len())
        .and_then(|n| n.checked_add(private_count))
        .ok_or(InspectionError::ObservationLimit)?;
    limited(expected_count, 4096)?;
    if catalog.forbidden_extra || catalog.relations.len() != expected_count {
        reject_catalog(&mut out);
        return Ok(out);
    }
    // Exact bijection; trusted byte-derived effects, never caller names/counts.
    let mut expected = std::collections::BTreeSet::new();
    for spec in TABLES {
        expected.insert(("public", spec.name));
    }
    if prefix.has_bootstrap() {
        // Every private object/column/constraint/index/function/trigger was
        // checked in the SAME fenced snapshot. Preserve the old exact public
        // bijection and include only these six canonical private relations.
        for name in BOOTSTRAP_TABLES {
            if !expected.insert(("identity_private", *name))
                || catalog
                    .relations
                    .iter()
                    .filter(|o| o.schema == "identity_private" && o.name == *name && o.ordinary)
                    .count()
                    != 1
            {
                reject_catalog(&mut out);
                return Ok(out);
            }
        }
    }
    for effect in effects {
        if effect.schema() != "public" || !expected.insert((effect.schema(), effect.name())) {
            reject_catalog(&mut out);
            return Ok(out);
        }
        let mut matches = catalog
            .relations
            .iter()
            .filter(|o| o.schema == effect.schema() && o.name == effect.name());
        let Some(object) = matches.next() else {
            reject_catalog(&mut out);
            return Ok(out);
        };
        if matches.next().is_some()
            || !object.ordinary
            || !object
                .table
                .as_ref()
                .is_some_and(|table| applied_table_matches(table, effect))
        {
            reject_catalog(&mut out);
            return Ok(out);
        }
    }
    if catalog
        .relations
        .iter()
        .any(|o| !expected.contains(&(o.schema.as_str(), o.name.as_str())))
    {
        reject_catalog(&mut out);
    }
    // Success changes NO base issue, profile assessment, marker or admission.
    Ok(out)
}
#[cfg(target_os = "linux")]
fn applied_table_matches(
    table: &TableFacts,
    effect: &super::migration::AppliedTableEffect,
) -> bool {
    use super::migration::AppliedColumnType;
    if effect.columns().is_empty() || effect.columns().len() > 256 {
        return false;
    }
    let mut names = std::collections::BTreeSet::new();
    let mut keys = Vec::new();
    let mut columns = Vec::with_capacity(effect.columns().len());
    for (i, c) in effect.columns().iter().enumerate() {
        if !names.insert(c.name()) || c.name().is_empty() || c.name().len() > 63 {
            return false;
        }
        let pg_type = match c.column_type() {
            AppliedColumnType::BigInt => "int8",
            AppliedColumnType::Integer => "int4",
            AppliedColumnType::Text => "text",
            AppliedColumnType::Boolean => "bool",
        };
        if c.primary_key() {
            keys.push((i + 1) as i16);
        }
        columns.push((c.name(), pg_type, -1, c.not_null() || c.primary_key()));
    }
    // Current grammar supports inline PK, not a newly invented composite PK.
    if keys.len() > 1 {
        return false;
    }
    let constraints = if keys.is_empty() {
        Vec::new()
    } else {
        vec![ConstraintShape {
            kind: "p".into(),
            keys,
            target: String::new(),
            target_keys: Vec::new(),
            check: String::new(),
        }]
    };
    table_matches_parts(table, &columns, &constraints)
}

// Fixed private catalogue component derived from the exact EMPTY new DDL on
// PG16.8 with search_path=pg_catalog. It is not an applied ledger, runtime
// authority or extensible SQL parser. A payload change requires regenerating
// this paired literal; unknown catalogues and object kinds continue to deny.
#[cfg(target_os = "linux")]
const BOOTSTRAP_TABLES: &[&str] = &[
    "bootstrap_telegram_context",
    "bootstrap_telegram_admission",
    "bootstrap_receipt",
    "bootstrap_assertion_use",
    "bootstrap_session_consume",
    "bootstrap_source_mutation",
];
#[cfg(target_os = "linux")]
const BOOTSTRAP_CATALOG_SQL: &str = r#"WITH n AS (SELECT oid FROM pg_catalog.pg_namespace WHERE nspname='identity_private'), facts AS (
 SELECT jsonb_build_array('relation',c.relname,c.relkind,c.relpersistence,c.relrowsecurity,c.relforcerowsecurity,c.relispartition,c.relreplident,c.reloptions,c.reltablespace,am.amname)::text AS line
 FROM pg_catalog.pg_class c JOIN n ON n.oid=c.relnamespace LEFT JOIN pg_catalog.pg_am am ON am.oid=c.relam WHERE c.relkind NOT IN ('i','I','t')
 UNION ALL
 SELECT jsonb_build_array('column',c.relname,a.attnum,a.attname,tn.nspname,t.typname,a.atttypmod,a.attnotnull,a.attisdropped,a.attgenerated,a.attidentity,a.attstorage,a.attcompression,a.attstattarget,a.atthasmissing,cn.nspname,coll.collname,pg_catalog.pg_get_expr(d.adbin,d.adrelid,false))::text
 FROM pg_catalog.pg_class c JOIN n ON n.oid=c.relnamespace JOIN pg_catalog.pg_attribute a ON a.attrelid=c.oid AND a.attnum>0 JOIN pg_catalog.pg_type t ON t.oid=a.atttypid JOIN pg_catalog.pg_namespace tn ON tn.oid=t.typnamespace LEFT JOIN pg_catalog.pg_attrdef d ON d.adrelid=c.oid AND d.adnum=a.attnum LEFT JOIN pg_catalog.pg_collation coll ON coll.oid=a.attcollation LEFT JOIN pg_catalog.pg_namespace cn ON cn.oid=coll.collnamespace WHERE c.relkind='r'
 UNION ALL
 SELECT jsonb_build_array('constraint',c.relname,k.conname,k.contype,k.convalidated,k.condeferrable,k.condeferred,k.conislocal,k.connoinherit,pg_catalog.pg_get_constraintdef(k.oid,false))::text
 FROM pg_catalog.pg_constraint k JOIN pg_catalog.pg_class c ON c.oid=k.conrelid JOIN n ON n.oid=c.relnamespace
 UNION ALL
 SELECT jsonb_build_array('index',c.relname,i.indisunique,i.indisprimary,i.indisexclusion,i.indisvalid,i.indisready,i.indislive,pg_catalog.pg_get_indexdef(c.oid,0,false))::text
 FROM pg_catalog.pg_index i JOIN pg_catalog.pg_class c ON c.oid=i.indexrelid JOIN n ON n.oid=c.relnamespace
 UNION ALL
 SELECT jsonb_build_array('trigger',c.relname,t.tgisinternal,CASE WHEN t.tgisinternal THEN k.conname ELSE t.tgname END,t.tgtype,t.tgenabled,pn.nspname,p.proname,CASE WHEN t.tgisinternal THEN NULL ELSE pg_catalog.pg_get_triggerdef(t.oid,false) END)::text
 FROM pg_catalog.pg_trigger t JOIN pg_catalog.pg_class c ON c.oid=t.tgrelid JOIN n ON n.oid=c.relnamespace LEFT JOIN pg_catalog.pg_constraint k ON k.oid=t.tgconstraint JOIN pg_catalog.pg_proc p ON p.oid=t.tgfoid JOIN pg_catalog.pg_namespace pn ON pn.oid=p.pronamespace
 UNION ALL
 SELECT jsonb_build_array('routine',p.proname,p.prokind,CASE WHEN p.prokind IN ('f','p') THEN pg_catalog.pg_get_functiondef(p.oid) ELSE 'UNSUPPORTED' END)::text FROM pg_catalog.pg_proc p JOIN n ON n.oid=p.pronamespace
) SELECT left(line,16385) FROM facts ORDER BY line COLLATE "C" LIMIT 2049"#;
#[cfg(target_os = "linux")]
const BOOTSTRAP_SQL_HASH: &str = "6dcb14af8c8ce1d55e30011073ad0e39cea5bb0f3a5e6a35a5b76c3e25588a39";
#[cfg(target_os = "linux")]
const BOOTSTRAP_CATALOG_HASH: &str =
    "a32a3d62e8b21fa15b2d16cda51af0e9c1d43bf2a550be971b87ef5df12e5858";

#[cfg(target_os = "linux")]
pub(crate) async fn observe_bootstrap_catalog(
    conn: &mut PgConnection,
) -> Result<bool, InspectionError> {
    use crate::identity::bootstrap_storage::{MIGRATION_SQL, SCHEMA_CHECK};
    if format!("{:x}", Sha256::digest(MIGRATION_SQL.as_bytes())) != BOOTSTRAP_SQL_HASH {
        return Ok(false);
    }
    let gate = sqlx::query_scalar::<_, bool>(SCHEMA_CHECK)
        .bind(BOOTSTRAP_SQL_HASH)
        .fetch_one(&mut *conn)
        .await
        .map_err(query_error)?;
    if !gate {
        return Ok(false);
    }
    // Deparser output is relative to search_path. Preserve the caller's setting
    // (maintenance/public or fenced observation/pg_catalog) inside its same TX.
    let previous: String = sqlx::query_scalar("SELECT pg_catalog.current_setting('search_path')")
        .fetch_one(&mut *conn)
        .await
        .map_err(query_error)?;
    sqlx::query("SELECT pg_catalog.set_config('search_path','pg_catalog',true)")
        .execute(&mut *conn)
        .await
        .map_err(query_error)?;
    let result = sqlx::query_scalar::<_, String>(BOOTSTRAP_CATALOG_SQL)
        .fetch_all(&mut *conn)
        .await;
    sqlx::query("SELECT pg_catalog.set_config('search_path',$1,true)")
        .bind(previous)
        .execute(&mut *conn)
        .await
        .map_err(query_error)?;
    let facts = result.map_err(query_error)?;
    limited(facts.len(), 2048)?;
    let mut digest = Sha256::new();
    let mut total = 0usize;
    for fact in facts {
        limited(fact.len(), 16384)?;
        total = total
            .checked_add(fact.len())
            .ok_or(InspectionError::ObservationLimit)?;
        limited(total, 1024 * 1024)?;
        digest.update((fact.len() as u64).to_be_bytes());
        digest.update(fact.as_bytes());
    }
    // Functions must also have private ownership/execution grants. Runtime role
    // provisioning is external; PUBLIC access and foreign owners never pass.
    let private_functions = sqlx::query_scalar::<_,bool>("SELECT NOT EXISTS(SELECT 1 FROM pg_catalog.pg_proc p JOIN pg_catalog.pg_namespace n ON n.oid=p.pronamespace CROSS JOIN LATERAL pg_catalog.aclexplode(COALESCE(p.proacl,pg_catalog.acldefault('f',p.proowner))) a WHERE n.nspname='identity_private' AND (a.grantee=0 OR p.proowner<>n.nspowner))")
        .fetch_one(&mut *conn).await.map_err(query_error)?;
    Ok(private_functions && format!("{:x}", digest.finalize()) == BOOTSTRAP_CATALOG_HASH)
}

// Generated mechanically from the frozen literal phase0 block; no DB authority.
const TABLES: &[TableSpec] = &[
    TableSpec {
        name: "schema_migrations",
        columns: &[
            ("version", "int8", -1, true),
            ("checksum", "bpchar", 68, true),
            ("release_id", "varchar", 132, true),
            ("started_at", "timestamptz", -1, true),
            ("finished_at", "timestamptz", -1, false),
            ("status", "text", -1, true),
        ],
        constraints: &[
            ("p", &[1], "", &[], ""),
            ("c", &[1], "", &[], "(version > 0)"),
            (
                "c",
                &[6],
                "",
                &[],
                "(status = ANY (ARRAY['APPLIED'::text, 'IN_PROGRESS'::text]))",
            ),
        ],
    },
    TableSpec {
        name: "bootstrap_metadata",
        columns: &[
            ("deployment_id", "varchar", 132, true),
            ("phase0_checksum", "bpchar", 68, true),
            ("state", "text", -1, true),
            ("version", "int8", -1, true),
            ("created_at", "timestamptz", -1, true),
        ],
        constraints: &[
            ("p", &[1], "", &[], ""),
            (
                "c",
                &[3],
                "",
                &[],
                "(state = ANY (ARRAY['PHASE0_READY'::text, 'INSTALLED'::text, 'MIGRATING'::text, 'READY'::text, 'RESTORE_LOCKED'::text]))",
            ),
            ("c", &[4], "", &[], "(version > 0)"),
        ],
    },
    TableSpec {
        name: "installation_permit_consumption",
        columns: &[
            ("permit_id", "varchar", 132, true),
            ("deployment_id", "varchar", 132, true),
            ("config_digest", "bpchar", 68, true),
            ("release_manifest_sha256", "bpchar", 68, true),
            ("release_authorization_sha256", "bpchar", 68, true),
            ("migration_target", "int8", -1, true),
            ("migration_plan_sha256", "bpchar", 68, true),
            ("phase0_checksum", "bpchar", 68, true),
            ("source_tree", "bpchar", 44, true),
            ("issuer_id", "varchar", 132, true),
            ("key_id", "varchar", 132, true),
            ("consumed_at", "timestamptz", -1, true),
            ("permit_expires_at", "timestamptz", -1, true),
            ("receipt_id", "varchar", 132, true),
        ],
        constraints: &[
            ("p", &[1], "", &[], ""),
            ("u", &[2], "", &[], ""),
            ("f", &[2], "bootstrap_metadata", &[1], ""),
            ("c", &[6], "", &[], "(migration_target > 0)"),
            ("u", &[14], "", &[], ""),
        ],
    },
    TableSpec {
        name: "config_revision",
        columns: &[
            ("deployment_id", "varchar", 132, true),
            ("version", "int8", -1, true),
            ("expected_parent", "int8", -1, true),
            ("digest", "bpchar", 68, true),
            ("normalized_config", "jsonb", -1, true),
            ("case_id", "varchar", 132, false),
            ("actor_ref", "varchar", 132, false),
            ("installation_receipt_id", "varchar", 132, false),
            ("created_at", "timestamptz", -1, true),
            ("status", "text", -1, true),
        ],
        constraints: &[
            ("f", &[1], "bootstrap_metadata", &[1], ""),
            ("c", &[2], "", &[], "(version > 0)"),
            ("c", &[3], "", &[], "(expected_parent >= 0)"),
            (
                "c",
                &[10],
                "",
                &[],
                "(status = ANY (ARRAY['VALIDATED'::text, 'PENDING_RESTART'::text, 'ACTIVE'::text, 'REJECTED'::text]))",
            ),
            ("p", &[1, 2], "", &[], ""),
            (
                "c",
                &[7, 6, 8],
                "",
                &[],
                "(((actor_ref IS NOT NULL) AND (case_id IS NOT NULL)) OR (installation_receipt_id IS NOT NULL))",
            ),
        ],
    },
    TableSpec {
        name: "active_config",
        columns: &[
            ("deployment_id", "varchar", 132, true),
            ("version", "int8", -1, true),
            ("generation", "int8", -1, true),
        ],
        constraints: &[
            ("p", &[1], "", &[], ""),
            ("f", &[1], "bootstrap_metadata", &[1], ""),
            ("c", &[3], "", &[], "(generation > 0)"),
            ("f", &[1, 2], "config_revision", &[1, 2], ""),
        ],
    },
    TableSpec {
        name: "process_config_application",
        columns: &[
            ("deployment_id", "varchar", 132, true),
            ("process_instance_id", "varchar", 132, true),
            ("applied_version", "int8", -1, true),
            ("mode", "text", -1, true),
            ("release_id", "varchar", 132, true),
            ("heartbeat_at", "timestamptz", -1, true),
            ("readiness", "text", -1, true),
        ],
        constraints: &[
            (
                "c",
                &[4],
                "",
                &[],
                "(mode = ANY (ARRAY['ingress'::text, 'worker'::text, 'all'::text, 'op-auth'::text]))",
            ),
            (
                "c",
                &[7],
                "",
                &[],
                "(readiness = ANY (ARRAY['READY'::text, 'NOT_READY'::text, 'DRAINING'::text]))",
            ),
            ("p", &[1, 2], "", &[], ""),
            ("f", &[1, 3], "config_revision", &[1, 2], ""),
        ],
    },
    TableSpec {
        name: "config_audit",
        columns: &[
            ("audit_id", "varchar", 132, true),
            ("deployment_id", "varchar", 132, true),
            ("config_version", "int8", -1, true),
            ("digest", "bpchar", 68, true),
            ("authority_ref", "varchar", 132, true),
            ("action", "text", -1, true),
            ("occurred_at", "timestamptz", -1, true),
        ],
        constraints: &[
            ("p", &[1], "", &[], ""),
            ("f", &[2, 3], "config_revision", &[1, 2], ""),
        ],
    },
    TableSpec {
        name: "crypto_key_generation",
        columns: &[
            ("key_id", "varchar", 132, true),
            ("deployment_id", "varchar", 132, true),
            ("key_role", "text", -1, true),
            ("generation", "int8", -1, true),
            ("purpose", "text", -1, true),
            ("secret_ref", "varchar", 260, true),
            ("status", "text", -1, true),
            ("created_at", "timestamptz", -1, true),
        ],
        constraints: &[
            ("p", &[1], "", &[], ""),
            (
                "c",
                &[3],
                "",
                &[],
                "(key_role = ANY (ARRAY['WRAP_ONLY'::text, 'PRODUCT_DEK'::text]))",
            ),
            ("c", &[4], "", &[], "(generation > 0)"),
            (
                "c",
                &[5],
                "",
                &[],
                "(purpose = ANY (ARRAY['KEY_WRAP'::text, 'SECRET'::text, 'BACKUP'::text]))",
            ),
            (
                "c",
                &[7],
                "",
                &[],
                "(status = ANY (ARRAY['ACTIVE'::text, 'RETIRED'::text, 'REVOKED'::text]))",
            ),
            ("u", &[2, 5, 4], "", &[], ""),
        ],
    },
];
#[cfg(test)]
#[path = "inspection_tests.rs"]
mod tests;
