# Support data design DDL

Documentation only; no SQL executed. SEMANTIC_SOURCE_CORRECTIONS.md fixes sources/privacy.

```sql
ALTER TABLE ticket ADD COLUMN kind text NOT NULL CHECK (kind IN ('HELP','COMPLAINT','APPEAL'));
ALTER TABLE ticket ADD COLUMN target_queue_id text CHECK (length(target_queue_id)<=128);
ALTER TABLE ticket ADD COLUMN review_decision text CHECK (review_decision IN ('UPHOLD','CHANGE','LIFT'));
ALTER TABLE ticket ADD COLUMN review_reason text CHECK (length(review_reason)<=128);
ALTER TABLE ticket ADD COLUMN participant_outcome text CHECK (length(participant_outcome)<=500);
ALTER TABLE ticket ADD COLUMN resolution_outcome text CHECK (resolution_outcome IN ('ANSWERED','UPHELD','MODIFY','REVOKE'));
ALTER TABLE ticket ADD COLUMN resolved_at timestamptz;
ALTER TABLE ticket ADD COLUMN closed_at timestamptz;
ALTER TABLE ticket ADD COLUMN operation_id text CHECK (length(operation_id)<=128);
ALTER TABLE ticket ADD COLUMN diagnostic_links jsonb NOT NULL;
```

Existing rows require an explicit documentary migration/backfill from authoritative create receipts for kind and known diagnostic associations; absent source quarantines for review, never guesses HELP or fabricates links. Migration is future implementation; current fixtures are freshly created records. JSONB links enforce<=100, unique operation_id and exact closed tuple schema in the owner port; same-tenant dereference is a guarded join.