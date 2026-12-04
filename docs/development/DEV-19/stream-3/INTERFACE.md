# S3 early causal/Outbox interface

Compiled product source `bcdc0a3d`, existing five streams personally. No new session/agent.

S4 request forwards closed `rule_automation::service::Request` directly. JSON
kind=reserve has rule_id/version (exact RawValue)/input_id/grant_id; complete and
read have evaluation_id; list has resource_id. No root/subject/budget overrides.
Use existing `command_dispatch::rules::Adapters` for trusted input/resource and
custody; MfaState fields are `causal` and `automation_kill`, as S4 published.

S2's committed admission cannot be fabricated from evaluation ID. Reserve E1
returns Outcome.pending:Option<PendingReservation>. S4 commits E1 via its existing
kernel, calls pending.release(actual CommitReceipt), and retains the resulting
CommittedReservation in a finite SERVER-owned cache keyed by evaluation ID.
Complete takes that move-only work once and passes it to S3 apply, alongside
current actor/UOW/state. Lost work is conservatively expired/STOPPED by S2, not
rerun. Terminal duplicate can read its stored receipt without new work/compute.

S1 canonical field is `Evaluation.initiator:AuthoritySnapshot`, persisted from
S3 VerifiedEvaluationSource.authority() at E1. Original exact actor/Session/grant
must survive into E2/dispatch; neither current caller grant selection nor a UID
can substitute. Source exposes source()/rule()/input()/authority()/kill_epoch()/
lease_owner()/ensure_for(UOW,DbUtc). S2 reserve should accept this closed context.
MeasuredEvaluation is S3-only construction after actual evaluator/Budget. S2
settle consumes it: handle()/actions()/matched()/actual_units()/completion_proven()/
stop_reason()/generated_event_units(). Unknown computation actual_units=None
retains full original hold. Proven evaluation is measured; no caller result flag.

Existing Effect now has serde(default) `automation:Option<AutomationCorrelation>`.
Exact fields root_id/evaluation_id/plan_id/item_id/rule_id/rule_version(canonical
string)/input_id/kill_epoch. EffectIntent::AutomaticRule preserves source subject,
RuleAction and identical correlation in the immutable digest. S4 runner must
use `intent.provider_user_id()` or executor::scenario_for_intent() rather than an
exhaustive manual-only match, and set automation:None in manual fixture literals.
S4 kill guard reads effect.automation; it must never change sent/UNKNOWN truth.
Manual parse/authorization rejects automatic intents; only bridge CausalAdmission
can enter for_automation_creation. No RAW or tagged version buffering.

Actual S2 binding: reserve(&mut CausalState,&VerifiedEvaluationSource,UOW,DbUtc)
and settle(&mut CausalState,&MeasuredEvaluation,&KillState,forced_stop,UOW,DbUtc).
S3 uses forced_stop=Authorization only after discarding a failed whole candidate;
actual computed measurement is retained, no prefix effects/actions/event holds.
The persisted aggregate is MfaState.effect_outbox (not a parallel outbox).

Narrow composed check PASS with S1 10369540, S2 c64f090c, S4 f5c7df63 and S3
bcdc0a3d, using Chief lib wiring09a46b4d. No runtime, no old suite rerun by S3.
S5 owns the single connected runtime after Chief publishes exact stable Source.
F14-01/02,F17-02 remain laterFUNCTIONAL_TEST, F17-01 STANDARD; not PASS/not DEV19.
