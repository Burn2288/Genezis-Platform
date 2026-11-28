# D2-R1 early UX interface delta

Source audit ea3167e7b4751532341fb3df81c72e1861ae2130; correction subject 3564b6bc4273e6098aec05bdac487e7b91ca189b. Destination Burn2288/Genezis-Platform branch docs/d2-r1-stream-2. This early document contains synthetic specification only.

| Finding | Required S3/S4 contract/storage delta | UX consumer |
|---|---|---|
| A01/A02/A03 | Typed first-owner admission with independent control review; one-use subject/audience-bound bootstrap permit restricted to first enrollment; durable enrollment id/version/expiry; distinguish additional-factor step-up and approved recovery. Bind proof to LOCAL_MUTATION receipt or EXTERNAL_OPERATION explicitly. | SETUP → ASSURANCE → staged project → enrollment begin/complete → proof/approval → activation. No initial proof cycle. |
| A07 | Versioned AdmissionPolicy initial_space_ids; read/save/publish authoritative operations; current policy version captured in onboarding immutable revision. Grant creation dedup key subject + admission episode + policy revision + resource. Validate all resources belong to authorized tenant and eligibility. | Settings save/read/reopen, new entrant confirmation, frozen old draft. Defaults change affects new attempts only. |
| A08 | Migration aggregate DRAFT/RUNNING/PAUSED/COMPLETED/CANCELLED/EXPIRED; snapshot cohort and coverage, durable cursor/progress, CAS worker generation, per-subject job/result. Public read/finish/cancel/expiry mapping plus plan/start/pause/resume. | Preview known cohort and missing coverage, grace, progress, pause/restart/resume, terminal history with independent Operations. |
| A09/A10 | One ops profile daily snapshot00UTC/RPO24h/rolling30d; support Mon–Fri07–15UTC; RTO4 working hours in that window. | Availability and restoration projections with precise boundary examples. |

S2 will publish clean v2 manuals and action/read mappings. New operation IDs/DTO are to be allocated by S3 with S4 guards; this early delta does not silently invent canonical schemas. Initial public route and admission permit must work before tenant activation. Privileged action approval remains independent. Source norms AUTH-01, HANDLE-01, RuleSpec bounds, tenant privacy and UNKNOWN remain binding.

## Review of S3 early interface 0cc3cfd9a5ba3be174378768e748b18618328880

S3 agrees on discriminated local proof receipt/external Operation, one-time first-enrollment permit, immutable InitialSpacePolicy and frozen onboarding, MigrationCampaign DRAFT and known cohort. S2 terminal COMPLETED label requires final schema alignment with S3 finish operation; finish is an operation name and must not imply another stored state. Add policy save/read/history and migration read/cancel/finish to action catalog on canonical publication.

Support neighboring state findings from subject: ST-055 permits reply in RESOLVED, while reply result enum omits RESOLVED; preserve state in canonical result or explicitly restrict reply transition. ST-054 assignment must cover ASSIGNED/IN_REVIEW rerouting consistently with wire outcomes and eligibility. ST-058 7-day reopen policy requires explicit selected decision/status. These are S3/S4 engineering integration deltas.
