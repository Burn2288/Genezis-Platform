-- FUNCTIONAL_TEST. After ft_platform_admin.sql and ft_platform_help.sql.
-- Run as their migration owner. Preserve server-only sid/owner_pin and the
-- original session, owner, verification, CAS and audit gates. The runtime
-- receives no direct access to help_access. No historical grants are inferred.
BEGIN;
REVOKE ALL ON ft_platform.help_access FROM PUBLIC,genezis_runtime;
CREATE OR REPLACE FUNCTION ft_platform.dispatch(sid text, owner_pin text, req jsonb)
RETURNS text LANGUAGE plpgsql SECURITY DEFINER SET search_path=pg_catalog AS $$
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
 delegated boolean := false;
 keep_help boolean := false;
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
   caps:=ARRAY['registry.read','audit.read','audit.review','help.process','registry.manage'];
 ELSE
   SELECT rights INTO caps FROM ft_platform.admin WHERE subject_id=actor_id AND status='active' FOR SHARE;
   IF 'registry.read'=ANY(caps) AND EXISTS (
     SELECT FROM ft_platform.help_access h JOIN ft_platform.admin d USING(subject_id)
     WHERE h.subject_id=actor_id AND d.status='active' AND d.version=h.admin_version
     FOR SHARE OF h,d
   ) THEN
     caps:=array_append(caps,'help.process');
   END IF;
   IF 'audit.read'=ANY(caps) AND EXISTS(SELECT FROM ft_platform.review_access WHERE subject_id=actor_id AND enabled) THEN
     caps:=array_append(caps,'audit.review');
   END IF;
 END IF;
 IF op='context' THEN
   RETURN jsonb_build_object('subject_id',actor_id,'global_owner',actor_id=owner_id,
     'rights',coalesce(caps,ARRAY[]::text[]))::text;
 ELSIF op='permissions' AND cardinality(caps)>0 THEN
   answer:=jsonb_build_object('effective',caps,'owner_only',ARRAY['registry.manage'],
     'assignable',CASE WHEN actor_id=owner_id THEN ARRAY['registry.read','audit.read','audit.review','help.process'] ELSE ARRAY[]::text[] END);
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
     jsonb_build_object('rights',d.rights
       || CASE WHEN x.enabled THEN ARRAY['audit.review'] ELSE ARRAY[]::text[] END
       || CASE WHEN h.subject_id IS NOT NULL THEN ARRAY['help.process'] ELSE ARRAY[]::text[] END)
     ORDER BY d.subject_id),'[]'))
   INTO answer FROM ft_platform.admin d LEFT JOIN ft_platform.review_access x USING(subject_id)
   LEFT JOIN ft_platform.help_access h ON h.subject_id=d.subject_id AND h.admin_version=d.version
      AND d.status IN ('active','suspended') AND 'registry.read'=ANY(d.rights);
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
   -- Keep configured permissions while suspended. Only active rows authorize work.
   SELECT EXISTS (SELECT FROM ft_platform.help_access h
     WHERE h.subject_id=target_id AND h.admin_version=prior.version
       AND prior.status IN ('active','suspended') AND 'registry.read'=ANY(prior.rights)
     FOR UPDATE) INTO delegated;
   IF delegated THEN prior.rights:=array_append(prior.rights,'help.process'); END IF;
   IF op IN ('grant','change') THEN
     IF jsonb_typeof(req->'rights') IS DISTINCT FROM 'array' THEN RETURN 'denied'; END IF;
     IF jsonb_array_length(req->'rights') NOT BETWEEN 1 AND 4
       OR (SELECT count(DISTINCT r) FROM jsonb_array_elements_text(req->'rights') AS v(r)
           WHERE r IN ('registry.read','audit.read','audit.review','help.process'))
          <>jsonb_array_length(req->'rights')
       OR (req->'rights' ? 'audit.review' AND NOT (req->'rights' ? 'audit.read'))
       OR (req->'rights' ? 'help.process' AND NOT (req->'rights' ? 'registry.read'))
     THEN RETURN 'denied'; END IF;
     keep_help:=req->'rights' ? 'help.process';
   ELSE
     IF req ? 'rights' THEN RETURN 'denied'; END IF;
     keep_help:=delegated AND op<>'revoke';
   END IF;
   INSERT INTO ft_platform.admin VALUES(target_id,
     array_remove(array_remove(CASE WHEN op IN ('grant','change')
       THEN ARRAY(SELECT jsonb_array_elements_text(req->'rights')) ELSE prior.rights END,
       'audit.review'),'help.process'),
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
   IF keep_help THEN
     INSERT INTO ft_platform.help_access(subject_id,admin_version) VALUES(target_id,updated.version)
     ON CONFLICT(subject_id) DO UPDATE SET admin_version=excluded.admin_version;
     updated.rights:=array_append(updated.rights,'help.process');
   ELSE
     DELETE FROM ft_platform.help_access WHERE subject_id=target_id;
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
GRANT EXECUTE ON FUNCTION ft_platform.dispatch(text,text,jsonb) TO genezis_runtime;
COMMIT;
