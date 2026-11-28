# Current D2-R1 Stream 4 security review

Reviewed exact S3 7acb11f7b73805eaa06f368495461db70f12c4cb (tree9afe9250b357b4e8d90a7e5086c57da32235ed4b), chief AUTH01/02 at88be6df/b3f1d53, S1 ee3a19d and S2 2a81dbc. This is the current assessment of earlier source-pinned reviews in this directory. Documentary validation only; product/runtime/live NOT_RUN, implementation NONE. No whole-packet independent PASS.

## Resolved findings on current S3

S4-R1-INVITED-01 is CLOSED_DOCUMENTARY. INVITED_FIRST_FACTOR on bootstrap.admit and enrollment now uses invited_factor_permit and invited_permit_id, not a fake staged project or recovery. Issue, begin and completion recheck addressed subject/audience, ACTIVE tenant, parent version/state/approval/expiry/revocation and issuer authority/epoch. Factor completion grants no tenant role; guarded invitation/transfer acceptance remains separate. First-owner nominee plus ONE independent reviewer and lost-all recovery TWO reviewers remain distinct. §12 uses current schema names/states and one normative layer.

S4-SCOPE-01/S4-766-01 is CLOSED_DOCUMENTARY. Full RESOURCE/TENANT AutomationWindow instances validate, GLOBAL_OWNER accounting fails; GLOBAL_OWNER privacy validates and RESOURCE privacy fails. S4-RETRY-01 propagation is CLOSED_DOCUMENTARY: S3 §10 and §09 now use default5 total attempts, hard10, indexed [1,5,30,120,600], provider lower bound and UNKNOWN reconciliation only. Earlier OPEN statuses refer only to their historical source SHAs.

Previously reviewed first-owner five local writes, public WebAuthn options/raw-response producer and terminal proof reference XOR remain specified. Runtime execution and historical-binding immutability are not claimed tested.

## Remaining substantive findings

Three P1 findings persist on exact S3 7acb11f: S4-07595-01 literal reservation writer retains measured/min(remaining) rather than phase-specific upper-bound precharge; S4-07595-02 EvaluationCommit rejects null reservation for promised zero-budget refusal; S4-07595-03 protection mode/newcomer physical schema lacks required generation/coverage/counters/fact/control mapping. A further P2 cross-contract mismatch remains: S3 FLOOD NoticeSuppression uses UTC-date rows while current §13 requires rolling24h; CE-R1-13 closes reminder only. RULES_DELTA contains source assignments and14 full synthetic instances with exact schema validation outcomes. Schema-valid intended reserve instances do not repair the wrong writer assignment.

CE-R1-16 / FC-BYOB-CUSTODY: S2 and S4 found no registered owner-accessible isolated credential producer in current S3. New BYOB_CUSTODY specifies bounded private POST/status transport, existing binding.manage PDP action, CSRF, durable intake-only proof consumption before verification, dynamic sealed records, one-use scoped receipt, separate stage/rotate proof, cross-store crash recovery, rotation/revoke/orphan/backup gates. Typed schemas/inventory accompany the contract. S3 must register exact descriptor/coordinator/record/writer/status and stage/rotate field mapping. Until that delivery and peer review, end-to-end guided BYOB closure remains OPEN. This is completion of accepted FC-BYOB-CUSTODY, not permission to ingest live credentials or run provider calls.

S1-OPS-INSTALL-01 and unnamed external-journal contract gaps are addressed in S4 specification: initial install/migrate explicit installer ref; post-READY separate temporary maintenance ref and signed bounded DB source descriptor; runtime database_ref/config digest unchanged. Runtime custody descriptor has independent lifetime. Operational storage defines independently durable custody head/entry/checkpoint and external nonce reservation, CAS/highwatermark/fence/retention, typed OP_CASE/SERVICE_POLICY authority and fail-closed limits. Key material remains behind private custody, with explicit wrapped-key persistence for new DEK generation. Independent S1/S3/S5 review of these new operational bytes remains pending. No live DB privilege/revocation/signature verification is asserted.

## Own six packages

| Package | Assessment | Remaining boundary |
| --- | --- | --- |
| D2R1-S4-01 bootstrap/proof | Current own text and S3 invited mapping reviewed | Independent integrated end-to-end assurance review; BYOB intake S3 delivery |
| D2R1-S4-02 anti-flood | Receive-time protocol/storage document-validated | Protection/newcomer physical mapping |
| D2R1-S4-03 evaluator budgets | Reserve-before-work authored; PARTIAL | Literal precharge writer and zero-reservation receipt |
| D2R1-S4-04 security/storage | Current targeted review completed; PARTIAL | Three P1, rolling FLOOD notice P2 and BYOB registration; no exhaustive all-port acceptance |
| D2R1-S4-05 build/config | Installer/maintenance and typed custody contracts authored/validated | Independent peer cleanroom walkthrough; build/runtime NOT_RUN |
| D2R1-S4-06 operations | Backup/support/retry profile and journal restore contract specified | Independent restore/custody review; actual deployment inputs and live recovery NOT_RUN |

## Publication scope and validation

Changed payloads use public source references, policy constants and synthetic fixtures only. Root and children inspect credential/private-key/token/contact patterns and content provenance before publication; no actual secrets or personal data identified. No replacement required. Secret detection is static, not credential validation. JSON Schema2020-12 meta-validation, configuration positive/negative validation, current127 unique matrix rows, referenced record schemas and manifest exact byte/SHA256 checks are performed. Finite vectors test document shapes; no product code executes. Manifest excludes itself and exact Git tree is compared before publication.

Children /root/auth, /root/ops and /root/rules completed scoped work; no additional children. Parent owns final payload review/publication. No product code, main merge, deployment or real provider request belongs to this patch.
