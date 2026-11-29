# Operational source input storage

Documentation design only; no SQL/crypto/runtime execution. Exact ConfigRevision/ActiveConfig/ProcessConfigApplication/ConfigAudit schema source is imported from chief5bad91c; their primary PG tables and existing MOD06 private writers remain S4-owned. No copy is counted as a product entity or an independent authority root.

```sql
CREATE TABLE campaign_mapping_revision (
 deployment_id text NOT NULL,
 tenant_id text NOT NULL,
 community_id text NOT NULL,
 revision bigint NOT NULL CHECK(revision>=1),
 digest text NOT NULL,
 mapping jsonb NOT NULL,
 config_version bigint NOT NULL CHECK(config_version>=1),
 created_at timestamptz NOT NULL CHECK(isfinite(created_at)),
 PRIMARY KEY(deployment_id,tenant_id,community_id,revision),
 FOREIGN KEY(tenant_id,community_id) REFERENCES community(tenant_id,id) DEFERRABLE INITIALLY DEFERRED,
 FOREIGN KEY(deployment_id,config_version) REFERENCES config_revision(deployment_id,version) DEFERRABLE INITIALLY DEFERRED
);
```

Owner validates closed CampaignMappingBundle, exact row/body tenant/Community/revision equality, unique route fingerprints, canonical body digest and max1MiB bytes before insert. Same key/digest is immutable replay; changed body conflicts. Candidate ConfigApply may prepublish this inert digest-bound row, but only matching current ActiveConfig plus READY/applied ProcessConfigApplication authorizes ingress use. SHARE lock current ActiveConfig generation/version through admission; files are verified outside SQL, no cross-DB transaction claim. Newer mapping never rewrites accepted touch pair; missing mapping is UNKNOWN. No raw invitation token or caller-supplied URL is saved.

Trusted reviewer bytes and EntitlementPolicyBundle use their exact current ConfigRevision refs/digests; Session hash key ref/version resolves private purpose-specific service key, never OP/custody key reuse. Initial installation is the existing signed installation/config path; postREADY changes use independently approved exact ConfigApply. Actual identities/provider/key/procurement/launch facts remain typed deployment inputs, not supplied by these synthetic records.
