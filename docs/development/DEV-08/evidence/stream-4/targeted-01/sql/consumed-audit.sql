
WITH ids AS (
 SELECT pg_catalog.gen_random_uuid()::text AS receipt_id,
        pg_catalog.gen_random_uuid()::text AS audit_id,
        pg_catalog.gen_random_uuid()::text AS event_id,
        pg_catalog.transaction_timestamp() AS ts
), receipt AS (
 INSERT INTO public.dev08_fixture_mutation_receipt
 (id,version,created_at,updated_at,scope_kind,tenant_id,global_owner_id,actor_id,command_id,intent_id,payload_digest,aggregate_id,aggregate_version,committed_at,semantic_claim_id)
 SELECT receipt_id,1,ts,ts,$1,CASE WHEN $1='TENANT' THEN $2 END,CASE WHEN $1='GLOBAL_OWNER' THEN $2 END,$3,$4,$5,$8,$6,$7,ts,$5
 FROM ids
 JOIN public.dev08_fixture_idempotency_record c ON c.id=$5 AND c.scope_kind=$1
  AND c.scope_id=$2 AND c.actor_id=$3 AND c.command_id=$4 AND c.payload_digest=$8
  AND c.state='CLAIMED' AND c.result IS NULL AND c.mutation_receipt_id IS NULL
  AND c.expires_at>pg_catalog.clock_timestamp()
 JOIN public.dev08_fixture_record r ON r.scope_kind=$1 AND r.scope_id=$2
  AND r.record_id=$6 AND r.version=$7 AND r.payload_sha256=$8
 WHERE NOT EXISTS (SELECT 1 FROM public.dev08_fixture_mutation_receipt prior
  WHERE prior.scope_kind=$1 AND prior.scope_id=$2 AND prior.semantic_claim_id=$5)
 RETURNING id
), audit AS (
 INSERT INTO public.dev08_fixture_audit_event
 (id,version,created_at,updated_at,scope_kind,tenant_id,global_owner_id,actor_id,event_type,aggregate_id,aggregate_version,correlation_id,mutation_receipt_id,safe_metadata,semantic_claim_id)
 SELECT ids.audit_id,1,ts,ts,$1,CASE WHEN $1='TENANT' THEN $2 END,CASE WHEN $1='GLOBAL_OWNER' THEN $2 END,$3,'dev08.fixture.mutated.v1',$6,$7,$5,receipt.id,
        '{"fixture":"dev08","result":"APPLIED"}'::jsonb,$5
 FROM ids CROSS JOIN receipt RETURNING id
), event AS (
 INSERT INTO public.dev08_fixture_event
 (id,version,created_at,updated_at,scope_kind,tenant_id,global_owner_id,actor_id,event_type,aggregate_id,aggregate_version,mutation_receipt_id,semantic_claim_id)
 SELECT ids.event_id,1,ts,ts,$1,CASE WHEN $1='TENANT' THEN $2 END,CASE WHEN $1='GLOBAL_OWNER' THEN $2 END,$3,'dev08.fixture.mutated.v1',$6,$7,receipt.id,$5
 FROM ids CROSS JOIN receipt CROSS JOIN audit RETURNING id
)
SELECT receipt.id AS receipt_id,audit.id AS audit_id,event.id AS event_id
FROM receipt CROSS JOIN audit CROSS JOIN event
