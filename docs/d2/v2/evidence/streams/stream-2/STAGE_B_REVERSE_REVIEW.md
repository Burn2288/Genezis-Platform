# Stage B bounded reverse review

Source3bced1b1685152710aaab829ff0eb1aceaf4f396 CE_R1_STAGE_B, resource.update and settings.read schemas; custody authority chief5ab1c8a CE-R1-CUSTODY-01.129operation rows and105journeys refreshed to exact request/result/error/capability/assurance source.

Confirmed typed manual protection path:
- settings.read view PROTECTION supplies resource_version,last_generation,current_mode/history/counters/expiry.
- resource.update PROTECTION_START includes expected_mode_generation,policy_revision,reason and optional duration default900/range60..3600; result supplies actual generation.
- PROTECTION_STOP selects exact mode/generation; STOPPED/EXPIRED and terminal_replay are representable.
- Same intent path applies protected capability/proof, CAS and current generation, without a hidden extra endpoint. UNKNOWN history yields review, not automatic raid classification.
- Expiry/stop fence unsent work; possible sent effects remain separate UNKNOWN.
- RU/EN labels, keyboard readback, focus/errors and reduced-motion text status specified.

Remaining source discrepancy: Stage B describes24h candidate ciphertext retention. Chief selected300s+scan60s/hard360s, ACTIVE excluded, backup30d/tombstone37d. UI now follows that exact ADR. S3 is correcting source; this review does not claim this discrepancy closed.

Six-package editorial review: S2-01 bootstrap/role paths documented with invited-first-factor gap requiring final source verification; S2-02 frozen policy/config CAS described; S2-03 typed migration branches reviewed on preceding127source; S2-04 all129wire definitions refreshed; S2-05 support hours/staffing/RTO boundaries preserved; S2-06 all105individual journey rows preserved and protection route concretely updated. Full integrated-SHA conformance and earlier unresolved cross-role/source findings remain explicitly pending rather than awarded PASS.

All previously assigned children completed; no restart/new children for this bounded pass. Runtime/provider/product implementation NONE/NOT_RUN. Anonymous specification-only publication reviewed and manifest refreshed.
