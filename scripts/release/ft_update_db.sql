-- FUNCTIONAL_TEST only. From the verified scripts/release directory, use a
-- dedicated psql -X connection as a maintenance role able to transfer ownership
-- from genezis_runtime to genezis_ft. Do not use --single-transaction.
-- psql -X -d genezis_ft -v ft_action=check   -f ft_update_db.sql  (rollback)
-- psql -X -d genezis_ft -v ft_action=prepare -f ft_update_db.sql  (old Core compatible)
-- After switching to the fixed Core and draining old processes ONLY:
-- psql -X -d genezis_ft -v ft_action=cutover -f ft_update_db.sql
-- Run cutover again to recheck. No deployment or Core version is inferred.
-- Before prepare retain a verified database backup and ACL/schema dump.
-- Failure closes this connection and rolls back all changes in that invocation.
-- For application rollback before cutover retain additive objects and data.
-- After cutover never restart the old Core with reduced ACLs. Roll back to a
-- compatible fixed build or restore the pre-switch backup in isolation and
-- reconcile subsequent writes before switching. Never regrant exceptions here.
\set ON_ERROR_STOP on
\if :{?ft_action}
\else
\set ft_action check
\endif
BEGIN;
SET LOCAL search_path = pg_catalog,pg_temp;
SET LOCAL lock_timeout = '5s';
SELECT set_config('ft.update_action', :'ft_action', true) AS action \gset
SELECT pg_advisory_xact_lock(731805,5);
DO $$
BEGIN
 IF current_database()<>'genezis_ft' OR current_user='genezis_runtime'
    OR current_setting('ft.update_action') NOT IN ('prepare','check','cutover')
    OR NOT EXISTS (SELECT FROM pg_roles WHERE rolname='genezis_runtime' AND NOT rolsuper)
    OR NOT EXISTS (SELECT FROM pg_namespace WHERE nspname='dev10_identity'
                   AND nspowner='genezis_ft'::regrole)
 THEN RAISE EXCEPTION 'FT_UPDATE_SCOPE'; END IF;
 IF (SELECT count(*) FROM public.bootstrap_metadata b JOIN public.active_config a USING(deployment_id)
     JOIN public.config_revision c ON c.deployment_id=a.deployment_id AND c.version=a.version
     WHERE b.state='INSTALLED' AND c.status='ACTIVE'
       AND c.normalized_config->>'environment'='pilot')<>1
    OR (SELECT array_agg(version::bigint ORDER BY version) FROM public.schema_migrations
        WHERE status='APPLIED' AND finished_at IS NOT NULL) IS DISTINCT FROM ARRAY[1,2,3]::bigint[]
    OR (SELECT count(*) FROM public.schema_migrations)<>3
 THEN RAISE EXCEPTION 'FT_UPDATE_BASE'; END IF;
 IF EXISTS (SELECT FROM pg_class WHERE relnamespace='dev10_identity'::regnamespace
    AND relowner='genezis_runtime'::regrole AND relkind NOT IN ('i','I')
    AND relname<>'telegram_application')
    OR EXISTS (SELECT FROM pg_proc WHERE pronamespace='dev10_identity'::regnamespace
               AND proowner='genezis_runtime'::regrole)
    OR EXISTS (SELECT FROM pg_type WHERE typnamespace='dev10_identity'::regnamespace
               AND typowner='genezis_runtime'::regrole AND typname NOT IN ('telegram_application','_telegram_application'))
 THEN RAISE EXCEPTION 'FT_REVIEW_RUNTIME_OWNED_OBJECTS'; END IF;
END $$;

-- Load local SQL as data. Preserve dollar-quoted function bodies and remove
-- only the standalone transaction wrappers so both installers commit together.
CREATE TEMP TABLE ft_source(n bigint GENERATED ALWAYS AS IDENTITY,line text) ON COMMIT DROP;
\copy ft_source(line) FROM 'ft_platform_admin.sql' WITH (FORMAT csv, DELIMITER E'\x01', QUOTE E'\x02')
CREATE TEMP TABLE ft_registry(n bigint GENERATED ALWAYS AS IDENTITY,line text) ON COMMIT DROP;
\copy ft_registry(line) FROM 'ft_telegram_application_v1.sql' WITH (FORMAT csv, DELIMITER E'\x01', QUOTE E'\x02')
DO $$
BEGIN
 IF (SELECT count(*) FROM ft_source WHERE line='BEGIN;')<>2 OR
    (SELECT count(*) FROM ft_source WHERE line='COMMIT;')<>2
 THEN RAISE EXCEPTION 'FT_INSTALLER_LAYOUT'; END IF;
END $$;
SET LOCAL ROLE genezis_ft;
\ir ft_telegram_application_v1.sql
RESET ROLE;
LOCK TABLE dev10_identity.telegram_application IN ACCESS EXCLUSIVE MODE;
-- Compare actual tables to fresh definitions, including CHECK, PK, FK and UNIQUE.
-- The reference schema and its objects never survive the savepoint.
SAVEPOINT reference_shapes;
CREATE SCHEMA ft_shape_reference;
DO $$
DECLARE
 pair text[];
 rel regclass;
 signatures jsonb[];
 shape jsonb;
BEGIN
 EXECUTE replace((SELECT string_agg(line,E'\n' ORDER BY n) FROM ft_registry),
                 'dev10_identity.telegram_application','ft_shape_reference.telegram_application');
 EXECUTE replace((SELECT string_agg(line,E'\n' ORDER BY n) FROM ft_source
                  WHERE n>=(SELECT min(n) FROM ft_source WHERE line LIKE 'CREATE TABLE ft_platform.admin %') AND n<(SELECT min(n) FROM ft_source WHERE line LIKE 'CREATE OR REPLACE FUNCTION%')),
                 'ft_platform.','ft_shape_reference.');
 FOREACH pair SLICE 1 IN ARRAY ARRAY[['dev10_identity','telegram_application'],['ft_platform','admin'],['ft_platform','audit']]
 LOOP
   IF to_regnamespace(pair[1]) IS NULL THEN CONTINUE; END IF;
   signatures:=ARRAY[]::jsonb[];
   FOREACH rel IN ARRAY ARRAY[format('%I.%I',pair[1],pair[2])::regclass,
                              format('ft_shape_reference.%I',pair[2])::regclass]
   LOOP
     IF NOT EXISTS(SELECT FROM pg_class WHERE oid=rel AND relkind='r' AND NOT relrowsecurity
       AND relpersistence='p' AND (relowner='genezis_ft'::regrole OR relnamespace='ft_shape_reference'::regnamespace
         OR (pair[2]='telegram_application' AND relowner='genezis_runtime'::regrole)))
       OR EXISTS(SELECT FROM pg_trigger WHERE tgrelid=rel AND NOT tgisinternal)
       OR EXISTS(SELECT FROM pg_attrdef WHERE adrelid=rel AND pair[2]<>'audit')
     THEN RAISE EXCEPTION 'FT_UNEXPECTED_RELATION %',rel; END IF;
     SELECT jsonb_build_array(
       (SELECT jsonb_agg(jsonb_build_array(attname,atttypid,atttypmod,attnotnull,attidentity,attgenerated,
          pg_get_expr(adbin,adrelid)) ORDER BY attnum)
        FROM pg_attribute LEFT JOIN pg_attrdef ON adrelid=attrelid AND adnum=attnum
        WHERE attrelid=rel AND attnum>0 AND NOT attisdropped),
       (SELECT jsonb_agg(pg_get_constraintdef(oid) ORDER BY pg_get_constraintdef(oid))
        FROM pg_constraint WHERE conrelid=rel AND convalidated)) INTO shape;
     signatures:=array_append(signatures,shape);
   END LOOP;
   IF signatures[1] IS DISTINCT FROM signatures[2] THEN RAISE EXCEPTION 'FT_SHAPE_MISMATCH %',pair[2]; END IF;
 END LOOP;
END $$;
ROLLBACK TO reference_shapes;

ALTER TABLE dev10_identity.telegram_application OWNER TO genezis_ft;
SET LOCAL ROLE genezis_ft;
REVOKE ALL ON dev10_identity.telegram_application FROM PUBLIC,genezis_runtime;
GRANT SELECT,INSERT,UPDATE(claimed_owner_subject_id,claimed_session_id,owner_receipt_id)
 ON dev10_identity.telegram_application TO genezis_runtime;
RESET ROLE;
DO $$
DECLARE ddl text;
BEGIN
 SELECT string_agg(line,E'\n' ORDER BY n) INTO ddl FROM ft_source
 WHERE line NOT IN ('BEGIN;','COMMIT;') AND
 (to_regnamespace('ft_platform') IS NULL OR n >= (SELECT min(n) FROM ft_source WHERE line LIKE 'CREATE OR REPLACE FUNCTION%'));
 IF EXISTS(SELECT FROM pg_namespace WHERE nspname='ft_platform' AND nspowner<>'genezis_ft'::regrole)
 THEN RAISE EXCEPTION 'FT_ADMIN_OWNER'; END IF;
 SET LOCAL ROLE genezis_ft;
 EXECUTE ddl;
 RESET ROLE;
END $$;

DO $$
BEGIN
 IF current_setting('ft.update_action')<>'prepare' THEN
   REVOKE CREATE ON SCHEMA dev10_identity FROM genezis_runtime;
   REVOKE UPDATE(created_at) ON dev10_identity.session_receipt FROM genezis_runtime;
   IF has_schema_privilege('genezis_runtime','dev10_identity','CREATE')
      OR has_any_column_privilege('genezis_runtime','dev10_identity.session_receipt','UPDATE')
   THEN RAISE EXCEPTION 'FT_TEMPORARY_RIGHTS_REMAIN'; END IF;
 END IF;
 IF has_schema_privilege('genezis_runtime','ft_platform','CREATE')
    OR has_any_column_privilege('genezis_runtime','ft_platform.audit','UPDATE')
    OR has_table_privilege('genezis_runtime','ft_platform.audit','DELETE,TRUNCATE')
    OR has_table_privilege('genezis_runtime','dev10_identity.telegram_application','DELETE,TRUNCATE')
    OR EXISTS(SELECT FROM pg_attribute WHERE attrelid='dev10_identity.telegram_application'::regclass
       AND attnum>0 AND NOT attisdropped AND
       has_column_privilege('genezis_runtime',attrelid,attnum,'UPDATE') IS DISTINCT FROM
       (attname IN ('claimed_owner_subject_id','claimed_session_id','owner_receipt_id')))
 THEN RAISE EXCEPTION 'FT_RUNTIME_ACL_INVALID'; END IF;
END $$;
SET LOCAL ROLE genezis_runtime;
SELECT id FROM dev10_identity.telegram_application WHERE false FOR UPDATE;
SELECT session_id FROM dev10_identity.session_receipt WHERE false;
SELECT subject_id FROM ft_platform.admin WHERE false FOR SHARE;
SELECT seq FROM ft_platform.audit WHERE false;
SELECT payload FROM dev11_mfa.state WHERE false FOR UPDATE;
DO $$
BEGIN
 IF ft_platform.browse(NULL,NULL,'{"operation":"projects"}') IS DISTINCT FROM 'denied'
 THEN RAISE EXCEPTION 'FT_SESSION_GATE_FAILED'; END IF;
END $$;
RESET ROLE;
SELECT :'ft_action'='check' AS dry_run \gset
\if :dry_run
ROLLBACK;
\else
COMMIT;
\endif
