-- FUNCTIONAL_TEST only. Apply once as migration owner after dev10 identity.
BEGIN;
CREATE SCHEMA ft_platform;
REVOKE ALL ON SCHEMA ft_platform FROM PUBLIC;
CREATE TABLE ft_platform.admin (
 subject_id varchar(128) PRIMARY KEY REFERENCES dev10_identity.internal_identity(id),
 rights text[] NOT NULL CHECK (cardinality(rights) BETWEEN 1 AND 2
   AND rights <@ ARRAY['registry.read','audit.read']::text[]),
 status text NOT NULL CHECK(status IN ('active','suspended','revoked')),
 version bigint NOT NULL CHECK(version>0)
);
CREATE TABLE ft_platform.audit (
 seq bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
 actor text NOT NULL, request_id text NOT NULL, operation text NOT NULL,
 target text NOT NULL, previous jsonb, result jsonb NOT NULL,
 occurred_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(actor,request_id)
);
-- Parameters sid and owner_pin come exclusively from the authenticated server.
-- Existing S1 registry: replace both functions, retaining grants and tables.
-- Mirror native current_telegram_session's subject consistency check only
-- after verified provider lookup. A subject string alone grants nothing.
CREATE OR REPLACE FUNCTION ft_platform.verified_users(bot text)
RETURNS TABLE(subject_id text, external_id text)
LANGUAGE sql STABLE SECURITY INVOKER SET search_path=pg_catalog AS $$
 SELECT identity_id::text,provider_subject FROM (
   SELECT b.identity_id,b.provider_subject,
          count(*) OVER (PARTITION BY b.identity_id) AS bindings,
          count(*) OVER (PARTITION BY b.provider_subject) AS identities
   FROM dev10_identity.provider_binding b
   JOIN dev10_identity.internal_identity i ON i.id=b.identity_id AND i.state='ESTABLISHED'
   WHERE b.audience=bot AND b.provider='TELEGRAM' AND b.state='VERIFIED'
 ) verified WHERE bindings=1 AND identities=1 AND provider_subject ~ '^[1-9][0-9]{0,19}$'
 AND identity_id='subj-tg-'||provider_subject
$$;
REVOKE ALL ON FUNCTION ft_platform.verified_users(text) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION ft_platform.verified_users(text) TO genezis_runtime;
-- Shared projection for list and counters. Native IDs take precedence.
-- An attached draft remains in storage but is no longer a distinct project.
CREATE OR REPLACE FUNCTION ft_platform.project_rows(doc jsonb)
RETURNS TABLE(project_id text, p jsonb)
LANGUAGE sql IMMUTABLE SECURITY INVOKER SET search_path=pg_catalog AS $$
 SELECT n.key,jsonb_build_object('name',n.value->>'name','status',n.value->>'status',
   'version',n.value->'version','created_at',n.value->'created_at','activated_at',n.value->'activated_at')
 FROM jsonb_each(doc#>'{project_team,projects}') n WHERE n.key=n.value->>'id'
 UNION ALL
 SELECT a.key,jsonb_build_object('name',h.home->>'name','status','STAGED','version',a.value->'version')
 FROM jsonb_each(doc#>'{authority,projects}') a
 CROSS JOIN LATERAL (SELECT doc#>ARRAY['ux_home','projects',a.key] AS home) h
 WHERE a.key LIKE 'ft-project-%' AND a.key=a.value->>'id' AND a.value->>'status'='STAGED'
   AND h.home->>'project_id'=a.key AND h.home->>'state'='STAGED'
   AND doc#>>ARRAY['ux_home','communities',h.home->>'community_id','tenant_id']=a.key
   AND doc#>>ARRAY['ft_projects','owners',a.value->>'owner_subject_id','progress',a.key,'ownership_epoch']
       =a.value->>'ownership_epoch'
   AND NOT (coalesce(doc#>'{project_team,projects}','{}') ? a.key)
   AND NOT (coalesce(doc#>'{ft_projects,activated}','{}') ? a.key)
$$;
REVOKE ALL ON FUNCTION ft_platform.project_rows(jsonb) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION ft_platform.project_rows(jsonb) TO genezis_runtime;

-- Keep the original registry shape for existing installations and ft_update_db.
CREATE TABLE IF NOT EXISTS ft_platform.review_access (
 subject_id varchar(128) PRIMARY KEY REFERENCES ft_platform.admin(subject_id),
 enabled boolean NOT NULL
);
CREATE TABLE IF NOT EXISTS ft_platform.audit_review (
 event_seq bigint PRIMARY KEY REFERENCES ft_platform.audit(seq),
 reviewer text NOT NULL, request_id text NOT NULL,
 reviewed_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(reviewer,request_id)
);
REVOKE ALL ON ft_platform.review_access, ft_platform.audit_review FROM PUBLIC;
GRANT SELECT,INSERT,UPDATE ON ft_platform.review_access TO genezis_runtime;
GRANT SELECT,INSERT ON ft_platform.audit_review TO genezis_runtime;

CREATE OR REPLACE FUNCTION ft_platform.dispatch(sid text, owner_pin text, req jsonb)
RETURNS text LANGUAGE plpgsql SECURITY INVOKER SET search_path=pg_catalog AS $$
DECLARE
 actor_id text;
 owner_id text;
 bot text;
 op text := req->>'operation';
 target_id text := req->>'target_id';
 rid text := req->>'request_id';
 caps text[];
 prior ft_platform.admin;
 updated ft_platform.admin;
 answer jsonb;
BEGIN
 IF req ? 'owner_subject_id' THEN RETURN 'denied'; END IF;
 SELECT s.subject_id,a.claimed_owner_subject_id,a.bot_id INTO STRICT actor_id,owner_id,bot
 FROM dev10_identity.session s
 JOIN dev10_identity.telegram_application a ON a.id=s.audience_binding_id AND a.bot_id=s.audience
 JOIN dev10_identity.internal_identity i ON i.id=s.subject_id AND i.identity_epoch=s.identity_epoch
 JOIN dev10_identity.provider_binding b ON b.identity_id=i.id AND b.audience=a.bot_id
 WHERE s.id=sid AND s.state='ACTIVE' AND s.purpose='STANDARD'
 AND s.expires_at>clock_timestamp() AND s.hard_expires_at>clock_timestamp()
 AND s.last_activity_at+s.inactivity_seconds*interval '1 second'>clock_timestamp()
 AND a.id='telegram-platform-binding' AND a.enabled AND a.configured_owner_id=owner_pin
 AND a.claimed_owner_subject_id IS NOT NULL AND a.owner_receipt_id IS NOT NULL
 AND i.state='ESTABLISHED' AND b.provider='TELEGRAM' AND b.state='VERIFIED'
 AND ((s.subject_id=a.claimed_owner_subject_id)=(b.provider_subject=owner_pin))
 FOR UPDATE OF a;
 IF NOT EXISTS(SELECT FROM ft_platform.verified_users(bot) WHERE subject_id=actor_id)
    OR NOT EXISTS(SELECT FROM ft_platform.verified_users(bot) WHERE subject_id=owner_id AND external_id=owner_pin)
 THEN RETURN 'denied'; END IF;
 IF actor_id=owner_id THEN
   caps:=ARRAY['registry.read','audit.read','audit.review','registry.manage'];
 ELSE
   SELECT rights INTO caps FROM ft_platform.admin WHERE subject_id=actor_id AND status='active' FOR SHARE;
   IF 'audit.read'=ANY(caps) AND EXISTS(SELECT FROM ft_platform.review_access WHERE subject_id=actor_id AND enabled) THEN
     caps:=array_append(caps,'audit.review');
   END IF;
 END IF;
 IF op='context' THEN
   RETURN jsonb_build_object('subject_id',actor_id,'global_owner',actor_id=owner_id,
     'rights',coalesce(caps,ARRAY[]::text[]))::text;
 ELSIF op='permissions' AND cardinality(caps)>0 THEN
   answer:=jsonb_build_object('effective',caps,'owner_only',ARRAY['registry.manage'],
     'assignable',CASE WHEN actor_id=owner_id THEN ARRAY['registry.read','audit.read','audit.review'] ELSE ARRAY[]::text[] END);
 ELSIF op='overview' AND 'registry.read'=ANY(caps) THEN
   SELECT jsonb_build_object(
    'verified_users',(SELECT count(*) FROM ft_platform.verified_users(bot)),
    'active_admins',(SELECT count(*) FROM ft_platform.admin WHERE status='active'),
    'suspended_admins',(SELECT count(*) FROM ft_platform.admin WHERE status='suspended'),
    'revoked_admins',(SELECT count(*) FROM ft_platform.admin WHERE status='revoked'),
    'active_projects',(SELECT count(*) FROM ft_platform.project_rows(payload) WHERE p->>'status'='ACTIVE'),
    'staged_projects',(SELECT count(*) FROM ft_platform.project_rows(payload) WHERE p->>'status'='STAGED'),
    'resources',(SELECT count(*) FROM jsonb_each(payload#>'{management_ops,resources}')),
    'operations',(SELECT count(*) FROM jsonb_each(payload#>'{management_ops,operations}'))
   ) INTO STRICT answer FROM dev11_mfa.state WHERE id='isolated-functional';
 ELSIF op='list' AND 'registry.read'=ANY(caps) THEN
   SELECT jsonb_build_object('owner_id',owner_id,'admins',coalesce(jsonb_agg(to_jsonb(d) ||
     CASE WHEN x.enabled THEN jsonb_build_object('rights',array_append(d.rights,'audit.review')) ELSE '{}'::jsonb END
     ORDER BY d.subject_id),'[]'))
   INTO answer FROM ft_platform.admin d LEFT JOIN ft_platform.review_access x USING(subject_id);
 ELSIF op='review' AND 'audit.read'=ANY(caps) AND 'audit.review'=ANY(caps) THEN
   INSERT INTO ft_platform.audit_review(event_seq,reviewer,request_id)
   SELECT seq,actor_id,rid FROM ft_platform.audit
   WHERE seq=(req->>'event_seq')::bigint AND actor<>actor_id AND target<>actor_id
   ON CONFLICT DO NOTHING RETURNING jsonb_build_object('event_seq',event_seq,'reviewer',reviewer) INTO answer;
   IF NOT FOUND THEN RETURN 'conflict'; END IF;
 ELSIF op='audit' AND 'audit.read'=ANY(caps) THEN
   SELECT coalesce(jsonb_agg(to_jsonb(e) ORDER BY seq DESC),'[]') INTO answer
   FROM (SELECT seq,actor,request_id,operation,target,
           (SELECT reviewer FROM ft_platform.audit_review WHERE event_seq=seq) AS reviewer,
           -- Old first grants stored a row of nulls after SELECT INTO found no admin.
           CASE WHEN operation='grant' AND result->>'version'='1'
                     AND previous='{"subject_id":null,"rights":null,"status":null,"version":null}'::jsonb
                THEN NULL ELSE previous END AS previous,
           result,occurred_at
         FROM ft_platform.audit WHERE seq<coalesce((req->>'before')::bigint,9223372036854775807)
         ORDER BY seq DESC LIMIT 100) e;
 ELSIF actor_id=owner_id AND op IN ('grant','change','suspend','resume','revoke') AND target_id<>owner_id THEN
   IF EXISTS(SELECT FROM ft_platform.audit WHERE actor=actor_id AND request_id=rid) THEN RETURN 'conflict'; END IF;
   SELECT * INTO prior FROM ft_platform.admin WHERE subject_id=target_id FOR UPDATE;
   IF coalesce(prior.version,0) IS DISTINCT FROM (req->>'expected_version')::bigint THEN RETURN 'conflict'; END IF;
   IF target_id=actor_id OR EXISTS(SELECT FROM dev10_identity.provider_binding
      WHERE identity_id=target_id AND audience=bot AND provider='TELEGRAM' AND provider_subject=owner_pin)
   THEN RETURN 'denied'; END IF;
   IF op IN ('grant','change','resume') AND NOT EXISTS(
     SELECT FROM ft_platform.verified_users(bot) WHERE subject_id=target_id AND external_id<>owner_pin
   ) THEN RETURN 'denied'; END IF;
   IF op IN ('grant','change','resume') AND NOT EXISTS(
     SELECT FROM dev10_identity.internal_identity i JOIN dev10_identity.provider_binding b ON i.id=b.identity_id
     WHERE i.id=target_id AND i.state='ESTABLISHED' AND b.audience=bot AND b.provider='TELEGRAM'
     AND b.state='VERIFIED' AND b.provider_subject<>owner_pin FOR SHARE OF i,b
   ) THEN RETURN 'denied'; END IF;
   IF (op='grant' AND coalesce(prior.status,'revoked')<>'revoked')
      OR (op IN ('change','suspend') AND prior.status IS DISTINCT FROM 'active')
      OR (op='resume' AND prior.status IS DISTINCT FROM 'suspended')
      OR (op='revoke' AND (prior.status IS NULL OR prior.status='revoked')) THEN RETURN 'conflict'; END IF;
   IF EXISTS(SELECT FROM ft_platform.review_access WHERE subject_id=target_id AND enabled) THEN
     prior.rights:=array_append(prior.rights,'audit.review');
   END IF;
   IF op IN ('grant','change') THEN
     IF req->'rights' ? 'audit.review' AND NOT (req->'rights' ? 'audit.read') THEN RETURN 'denied'; END IF;
   END IF;
   INSERT INTO ft_platform.admin VALUES(target_id,
     array_remove(CASE WHEN op IN ('grant','change') THEN ARRAY(SELECT jsonb_array_elements_text(req->'rights')) ELSE prior.rights END,'audit.review'),
     CASE op WHEN 'suspend' THEN 'suspended' WHEN 'revoke' THEN 'revoked' ELSE 'active' END,
     coalesce(prior.version,0)+1)
   ON CONFLICT(subject_id) DO UPDATE SET rights=excluded.rights,status=excluded.status,version=excluded.version
   RETURNING * INTO updated;
   IF op IN ('grant','change') THEN
     INSERT INTO ft_platform.review_access VALUES(target_id,req->'rights' ? 'audit.review')
     ON CONFLICT(subject_id) DO UPDATE SET enabled=excluded.enabled;
   END IF;
   IF EXISTS(SELECT FROM ft_platform.review_access WHERE subject_id=target_id AND enabled) THEN
     updated.rights:=array_append(updated.rights,'audit.review');
   END IF;
   answer:=to_jsonb(updated);
   INSERT INTO ft_platform.audit(actor,request_id,operation,target,previous,result)
   VALUES(actor_id,rid,op,target_id,CASE WHEN prior.subject_id IS NOT NULL THEN to_jsonb(prior) END,answer);
 ELSE RETURN 'denied';
 END IF;
 RETURN answer::text;
EXCEPTION WHEN no_data_found OR too_many_rows THEN RETURN 'denied';
END $$;
REVOKE ALL ON FUNCTION ft_platform.dispatch(text,text,jsonb) FROM PUBLIC;
GRANT USAGE ON SCHEMA ft_platform TO genezis_runtime;
GRANT SELECT,INSERT,UPDATE ON ft_platform.admin TO genezis_runtime;
GRANT SELECT,INSERT ON ft_platform.audit TO genezis_runtime;
GRANT EXECUTE ON FUNCTION ft_platform.dispatch(text,text,jsonb) TO genezis_runtime;
COMMIT;

-- S1 iteration 2. Existing installations apply only this transaction.
BEGIN;
-- R83: retain only changes to the platform-wide distinct member count.
-- Same active intersection as overview_metrics. No identities in history.
CREATE TABLE IF NOT EXISTS ft_platform.member_history (
 observed_at timestamptz PRIMARY KEY, members bigint CHECK (members >= 0)
);
REVOKE ALL ON ft_platform.member_history FROM PUBLIC;
GRANT SELECT ON ft_platform.member_history TO genezis_runtime;
CREATE OR REPLACE FUNCTION ft_platform.member_count(doc jsonb) RETURNS bigint
LANGUAGE sql IMMUTABLE SET search_path=pg_catalog AS $$
 WITH active AS (
  SELECT key FROM jsonb_each(doc#>'{authority,projects}')
  WHERE key=value->>'id' AND value->>'status'='ACTIVE'
    AND doc#>>ARRAY['project_team','projects',key,'id']=key
 )
 SELECT CASE WHEN EXISTS (SELECT FROM active)
   THEN count(DISTINCT value->>'subject_id') END
 FROM jsonb_each(doc#>'{authority,memberships}')
 WHERE value->>'status'='ACTIVE' AND value->>'subject_id'<>''
   AND value->>'project_id' IN (SELECT key FROM active)
$$;
REVOKE ALL ON FUNCTION ft_platform.member_count(jsonb) FROM PUBLIC;
CREATE OR REPLACE FUNCTION ft_platform.observe_members() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path=pg_catalog AS $$
DECLARE n bigint;
BEGIN
 IF NEW.id <> 'isolated-functional' THEN RETURN NULL; END IF;
 IF TG_OP='UPDATE' AND NEW.payload#>'{authority,memberships}' IS NOT DISTINCT FROM OLD.payload#>'{authority,memberships}'
   AND NEW.payload#>'{authority,projects}' IS NOT DISTINCT FROM OLD.payload#>'{authority,projects}'
   AND NEW.payload#>'{project_team,projects}' IS NOT DISTINCT FROM OLD.payload#>'{project_team,projects}'
 THEN RETURN NULL; END IF;
 n:=ft_platform.member_count(NEW.payload);
 IF TG_OP='INSERT' OR n IS DISTINCT FROM
    (SELECT members FROM ft_platform.member_history ORDER BY observed_at DESC LIMIT 1)
 THEN INSERT INTO ft_platform.member_history VALUES(clock_timestamp(),n); END IF;
 RETURN NULL;
END $$;
REVOKE ALL ON FUNCTION ft_platform.observe_members() FROM PUBLIC;
DROP TRIGGER IF EXISTS ft_member_history ON dev11_mfa.state;
CREATE TRIGGER ft_member_history AFTER INSERT OR UPDATE OF payload ON dev11_mfa.state
FOR EACH ROW EXECUTE FUNCTION ft_platform.observe_members();
INSERT INTO ft_platform.member_history
 SELECT clock_timestamp(),ft_platform.member_count(payload)
 FROM dev11_mfa.state WHERE id='isolated-functional'
 AND NOT EXISTS (SELECT FROM ft_platform.member_history);

CREATE OR REPLACE FUNCTION ft_platform.browse(sid text, owner_pin text, req jsonb)
RETURNS text LANGUAGE plpgsql SECURITY INVOKER SET search_path=pg_catalog AS $$
DECLARE
 op text := req->>'operation';
 pid text := req->>'project_id';
 needle text := lower(btrim(coalesce(req->>'q','')));
 page_size integer := coalesce((req->>'limit')::integer,25);
 skip_rows bigint := coalesce((req->>'offset')::bigint,0);
 user_window text := req->>'user_window';
 window_start timestamptz;
 window_end timestamptz := date_trunc('second',statement_timestamp());
 ctx text;
 caps jsonb;
 snapshot jsonb;
 result text;
BEGIN
 -- Reuse the locked session, current owner binding and live registry decision.
 ctx:=ft_platform.dispatch(sid,owner_pin,'{"operation":"context"}'::jsonb);
 IF ctx='denied' THEN RETURN 'denied'; END IF;
 caps:=ctx::jsonb->'rights';
 IF (caps ? 'registry.read') IS NOT TRUE OR
    (req ? 'owner_subject_id' AND (op <> 'projects' OR jsonb_typeof(req->'owner_subject_id') <> 'string'
      OR length(req->>'owner_subject_id') NOT BETWEEN 1 AND 128 OR req->>'owner_subject_id' ~ '[[:cntrl:]]')) OR
    (req ? 'project_status' AND (op <> 'projects'
      OR coalesce(req->>'project_status','') NOT IN ('ACTIVE','STAGED'))) OR
    (op='timeline' AND (caps ? 'audit.read') IS NOT TRUE) OR
    op IS NULL OR op NOT IN ('projects','resources','timeline','users') OR
    (op IN ('resources','timeline') AND coalesce(pid,'')='') OR (op='users' AND pid IS NOT NULL) OR length(needle)>128 OR
    page_size NOT BETWEEN 1 AND 100 OR skip_rows NOT BETWEEN 0 AND 4294967295
 THEN RETURN 'denied'; END IF;
 IF req ?| ARRAY['user_window','period_days','from_secs','until_secs'] THEN
   IF op <> 'users' OR coalesce(user_window,'') NOT IN ('new','active') OR needle <> ''
   THEN RETURN 'denied'; END IF;
   IF req ? 'period_days' THEN
     IF req ?| ARRAY['from_secs','until_secs'] OR coalesce(req->>'period_days','') NOT IN ('1','7','30')
     THEN RETURN 'denied'; END IF;
     window_start := window_end - (req->>'period_days')::integer * interval '24 hours';
   ELSE
     IF coalesce(req->>'from_secs','') !~ '^[0-9]{1,12}$'
       OR coalesce(req->>'until_secs','') !~ '^[0-9]{1,12}$' THEN RETURN 'denied'; END IF;
     window_start := to_timestamp((req->>'from_secs')::bigint);
     window_end := to_timestamp((req->>'until_secs')::bigint);
     IF window_start >= window_end OR window_end > statement_timestamp() THEN RETURN 'denied'; END IF;
   END IF;
 END IF;
 SELECT payload INTO STRICT snapshot FROM dev11_mfa.state
 WHERE id='isolated-functional' FOR SHARE;

 WITH linked AS (
   SELECT r.project_id,r.p,
     CASE WHEN a.item->>'id'=r.project_id AND jsonb_typeof(a.item->'owner_subject_id')='string'
          THEN a.item->>'owner_subject_id' END AS current_owner
   FROM ft_platform.project_rows(snapshot) r
   CROSS JOIN LATERAL (SELECT snapshot#>ARRAY['authority','projects',r.project_id] AS item) a
   WHERE op IN ('users','projects')
 ), counts AS (
   SELECT current_owner,count(*) AS owned FROM linked
   WHERE op='users' AND current_owner IS NOT NULL GROUP BY current_owner
 ), projects AS (
   SELECT project_id,p,current_owner FROM linked
   WHERE op='projects' AND (pid IS NULL OR project_id=pid)
     AND (NOT (req ? 'project_status') OR p->>'status'=req->>'project_status')
     AND (NOT (req ? 'owner_subject_id') OR current_owner=req->>'owner_subject_id')
   UNION ALL
   SELECT key,value,NULL::text FROM jsonb_each(snapshot#>'{project_team,projects}')
   WHERE op IN ('resources','timeline') AND key=pid AND key=value->>'id'
 ), visible AS (
   SELECT project_id AS item_id, (p->>'created_at')::bigint AS ts,
     jsonb_build_object('project_id',project_id,'name',p->>'name','status',p->>'status',
       'owner_subject_id',current_owner,'version',p->'version','created_at',p->'created_at','activated_at',p->'activated_at') AS item
   FROM projects WHERE op='projects'
   UNION ALL
   SELECT r.key,(r.value->>'created_at_secs')::bigint,
     jsonb_build_object('project_id',project_id,'resource_id',r.key,'name',r.value->>'name',
       'resource_type',r.value->>'resource_type','state',r.value->>'state','version',r.value->'version',
       'created_at',r.value->'created_at_secs','updated_at',r.value->'updated_at_secs')
   FROM projects JOIN jsonb_each(snapshot#>'{management_ops,resources}') r
     ON r.value->>'tenant_id'=project_id
   WHERE op='resources' AND r.key=r.value->>'resource_id'
   UNION ALL
   SELECT e.key,(e.value->>'created_at_secs')::bigint,
     jsonb_build_object('project_id',project_id,'event_id',e.key,'resource_id',e.value->>'resource_id',
       'command_id',e.value->>'command_id','state',e.value->>'state','created_at',e.value->'created_at_secs')
   FROM projects JOIN jsonb_each(snapshot#>'{management_ops,operations}') e
     ON e.value->>'tenant_id'=project_id
   WHERE op='timeline' AND e.key=e.value->>'operation_id'
   UNION ALL
   SELECT u.subject_id,0::bigint,jsonb_build_object('subject_id',u.subject_id,
     'registered_at',floor(extract(epoch FROM i.created_at))::bigint,'owned_projects',coalesce(c.owned,0),
     'global_owner',u.external_id=owner_pin,'admin_status',d.status,'version',coalesce(d.version,0))
   FROM ft_platform.verified_users((SELECT audience FROM dev10_identity.session WHERE id=sid)) u
   JOIN dev10_identity.internal_identity i ON i.id=u.subject_id
   LEFT JOIN counts c ON c.current_owner=u.subject_id
   LEFT JOIN ft_platform.admin d ON d.subject_id=u.subject_id
   -- Same audience, binding and exact-hour interval as the overview, before paging.
   WHERE op='users' AND CASE user_window
     WHEN 'new' THEN i.created_at >= window_start AND i.created_at < window_end
     WHEN 'active' THEN EXISTS (
       SELECT FROM dev10_identity.session sess
       JOIN dev10_identity.session caller ON caller.id=sid
         AND sess.audience=caller.audience AND sess.audience_binding_id=caller.audience_binding_id
       WHERE sess.subject_id=u.subject_id AND sess.purpose='STANDARD'
         AND ((sess.created_at >= greatest(i.created_at,window_start) AND sess.created_at < window_end)
           OR (sess.last_activity_at >= greatest(i.created_at,window_start) AND sess.last_activity_at < window_end))
     )
     ELSE true END
 ), filtered AS (
   SELECT * FROM visible WHERE needle='' OR EXISTS (
     SELECT FROM jsonb_each_text(item) f
     WHERE f.key NOT IN ('registered_at','owned_projects','owner_subject_id') AND strpos(lower(f.value),needle)>0
   )
 ), page AS (
   SELECT * FROM filtered ORDER BY ts DESC NULLS LAST,item_id COLLATE "C" LIMIT page_size OFFSET skip_rows
 ), enriched AS (
   -- Only enrich the authorized page. Keep private session fields out of search.
   SELECT item_id,ts,CASE WHEN op='users' THEN item || jsonb_build_object(
     'identity_state',i.state,
     'last_activity_at',(
       SELECT floor(extract(epoch FROM max(sess.last_activity_at)))::bigint
       FROM dev10_identity.session sess
       JOIN dev10_identity.session caller ON caller.id=sid
         AND sess.audience=caller.audience
         AND sess.audience_binding_id=caller.audience_binding_id
       WHERE sess.subject_id=page.item_id AND sess.purpose='STANDARD'
         AND sess.last_activity_at BETWEEN i.created_at AND statement_timestamp()
     )
   ) ELSE item END AS item
   FROM page LEFT JOIN dev10_identity.internal_identity i ON op='users' AND i.id=page.item_id
 ), totals AS (SELECT count(*) AS n FROM filtered)
 SELECT jsonb_build_object('items',coalesce((SELECT jsonb_agg(item ORDER BY ts DESC NULLS LAST,item_id COLLATE "C") FROM enriched),'[]'),
   'total',n,'offset',skip_rows,'limit',page_size,
   'next_offset',CASE WHEN skip_rows+page_size<n THEN skip_rows+page_size END)::text
 INTO result FROM totals;
 IF user_window IS NOT NULL THEN
   RETURN (result::jsonb || jsonb_build_object('period_days',(req->>'period_days')::integer,
     'from_secs',req->'from_secs','until_secs',req->'until_secs','user_window',user_window))::text;
 END IF;
 RETURN result;
END $$;
REVOKE ALL ON FUNCTION ft_platform.browse(text,text,jsonb) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION ft_platform.browse(text,text,jsonb) TO genezis_runtime;
COMMIT;
