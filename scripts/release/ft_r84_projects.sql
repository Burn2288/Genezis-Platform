-- Apply as migration owner after the base platform schema. Preserve existing ACLs.
-- Reapply after refreshing the base ADMIN functions.
BEGIN;
CREATE OR REPLACE FUNCTION ft_platform.project_rows(doc jsonb)
RETURNS TABLE(project_id text, p jsonb)
LANGUAGE sql IMMUTABLE SECURITY INVOKER SET search_path=pg_catalog AS $$
 SELECT n.key,jsonb_build_object('name',n.value->>'name','status',
   CASE WHEN (doc#>'{ft_projects,archived}') ? n.key THEN 'ARCHIVED' ELSE n.value->>'status' END,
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
CREATE OR REPLACE FUNCTION ft_platform.member_count(doc jsonb) RETURNS bigint
LANGUAGE sql IMMUTABLE SET search_path=pg_catalog AS $$
 WITH active AS (
  SELECT key FROM jsonb_each(doc#>'{authority,projects}')
  WHERE key=value->>'id' AND value->>'status'='ACTIVE'
    AND NOT (coalesce(doc#>'{ft_projects,archived}','{}') ? key)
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
   AND NEW.payload#>'{ft_projects,archived}' IS NOT DISTINCT FROM OLD.payload#>'{ft_projects,archived}'
 THEN RETURN NULL; END IF;
 n:=ft_platform.member_count(NEW.payload);
 IF TG_OP='INSERT' OR n IS DISTINCT FROM
    (SELECT members FROM ft_platform.member_history ORDER BY observed_at DESC LIMIT 1)
 THEN INSERT INTO ft_platform.member_history VALUES(clock_timestamp(),n); END IF;
 RETURN NULL;
END $$;
COMMIT;
