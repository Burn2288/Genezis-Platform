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
CREATE FUNCTION ft_platform.dispatch(sid text, owner_pin text, req jsonb)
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
 IF actor_id=owner_id THEN
   caps:=ARRAY['registry.read','audit.read','registry.manage'];
 ELSE
   SELECT rights INTO caps FROM ft_platform.admin WHERE subject_id=actor_id AND status='active' FOR SHARE;
 END IF;
 IF op='context' THEN
   RETURN jsonb_build_object('subject_id',actor_id,'global_owner',actor_id=owner_id,
     'rights',coalesce(caps,ARRAY[]::text[]))::text;
 ELSIF op='list' AND 'registry.read'=ANY(caps) THEN
   SELECT jsonb_build_object('owner_id',owner_id,'admins',coalesce(jsonb_agg(to_jsonb(d) ORDER BY d.subject_id),'[]'))
   INTO answer FROM ft_platform.admin d;
 ELSIF op='audit' AND 'audit.read'=ANY(caps) THEN
   SELECT coalesce(jsonb_agg(to_jsonb(e) ORDER BY seq DESC),'[]') INTO answer
   FROM (SELECT * FROM ft_platform.audit WHERE seq<coalesce((req->>'before')::bigint,9223372036854775807)
         ORDER BY seq DESC LIMIT 100) e;
 ELSIF actor_id=owner_id AND op IN ('grant','change','suspend','resume','revoke') AND target_id<>owner_id THEN
   IF EXISTS(SELECT FROM ft_platform.audit WHERE actor=actor_id AND request_id=rid) THEN RETURN 'conflict'; END IF;
   SELECT * INTO prior FROM ft_platform.admin WHERE subject_id=target_id FOR UPDATE;
   IF coalesce(prior.version,0) IS DISTINCT FROM (req->>'expected_version')::bigint THEN RETURN 'conflict'; END IF;
   IF op IN ('grant','change','resume') AND NOT EXISTS(
     SELECT FROM dev10_identity.internal_identity i JOIN dev10_identity.provider_binding b ON i.id=b.identity_id
     WHERE i.id=target_id AND i.state='ESTABLISHED' AND b.audience=bot AND b.provider='TELEGRAM'
     AND b.state='VERIFIED' AND b.provider_subject<>owner_pin FOR SHARE OF i,b
   ) THEN RETURN 'denied'; END IF;
   IF (op='grant' AND coalesce(prior.status,'revoked')<>'revoked')
      OR (op IN ('change','suspend') AND prior.status IS DISTINCT FROM 'active')
      OR (op='resume' AND prior.status IS DISTINCT FROM 'suspended')
      OR (op='revoke' AND (prior.status IS NULL OR prior.status='revoked')) THEN RETURN 'conflict'; END IF;
   INSERT INTO ft_platform.admin VALUES(target_id,
     CASE WHEN op IN ('grant','change') THEN ARRAY(SELECT jsonb_array_elements_text(req->'rights')) ELSE prior.rights END,
     CASE op WHEN 'suspend' THEN 'suspended' WHEN 'revoke' THEN 'revoked' ELSE 'active' END,
     coalesce(prior.version,0)+1)
   ON CONFLICT(subject_id) DO UPDATE SET rights=excluded.rights,status=excluded.status,version=excluded.version
   RETURNING * INTO updated;
   answer:=to_jsonb(updated);
   INSERT INTO ft_platform.audit(actor,request_id,operation,target,previous,result)
   VALUES(actor_id,rid,op,target_id,to_jsonb(prior),answer);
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
