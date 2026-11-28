# Post-B data finding dispositions

Source root5ab1c8a and S5 current-source12finding review; actual current bytes inspected. This table covers own storage/writer responsibility; schema/contract validation is owned by the contract editor. Documentary closure is distinct from runtime.

| Finding | Own result |
| --- | --- |
| S3-R1-01 | Current enrollment PENDING writer literal retained; no ISSUED alias. |
| S3-R1-02 | Completion RESTORE enum belongs to contract editor; data current manifest/ACK/restore scopes already include RESTORE. |
| S3-R1-03 / CE18 | consumer_once is tagged null-safe scope/owner/consumer/event UNIQUE plus scope XOR. |
| S3-R1-04 | Migration PREVIEW stateless/COMMIT persisted digest and separate enforcement receipt/phase cursors retained. |
| S3-R1-05 | Both configuration routes forward to immutable initial-space policy coordinator and actual Community pointer CAS. |
| S3-R1-06 / CE19 | Physical semantic replay UNIQUE includes tagged scope,actor,trusted child/version,NULL-safe target,key; absent-create claims serialize before aggregate insertion; result commits with receipt. |
| S3-R1-07 | command_id/contract_version derive trusted Registry descriptor context for every direct child, never CR17 input authority. |
| S3-R1-08 | Accounting AutomationWindow RESOURCE/TENANT remains distinct from authority TENANT/GLOBAL_OWNER; scope-domain audit preserved. |
| S3-R1-09 | Shared expected_policy_revision wire alias compares only Community.version, both routes; stale Resource version alone cannot publish. |
| S3-R1-10 | Explicit wire ru/en to storage RU/EN and inverse read mapping added to literal writers. |
| S3-R1-11 | Reminder deadline freezes created_at+86400; separate current membership generation, policy validity and actual draft_expires_at gates replace phantom expiry/cutoff fields. |
| S3-R1-12 | Bootstrap permit exact writer expiry<=300seconds; stale §08 table correction is contract editor responsibility. |

Root custody retention is one current300s candidate/scan60/hard360 live bound, including scan; ACTIVE credentials excluded, metadata>=37d and backups30d separate. Earlier24h choice is historical and removed from current normative prose.
