# Required final DTO reconciliation

These requirements are engineering deltas for S3, not owner choices or optional canonical behavior.

1. Preserve first-factor permit path and public restricted bootstrap session. Staged project create must be reachable before proof. Existing normal additional-factor command still requires proof; FIRST_FACTOR admission is a distinct guarded discriminator.
2. Choose persisted enrollment initial enum once. Chief foundations PENDING and early S3 ISSUED differ. Preserve exact status and event mapping, expose human label independently.
3. Onboarding OtherText length is 120 Unicode scalar characters; draft expires seven days after last confirmed activity. Save/read must return expiry and authoritative last_activity_at. Unsaved keystrokes do not renew expiry.
4. Initial-space policy immutable revision must be readable for frozen onboarding. Publish validates same-tenant resources/eligibility; current settings read returns exact saved revision. Existing grants are never silently rebased.
5. Migration preview and enforcement authorization need an explicit final choice: fully typed public operations or a lossless existing action with matching input/state/security. Omitting the gates while retaining UI controls is invalid. Migration plan/read/start/pause/resume/finish/cancel all expose durable version/coverage/progress and preserve sent Operation outcomes.
6. UI projection aliases resourceRef/submissionRef are labels only. Wire uses manifest2 request_id/scope/input and canonical snake_case fields. Legacy semantic command shorthand cannot be sent as operation ID.
7. Every public operation maps to screen/action or explicit justified N/A for protocol-only surface; exact request/result/error refs must be re-extracted from final manifest2 catalog after publication.

## Concrete selected migration interface delta

Use existing CR-06.migration.plan.v1 with mode PREVIEW/COMMIT. PREVIEW reads scoped cohort eligibility and issues only a bounded scoped preview token, without campaign creation or enforcement. COMMIT consumes a matching fresh preview to create DRAFT snapshot. Use existing CR-06.migration.start.v1 with mode ACTIVATE/AUTHORIZE_ENFORCEMENT. ACTIVATE starts notice/grace; AUTHORIZE_ENFORCEMENT requires completed grace, fresh preview, current capability/proof and aggregate CAS. No new preview or enforcement endpoint is introduced. S3 must formalize these discriminator branches and state transitions, with no weak union permitting missing guards. §06 defines exact semantic requirements.

JOURNEY_REVIEW_105.csv is the current consolidated per-function semantic review. All 105 accepted feature IDs are checked against the pinned source order; each row records concrete UI or justified N/A, operation/capability, positive/negative/retry behavior, RU/EN accessibility, acceptance and current engineering gap. It replaces the two temporary author partitions.
