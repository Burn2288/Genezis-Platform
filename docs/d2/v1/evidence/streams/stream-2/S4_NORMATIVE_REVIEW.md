# S4 normative integration · Stream 2

Reviewed published S4 bb6fd7e1859ae65c09a5914e1d195bda63b8f2e6: §12 authentication/privacy, §13 RuleSpec, capability matrix and W3 findings. This update is a normative UX reconciliation, pending final corrected S3 schemas.

| Finding | Response | Current status |
|---|---|---|
| D2-W3-S4-01 proof lifecycle | UX distinguishes factor enrollment/recovery, challenge completion, proof and operation. Failed mandatory audit/MFA denies protected action; browser return preserves bound session and intent. | UX updated; exact schemas pending S3 |
| D2-W3-S4-02 audience/deletion | Replaced DELETING domain interpretation with display label over DISABLED; DELETED requires cleanup. S4 EXPLICIT_CONTEXT candidate must be synchronized with Core PUBLIC/TENANT_MEMBERS before publish. Global discovery stays unavailable. | Deletion UX resolved; audience wire integration pending S3/integrator |
| D2-W3-S4-03 aliases/envelopes | Existing canonical CR-xx child IDs remain authoritative wire selectors. S4 abbreviated operations are semantic aliases requiring complete mapping for factor completion, approvals, recovery and JIT decisions, and reissue review. No invented wire payload added. | Pending final S3 exact schemas |
| D2-W3-S4-04 horizons | UI does not promise old replay recovery beyond accepted receipt horizon or completed cleanup during pending deletion. Numeric policies stay PROPOSED and must use common chosen candidate. | Integrator/S3 reconciliation pending |
| S2-S4-06 preview precision | Added MATCH/NO_MATCH/STOPPED; successful STOPPED record differs from pre-admission error. UNKNOWN belongs to possible external send. Own-effect uncertain provenance is quarantined. | UX resolved; schema/state binding pending |

Changed only Stream 2 documents. No new child processes. Prior two D2 child tasks completed. Final conformance and final completion are not claimed before exact corrected-schema verification.
