#!/usr/bin/env bash
# CI: run as an unprivileged user with PostgreSQL 16 installed.
# Optional PG16_BIN and PSQL point to local executables only.
set -euo pipefail
umask 077
cd -- "$(dirname -- "$0")"
bin=${PG16_BIN:-/usr/lib/postgresql/16/bin}
client=${PSQL:-$bin/psql}
[[ $EUID != 0 && -x $client && $("$bin/postgres" --version) == *" 16."* ]]
tmp=$(mktemp -d /tmp/ft-update.XXXXXXXX)
data=$tmp/data
clean=(env -i PATH=/usr/bin:/bin LC_ALL=C)
cleanup() {
  if [[ -f $data/postmaster.pid ]]; then
    "${clean[@]}" "$bin/pg_ctl" -D "$data" -m immediate -w stop >/dev/null || exit 1
  fi
  rm -rf -- "$tmp"
}
trap cleanup EXIT
trap 'exit 1' INT TERM HUP
"${clean[@]}" "$bin/initdb" -D "$data" -U maintenance -E UTF8 --locale=C --auth-local=trust --auth-host=reject >/dev/null
"${clean[@]}" "$bin/pg_ctl" -D "$data" -l "$tmp/server.log" -o "-k $tmp -p 55481 -c listen_addresses='' -c jit=off" -w start >/dev/null
sql() {
  "${clean[@]}" "$client" -X -w -qAt -v ON_ERROR_STOP=1 -h "$tmp" -p 55481 -U maintenance "$@"
}
db() { sql -d genezis_ft "$@"; }
sql -d postgres <<'SQL'
CREATE ROLE genezis_ft;
CREATE ROLE genezis_runtime LOGIN;
CREATE DATABASE genezis_ft OWNER genezis_ft;
SQL
db <<'SQL'
SET ROLE genezis_ft;
\i ../../migrations/phase0.sql
\i ../../docs/development/DEV-10/migrations/001_isolated_identity_session.sql
\i ../../docs/development/DEV-11/migrations/001_isolated_mfa.sql
INSERT INTO bootstrap_metadata VALUES ('ft','a','INSTALLED',1,now());
INSERT INTO schema_migrations SELECT n,'b','fixture',now(),now(),'APPLIED' FROM generate_series(1,3) n;
INSERT INTO installation_permit_consumption VALUES
 ('permit','ft','a','b','c',3,'d','e','f','issuer','key',now(),now()+interval '1 hour','install');
INSERT INTO config_revision VALUES ('ft',1,0,'a','{"environment":"pilot"}',NULL,NULL,'install',now(),'ACTIVE');
INSERT INTO active_config VALUES ('ft',1,1);
INSERT INTO dev11_mfa.state VALUES ('isolated-functional',1,'{}');
GRANT USAGE ON SCHEMA dev11_mfa TO genezis_runtime;
GRANT SELECT,UPDATE ON dev11_mfa.state TO genezis_runtime;
GRANT USAGE,CREATE ON SCHEMA dev10_identity TO genezis_runtime;
GRANT SELECT,INSERT ON ALL TABLES IN SCHEMA dev10_identity TO genezis_runtime;
-- PostgreSQL requires column UPDATE for native identity row locks and dispatch FOR SHARE.
GRANT UPDATE(updated_at) ON dev10_identity.internal_identity,dev10_identity.provider_binding TO genezis_runtime;
GRANT UPDATE(created_at) ON dev10_identity.session_receipt TO genezis_runtime;
SET ROLE genezis_runtime;
\i ft_telegram_application_v1.sql
INSERT INTO dev10_identity.internal_identity
 SELECT 'subj-tg-'||n,1,to_timestamp(1700000000.875+n),now(),'ESTABLISHED',1 FROM generate_series(1,2) n;
INSERT INTO dev10_identity.provider_binding
 SELECT 'binding-'||n,1,now(),now(),'subj-tg-'||n,'TELEGRAM','bot',n::text,now(),'VERIFIED'
 FROM generate_series(1,2) n;
INSERT INTO dev10_identity.session
 -- browse() excludes the current partial second. Seed completed activity even on fast runners.
 SELECT 's'||n,1,now()-interval '5 seconds',now()-interval '5 seconds',NULL,'subj-tg-'||n,'bot',1,now()+interval '1 hour','ACTIVE',
 'GLOBAL_OWNER','subj-tg-'||n,'STANDARD',NULL,now(),now()+interval '1 hour',900,
 CASE WHEN n=1 THEN 'PRIVILEGED' ELSE 'MEMBER' END,'test-access-'||n,'test-refresh-'||n,
 1,1,1,1,1,'BOT_BINDING','telegram-platform-binding' FROM generate_series(1,2) n;
INSERT INTO dev10_identity.session_receipt VALUES
 ('receipt','telegram.webapp.establish.v1','subj-tg-1','s1',1,1,1,repeat('a',64),repeat('b',64),'{}',now());
INSERT INTO dev10_identity.session_audit VALUES
 ('audit','receipt','telegram.webapp.establish.v1','subj-tg-1','s1',1,1,'dev10.session.mutated.v1',now());
INSERT INTO dev10_identity.telegram_application VALUES
 ('telegram-platform-binding','bot','https://fixture.invalid','1',1,true,'subj-tg-1','s1','receipt');
SQL
snapshot() {
  db <<'SQL'
SELECT to_jsonb(t) FROM dev10_identity.telegram_application t;
SELECT to_jsonb(t) FROM dev10_identity.session t ORDER BY id;
SELECT to_jsonb(t) FROM dev10_identity.session_receipt t;
SELECT to_jsonb(t) FROM dev10_identity.session_audit t;
SELECT to_jsonb(t) FROM installation_permit_consumption t;
SELECT to_jsonb(t) FROM active_config t;
SQL
}
rights() {
  db <<'SQL'
SELECT pg_get_userbyid(relowner),has_schema_privilege('genezis_runtime','dev10_identity','CREATE'),
 has_any_column_privilege('genezis_runtime','dev10_identity.session_receipt','UPDATE'),
 to_regnamespace('ft_platform') IS NOT NULL
 FROM pg_class WHERE oid='dev10_identity.telegram_application'::regclass;
SQL
}
update_db() {
  db -v ft_action="$1" -f ft_update_db.sql >/dev/null
  [[ $(snapshot) == "$baseline" && $(rights) == "$2" ]]
}
baseline=$(snapshot)
[[ -n $baseline && $(rights) == 'genezis_runtime|t|t|f' ]]
update_db check 'genezis_runtime|t|t|f'
update_db prepare 'genezis_ft|t|t|t'
# Force a late ACL failure after both REVOKEs. Neither may persist.
db -c 'GRANT UPDATE(created_at) ON dev10_identity.session_receipt TO PUBLIC'
if db -v ft_action=cutover -f ft_update_db.sql >"$tmp/failure" 2>&1; then exit 1; fi
grep -q FT_TEMPORARY_RIGHTS_REMAIN "$tmp/failure"
db -c 'REVOKE UPDATE(created_at) ON dev10_identity.session_receipt FROM PUBLIC'
[[ $(rights) == 'genezis_ft|t|t|t' && $(snapshot) == "$baseline" ]]
update_db cutover 'genezis_ft|f|f|t'
db <<'SQL'
SET ROLE genezis_runtime;
DO $$
BEGIN
 IF ft_platform.dispatch('s1'::text,'1'::text,'{"operation":"context"}'::jsonb)::jsonb->>'global_owner' IS DISTINCT FROM 'true'
 OR ft_platform.dispatch('s2','1','{"operation":"list"}') IS DISTINCT FROM 'denied'
 OR ft_platform.dispatch('s1','2','{"operation":"context"}') IS DISTINCT FROM 'denied'
 THEN RAISE EXCEPTION 'dispatch gate'; END IF;
 IF ft_platform.dispatch('s2','1','{"operation":"overview"}') IS DISTINCT FROM 'denied'
 OR ft_platform.browse('s2','1','{"operation":"users"}') IS DISTINCT FROM 'denied'
 THEN RAISE EXCEPTION 'member sees platform data'; END IF;
 IF (ft_platform.dispatch('s1','1','{"operation":"overview"}')::jsonb
         @> '{"verified_users":2,"active_admins":0,"active_projects":0,"resources":0}') IS NOT TRUE
 OR (ft_platform.browse('s1','1','{"operation":"users","limit":1}')::jsonb
         @> '{"total":2,"next_offset":1,"items":[{"subject_id":"subj-tg-1","global_owner":true}]}') IS NOT TRUE
 THEN RAISE EXCEPTION 'owner overview or first user page'; END IF;
 IF ft_platform.browse('s2','1','{"operation":"users","user_window":"active","period_days":7}') IS DISTINCT FROM 'denied'
 OR (ft_platform.browse('s1','1','{"operation":"users","user_window":"active","period_days":7,"offset":1,"limit":10}')::jsonb
     @> '{"user_window":"active","period_days":7,"total":2,"items":[{"subject_id":"subj-tg-2"}]}') IS NOT TRUE
 OR (ft_platform.browse('s1','1','{"operation":"users","user_window":"new","period_days":1,"limit":10}')::jsonb
     @> '{"user_window":"new","period_days":1,"total":0,"items":[]}') IS NOT TRUE
 THEN RAISE EXCEPTION 'registry window or permission mismatch'; END IF;
 IF ft_platform.dispatch('s1','1','{"operation":"grant","request_id":"g","target_id":"subj-tg-2","expected_version":0,"rights":["registry.read"]}')::jsonb->>'status' IS DISTINCT FROM 'active'
 THEN RAISE EXCEPTION 'grant'; END IF;
 IF (ft_platform.dispatch('s1','1','{"operation":"audit"}')::jsonb
     @> '[{"operation":"grant","actor":"subj-tg-1","target":"subj-tg-2","previous":null,
           "result":{"subject_id":"subj-tg-2","status":"active","version":1}}]') IS NOT TRUE
 THEN RAISE EXCEPTION 'first grant must have a null previous record'; END IF;
 IF (ft_platform.dispatch('s2','1','{"operation":"overview"}')::jsonb
         @> '{"verified_users":2,"active_admins":1}') IS NOT TRUE
 OR (ft_platform.browse('s2','1','{"operation":"users","q":"subj-tg-2"}')::jsonb
         @> '{"total":1,"next_offset":null,"items":[{"subject_id":"subj-tg-2","global_owner":false,"admin_status":"active","version":1}]}') IS NOT TRUE
 OR ft_platform.browse('s2','1','{"operation":"timeline","project_id":"test"}') IS DISTINCT FROM 'denied'
 THEN RAISE EXCEPTION 'registry.read projection or audit gate'; END IF;
 UPDATE dev11_mfa.state SET payload='{
   "project_team":{"projects":{"a":{"id":"a","created_at":42,"owner_subject_id":"subj-tg-2"},
     "b":{"id":"b","created_at":43},"bad":{"id":"bad","owner_subject_id":"subj-tg-1"}}},
   "authority":{"projects":{"a":{"id":"a","owner_subject_id":"subj-tg-1"},
     "b":{"id":"b","owner_subject_id":"subj-tg-2"},"bad":{"id":"other","owner_subject_id":"subj-tg-1"},
     "ft-project-new":{"id":"ft-project-new","owner_subject_id":"subj-tg-1","ownership_epoch":1,"status":"STAGED"}}},
   "ux_home":{"projects":{"ft-project-new":{"project_id":"ft-project-new","state":"STAGED","community_id":"c"}},
     "communities":{"c":{"tenant_id":"ft-project-new"}}},
   "ft_projects":{"owners":{"subj-tg-1":{"progress":{"ft-project-new":{"ownership_epoch":1}}}}}
 }' WHERE id='isolated-functional';
 IF (ft_platform.browse('s2','1','{"operation":"users"}')::jsonb @>
     '{"items":[{"subject_id":"subj-tg-1","registered_at":1700000001,"owned_projects":2},
                {"subject_id":"subj-tg-2","registered_at":1700000002,"owned_projects":1}]}') IS NOT TRUE
 OR (ft_platform.browse('s2','1','{"operation":"projects","owner_subject_id":"subj-tg-1","limit":1,"offset":1}')::jsonb
     @> '{"total":2,"next_offset":null,"items":[{"project_id":"ft-project-new","owner_subject_id":"subj-tg-1",
          "created_at":null,"activated_at":null}]}') IS NOT TRUE
 OR (ft_platform.browse('s2','1','{"operation":"projects"}')::jsonb
     @> '{"total":4,"items":[{"project_id":"bad","owner_subject_id":null},{"project_id":"a","owner_subject_id":"subj-tg-1"}]}') IS NOT TRUE
 OR (ft_platform.browse('s2','1','{"operation":"projects","owner_subject_id":"subj-tg"}')::jsonb->>'total') IS DISTINCT FROM '0'
 THEN RAISE EXCEPTION 'user registration or project ownership'; END IF;
 IF ft_platform.browse('s2','1','{"operation":"users","owner_subject_id":"x"}') IS DISTINCT FROM 'denied'
 OR ft_platform.browse('s2','1','{"operation":"projects","owner_subject_id":null}') IS DISTINCT FROM 'denied'
 OR ft_platform.browse('s2','1','{"operation":"projects","owner_subject_id":""}') IS DISTINCT FROM 'denied'
 OR ft_platform.dispatch('s1','1','{"operation":"context","owner_subject_id":"x"}') IS DISTINCT FROM 'denied'
 THEN RAISE EXCEPTION 'invalid owner filter'; END IF;
 BEGIN
   UPDATE dev10_identity.session_receipt SET created_at=now();
   RAISE EXCEPTION 'receipt writable';
 EXCEPTION WHEN insufficient_privilege THEN NULL;
 END;
END $$;
SQL
update_db cutover 'genezis_ft|f|f|t'
update_db check 'genezis_ft|f|f|t'
[[ $(db -c "SET ROLE genezis_runtime; SELECT jsonb_array_length(ft_platform.dispatch('s2','1','{\"operation\":\"list\"}')::jsonb->'admins'),count(*) FROM ft_platform.audit") == '1|1' ]]
db <<'SQL'
BEGIN;
-- Model a pre-upgrade event in the disposable cluster only.
INSERT INTO ft_platform.audit(actor,request_id,operation,target,previous,result)
 SELECT actor,'legacy','grant',target,'{"subject_id":null,"rights":null,"status":null,"version":null}',result
 FROM ft_platform.audit WHERE request_id='g' AND previous IS NULL;
SET LOCAL ROLE genezis_runtime;
DO $$
BEGIN
 IF ft_platform.dispatch('s1','1','{"operation":"suspend","request_id":"s","target_id":"subj-tg-2","expected_version":1}')::jsonb->>'status'
    IS DISTINCT FROM 'suspended' THEN RAISE EXCEPTION 'suspension'; END IF;
 IF (ft_platform.dispatch('s1','1','{"operation":"audit"}')::jsonb @>
     '[{"request_id":"legacy","previous":null},{"request_id":"s","previous":{"status":"active","version":1},"result":{"version":2}}]') IS NOT TRUE
 OR NOT EXISTS (SELECT FROM ft_platform.audit WHERE request_id='legacy' AND jsonb_typeof(previous)='object')
 THEN RAISE EXCEPTION 'legacy projection or nonempty history'; END IF;
END $$;
ROLLBACK;

-- Operational review must require a current grant and an independent event.
BEGIN;
INSERT INTO ft_platform.audit(actor,request_id,operation,target,previous,result)
 VALUES ('fixture-a','independent-review','grant','fixture-b',NULL,'{}');
SET LOCAL ROLE genezis_runtime;
DO $review$
DECLARE
 ev bigint := (SELECT seq FROM ft_platform.audit WHERE request_id='independent-review');
 own_event bigint := (SELECT seq FROM ft_platform.audit WHERE request_id='g');
 request jsonb := jsonb_build_object('operation','review','event_seq',ev,'request_id','review-1');
BEGIN
 IF ft_platform.dispatch('s2','1',request) IS DISTINCT FROM 'denied'
 THEN RAISE EXCEPTION 'unexpected review capability'; END IF;
 IF (ft_platform.dispatch('s1','1','{"operation":"change","request_id":"review-grant","target_id":"subj-tg-2","expected_version":1,"rights":["registry.read","audit.read","audit.review"]}')::jsonb->'rights' ? 'audit.review') IS NOT TRUE
 THEN RAISE EXCEPTION 'review grant not applied'; END IF;
 IF ft_platform.dispatch('s2','1',request || jsonb_build_object('event_seq',own_event)) IS DISTINCT FROM 'conflict'
 THEN RAISE EXCEPTION 'cannot review own grant'; END IF;
 IF ft_platform.dispatch('s2','1',request)::jsonb->>'reviewer' IS DISTINCT FROM 'subj-tg-2'
 THEN RAISE EXCEPTION 'independent review failed'; END IF;
END $review$;
ROLLBACK;
SQL
echo FT_UPDATE_DB_PG16_OK
