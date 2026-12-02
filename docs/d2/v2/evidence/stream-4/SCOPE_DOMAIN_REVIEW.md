# Distinct scope domains — current review

Subject S3 `7acb11f7b73805eaa06f368495461db70f12c4cb`. This review supersedes earlier OPEN scope status from766a681/07595d0.

**S4-SCOPE-01 CLOSED_DOCUMENTARY.** automation_window.entity.scope_kind now has exactly RESOURCE/TENANT; privacy_store_ack.scope_kind retains TENANT/GLOBAL_OWNER. Full-instance Draft202012Validator checks passed for RESOURCE and TENANT accounting rows and GLOBAL_OWNER privacy ACK. Full GLOBAL_OWNER accounting and RESOURCE privacy instances rejected. §09 defines trusted corresponding scope_id and mandatory accounting tenant. Scope domain typing is closed without broadening authority enum. Future foreign-resource SQL/port enforcement remains runtime NOT_RUN.

**S4-RETRY-01 CLOSED_DOCUMENTARY_PROPAGATION.** Exact §10 line35 now selects5 total attempts/default,hard10, delays[1,5,30,120,600],retry ordinal1, saturated tail,provider retry_after lower bound,deadline upper bound,current authority and proven-unsent gate. §09 final retry clauses agree. Earlier8/jitter variant absent from current §10. Finite arithmetic controls: total5 admits initial+4 retries with delays1,5,30,120; total10 admits initial+9 retries with indices1..5 then600 tail; retry_after300 at retry2 gives300 rather than5; deadline before due blocks retry; UNKNOWN never schedules resend. These are specification/arithmetic checks,not delivery runtime.

Method: exact committed schemas/prose,complete synthetic entity instances,FormatChecker. A synthetic manifest digest was generated as64hex to satisfy existing schema; no real identity or deployment value used. No manifest edit/publication.

Rechecked exact StageA ef8e1648b8f384b1d2b71ccdde9e90635878f66b: full RESOURCE/TENANT accounting controls,GLOBAL_OWNER accounting denial and GLOBAL_OWNER privacy positive/RESOURCE privacy negative still agree. Current retry text remains5total/hard10/indexed finite tail with UNKNOWN reconciliation. Both prior closure statuses remain current;StageA custody additions do not broaden either domain.

Current subject3bced1b1685152710aaab829ff0eb1aceaf4f396 retains the closed accounting/authority scope distinction and retry propagation. Stage-B rules reverse review additionally closes prior literal precharge/zero-budget/protection/rolling-notice findings with independent full instances and current assignments;see RULES_DELTA final section. No earlier OPEN scope/retry status is current. Custody24h statements are stale relative to chief5ab1 CUSTODY300/60/360 and are not adopted by this review.
