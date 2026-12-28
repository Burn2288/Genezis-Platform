-- FUNCTIONAL_TEST. Apply after ft_platform_admin.sql as the migration owner.
BEGIN;
-- Explicit platform support delegation, bound to one admin grant version.
-- Grant changes (including suspension/resumption) invalidate the delegation.
CREATE TABLE ft_platform.help_access (
 subject_id text PRIMARY KEY REFERENCES ft_platform.admin(subject_id) ON DELETE CASCADE,
 admin_version bigint NOT NULL CHECK (admin_version > 0)
);
CREATE TABLE ft_platform.help_ticket (
 id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
 author text NOT NULL REFERENCES dev10_identity.internal_identity(id),
 category text NOT NULL CHECK(category IN ('account','project','technical','other')),
 title text NOT NULL CHECK(length(title) BETWEEN 1 AND 120),
 project_id text,
 state text NOT NULL CHECK(state IN ('open','working','answered','closed')),
 version integer NOT NULL DEFAULT 1,
 updated timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE INDEX ON ft_platform.help_ticket(author,updated DESC,id);
CREATE INDEX ON ft_platform.help_ticket(updated DESC,id);
CREATE TABLE ft_platform.help_event (
 ticket uuid NOT NULL REFERENCES ft_platform.help_ticket(id),
 version integer NOT NULL,
 actor text NOT NULL,
 request_id text NOT NULL,
 staff boolean NOT NULL,
 body text CHECK(length(body) BETWEEN 1 AND 4000),
 state text NOT NULL,
 sent timestamptz NOT NULL DEFAULT clock_timestamp(),
 PRIMARY KEY(ticket,version),
 UNIQUE(actor,request_id)
);
REVOKE ALL ON ft_platform.help_access,ft_platform.help_ticket,ft_platform.help_event
 FROM PUBLIC,genezis_runtime;

-- projects is supplied by the locked authority projection, never by browser input.
CREATE FUNCTION ft_platform.platform_help(sid text,owner_pin text,req jsonb)
RETURNS text LANGUAGE plpgsql SECURITY DEFINER SET search_path=pg_catalog AS $$
DECLARE
 raw text;
 ctx jsonb;
 who text;
 allowed boolean;
 i jsonb:=req->'input';
 op text:=i->>'action';
 staff boolean;
 rid text:=req->>'request_id';
 body_text text:=btrim(i->>'body');
 related text:=i->>'project_id';
 t ft_platform.help_ticket;
 prior ft_platform.help_event;
 page_start integer;
 rows_json jsonb;
BEGIN
 raw:=ft_platform.dispatch(sid,owner_pin,'{"operation":"context"}'::jsonb);
 IF raw IS NULL OR raw='denied' THEN RETURN 'denied'; END IF;
 ctx:=raw::jsonb;
 who:=ctx->>'subject_id';
 IF who IS NULL OR jsonb_typeof(i) IS DISTINCT FROM 'object'
    OR jsonb_typeof(i->'staff') IS DISTINCT FROM 'boolean'
    OR op IS NULL OR op NOT IN ('list','get','create','reply','status')
    OR jsonb_typeof(req->'projects') IS DISTINCT FROM 'array'
 THEN RETURN 'denied'; END IF;
 staff:=(i->>'staff')::boolean;
 allowed:=coalesce(ctx->>'global_owner'='true',false) OR EXISTS(
   SELECT FROM ft_platform.help_access h JOIN ft_platform.admin a USING(subject_id)
   WHERE h.subject_id=who AND a.status='active' AND a.version=h.admin_version
     AND 'registry.read'=ANY(a.rights) FOR SHARE OF h,a);
 IF staff AND NOT allowed THEN RETURN 'denied'; END IF;
 IF op='list' THEN
   IF coalesce(i->>'offset','0') !~ '^[0-9]{1,9}$' THEN RETURN 'denied'; END IF;
   page_start:=coalesce((i->>'offset')::integer,0);
   SELECT coalesce(jsonb_agg(x ORDER BY x.updated DESC,x.id),'[]') INTO rows_json FROM (
     SELECT id,title,state,updated FROM ft_platform.help_ticket
     WHERE staff OR author=who ORDER BY updated DESC,id LIMIT 21 OFFSET page_start
   ) x;
   RETURN jsonb_build_object('items',rows_json - 20,'more',jsonb_array_length(rows_json)>20,
     'can_staff',allowed,'projects',req->'projects')::text;
 END IF;
 IF op<>'get' THEN
   IF rid IS NULL OR rid !~ '^[A-Za-z0-9_.:-]{1,128}$' THEN RETURN 'denied'; END IF;
   SELECT * INTO prior FROM ft_platform.help_event WHERE actor=who AND request_id=rid;
   IF FOUND THEN
     SELECT * INTO STRICT t FROM ft_platform.help_ticket WHERE id=prior.ticket;
     IF prior.staff IS DISTINCT FROM staff OR prior.body IS DISTINCT FROM body_text
        OR (op='create' AND (prior.version<>1 OR t.title IS DISTINCT FROM btrim(i->>'title')
            OR t.category IS DISTINCT FROM (i->>'category') OR t.project_id IS DISTINCT FROM related))
        OR (op<>'create' AND (prior.version=1 OR t.id::text IS DISTINCT FROM (i->>'id')
            OR (prior.version-1)::text IS DISTINCT FROM (i->>'version')))
        OR (op='status' AND (prior.body IS NOT NULL OR prior.state IS DISTINCT FROM (i->>'state')))
        OR (op='reply' AND prior.body IS NULL)
     THEN RETURN 'conflict'; END IF;
     op:='get';
   END IF;
 END IF;
 IF op IN ('create','reply') AND (jsonb_typeof(i->'body') IS DISTINCT FROM 'string'
   OR length(body_text) NOT BETWEEN 1 AND 4000 OR body_text !~ '[^[:space:]]')
 THEN RETURN 'denied'; END IF;
 IF op='create' THEN
   IF staff OR jsonb_typeof(i->'title') IS DISTINCT FROM 'string'
      OR length(btrim(i->>'title')) NOT BETWEEN 1 AND 120 OR (i->>'title') !~ '[^[:space:]]'
      OR (i->>'category') IS NULL OR (i->>'category') NOT IN ('account','project','technical','other')
      OR (related IS NOT NULL AND NOT ((req->'projects') ? related))
   THEN RETURN 'denied'; END IF;
   INSERT INTO ft_platform.help_ticket(author,category,title,project_id,state)
     VALUES(who,i->>'category',btrim(i->>'title'),related,'open') RETURNING * INTO t;
 ELSIF t.id IS NULL THEN
   IF coalesce(i->>'id','') !~ '^[a-f0-9]{8}(-[a-f0-9]{4}){3}-[a-f0-9]{12}$' THEN RETURN 'denied'; END IF;
   SELECT * INTO t FROM ft_platform.help_ticket
     WHERE id=(i->>'id')::uuid AND (staff OR author=who) FOR UPDATE;
   IF NOT FOUND THEN RETURN 'denied'; END IF;
   IF op<>'get' THEN
     IF t.state='closed' OR t.version::text IS DISTINCT FROM (i->>'version') THEN RETURN 'conflict'; END IF;
     IF op='status' THEN
       IF body_text IS NOT NULL OR (i->>'state') IS NULL
          OR ((i->>'state')<>'closed' AND NOT (staff AND (i->>'state')='working' AND t.state='open'))
       THEN RETURN 'denied'; END IF;
       t.state:=i->>'state';
     ELSE
       t.state:=CASE WHEN staff THEN 'answered' ELSE 'open' END;
     END IF;
     UPDATE ft_platform.help_ticket SET state=t.state,version=version+1,updated=clock_timestamp()
       WHERE id=t.id RETURNING * INTO t;
   END IF;
 END IF;
 IF NOT staff AND t.author<>who THEN RETURN 'denied'; END IF;
 IF op<>'get' THEN
   INSERT INTO ft_platform.help_event(ticket,version,actor,request_id,staff,body,state)
     VALUES(t.id,t.version,who,rid,staff,body_text,t.state);
 END IF;
 SELECT jsonb_agg(jsonb_build_object('staff',staff_event.staff,'body',staff_event.body,
   'state',staff_event.state,'sent',sent) ORDER BY version) INTO rows_json
   FROM ft_platform.help_event staff_event WHERE ticket=t.id;
 RETURN jsonb_build_object('ticket',(to_jsonb(t)-'author')||jsonb_build_object('events',rows_json))::text;
END $$;
REVOKE ALL ON FUNCTION ft_platform.platform_help(text,text,jsonb) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION ft_platform.platform_help(text,text,jsonb) TO genezis_runtime;
COMMIT;
