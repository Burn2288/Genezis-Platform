-- FUNCTIONAL_TEST R8.4. Apply after ft_platform_help and ft_r84_s1,
-- before ft_r84_s4. Preserve tickets, grants, delegation checks and versions.
BEGIN;
-- projects is supplied by the locked authority projection, never by browser input.
CREATE OR REPLACE FUNCTION ft_platform.platform_help(sid text,owner_pin text,req jsonb)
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
 filter_state text:=coalesce(i->>'state','all');
 needle text:=btrim(coalesce(i->>'q',''));
 -- The server constructs the envelope. Never read this flag from input.
 include_author boolean:=coalesce(req->'include_author'='true'::jsonb,false);
 -- Support Russian case folding even in a C-locale FT cluster.
 upper_ru constant text:='АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯ';
 lower_ru constant text:='абвгдеёжзийклмнопрстуфхцчшщъыьэюя';
BEGIN
 raw:=ft_platform.dispatch(sid,owner_pin,'{"operation":"context"}'::jsonb);
 IF raw IS NULL OR raw='denied' THEN RETURN 'denied'; END IF;
 ctx:=raw::jsonb;
 who:=ctx->>'subject_id';
 IF who IS NULL OR jsonb_typeof(i) IS DISTINCT FROM 'object'
    OR jsonb_typeof(i->'staff') IS DISTINCT FROM 'boolean'
    OR op IS NULL OR op NOT IN ('count','list','get','create','reply','status')
    OR jsonb_typeof(req->'projects') IS DISTINCT FROM 'array'
 THEN RETURN 'denied'; END IF;
 staff:=(i->>'staff')::boolean;
 allowed:=coalesce(ctx->>'global_owner'='true',false) OR EXISTS(
   SELECT FROM ft_platform.help_access h JOIN ft_platform.admin a USING(subject_id)
   WHERE h.subject_id=who AND a.status='active' AND a.version=h.admin_version
     AND 'registry.read'=ANY(a.rights) FOR SHARE OF h,a);
 IF staff AND NOT allowed THEN RETURN 'denied'; END IF;
 IF op='count' THEN
   IF NOT staff THEN RETURN 'denied'; END IF;
   RETURN jsonb_build_object('waiting',(SELECT count(*) FROM ft_platform.help_ticket
     WHERE state IN ('open','working')))::text;
 END IF;
 IF op='list' THEN
   IF (i ? 'offset' AND (jsonb_typeof(i->'offset') <> 'number'
       OR i->>'offset' !~ '^[0-9]{1,9}$'))
      OR (i ? 'state' AND jsonb_typeof(i->'state') <> 'string')
      OR filter_state NOT IN ('all','waiting','open','working','answered','closed')
      OR (i ? 'q' AND jsonb_typeof(i->'q') <> 'string')
      OR length(i->>'q')>128 OR needle ~ '[[:cntrl:]]'
   THEN RETURN 'denied'; END IF;
   page_start:=coalesce((i->>'offset')::integer,0);
   needle:=lower(translate(needle,upper_ru,lower_ru));
   SELECT coalesce(jsonb_agg((to_jsonb(x)-'author') ||
     CASE WHEN staff AND include_author THEN jsonb_build_object('_author',x.author)
          ELSE '{}'::jsonb END ORDER BY x.updated DESC,x.id),'[]') INTO rows_json FROM (
     SELECT id,title,state,updated,category,project_id,version,author
     FROM ft_platform.help_ticket
     WHERE (staff OR author=who)
       AND (filter_state='all' OR state=filter_state
         OR (filter_state='waiting' AND state IN ('open','working')))
       AND (needle='' OR strpos(lower(translate(title,upper_ru,lower_ru)),needle)>0
         OR strpos(id::text,needle)>0)
     ORDER BY updated DESC,id LIMIT 21 OFFSET page_start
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
 RETURN jsonb_build_object('ticket',(to_jsonb(t)-'author')||jsonb_build_object('events',rows_json)
   || CASE WHEN staff AND include_author THEN jsonb_build_object('_author',t.author)
           ELSE '{}'::jsonb END)::text;
END $$;
REVOKE ALL ON FUNCTION ft_platform.platform_help(text,text,jsonb) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION ft_platform.platform_help(text,text,jsonb) TO genezis_runtime;
COMMIT;
