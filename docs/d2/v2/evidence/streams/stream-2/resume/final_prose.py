from pathlib import Path
R=Path('docs/d2/v2');S='8afbbc84083a47d86b623e39a0220dfff5d1dcf3'
for name in ['05_UX.md','06_ONBOARDING.md','07_SUPPORT_ENTITLEMENTS_UX.md']:
 p=R/name;s=p.read_text();a=s.index('### D2-RESUME-01: actual producer readback');b=s.find('\n## ',a+5);end=b if b>=0 else len(s)
 s=s[:a]+'''### D2-RESUME-01: S2 own scope complete

Unified source8afbbc84083a47d86b623e39a0220dfff5d1dcf3 supplies both selected PrivateCookieFrame and SessionRestoreResult definitions plus canonical source/tail/restore guards. [Final affected evidence](evidence/streams/stream-2/resume/OWN_SCOPE_COMPLETE.json) closes S2-SESSION-CODEC-REF and S2-RESTORE-RESULT-REF, pins146 actual Registry action bindings and records17 affected schema witnesses (the prior9 rerun for changed reader input,3 nullable-relation,4 codec/restore,1 full Session). Original59 gap texts and105 journey requirement fields are preserved; no full repeat review or migration rewrite. Only accepted unified source is used, no unverified WIP. OWN_SCOPE_COMPLETE is documentary S2 completion, not independent PASS/global READY. Runtime/levels NONE.

'''+s[end:]
 s=s.replace('normal private-cookie schema ref remains the separate bounded source blocker.','the selected canonical private-cookie schema and source guards now resolve in unified8afbbc8.')
 s=s.replace('S4 bootstrap/cold invalidation semantics are read. Standalone session-cookie-private/session-restore-result schema files are absent in both673a987 and priorfa09dda; they are not claimed supplied. Those two literal references are also still absent at110ad669 and are explicit S2 source blockers; no substitute schema is fabricated.','Unified8afbbc8 now supplies both selected private-cookie and restore-result schemas. Cookie material is private HttpOnly middleware data, never public DTO/logging; canonical32-byte base64url secret/tail, purpose-bound HMAC/generation/current identity/binding/privacy/hard+idle checks apply. Full current Session mandatory fields are present in the actual source fixture, with original8h hard bound and900s access/idle authentication separate from shorter nomination/permit authority. Restore result comes only from the fixed same-UOW target owner/zero-live marker, never client remaining_active or a shape-only claim.')
 s=s.replace('The unresolved normal-session codec reference still prevents claiming a fully closed source graph.','The normal-session codec reference is resolved in unified8afbbc8; no remaining S2 source dependency is implied.')
 s=s.replace('The canonical SessionRestoreResult schema reference still does not resolve, so its exact digest codec is not declared complete.','The canonical SessionRestoreResult schema reference now resolves in unified8afbbc8 with the exact fixed owner/current target/fence/generation/remaining_active0 and same-UOW marker source.')
 s=s.replace('Остаются два точных отсутствующих schema refs session codec/restore result, а не blanket ожидание общего DONE.','Unified8afbbc8 разрешает оба session codec/restore result refs; незакрытых S2 source dependencies нет. Общая квалификация S5 и независимая приёмка отдельны.')
 s=s.replace('Two normal-session/restore codec references are tracked separately.','Both normal-session/restore codec references are now resolved on unified8afbbc8.')
 s=s.replace('Pinned source is 110ad669ccc18c992d1ff87a97052574f197bb06.','Pinned source is '+S+'.')
 s=s.replace('## Текущий common source fa09dda: завершённые доступные UX/API привязки','## Текущий unified source8afbbc8: завершённые UX/API привязки')
 p.write_text(s.rstrip()+'\n')
p=R/'05_UX.md';s=p.read_text();s+='''

## Final current private boundaries

All six OP_CASE descriptors accept only TENANT target scope, with actual private OpSession/assigned case authority; GLOBAL_OWNER/tenant Cookie/deployment JIT cannot substitute. Status remains reachable ABSENT/PENDING before approved content access. For diagnostic rows, operation_id=NULL requires operation_state=NULL and attempt_state=NULL; a nonnull actual Operation ID requires its actual nonnull state. No fake Operation is created. Generic verified-identity compatibility shape is never an enabled concrete authentication/new-write arm. Own close is deny-only under the current own private session/case/Grant, admitted_proof=NULL; it requires no fabricated factor/proof/Approval and cannot grant content access or act for another principal. Product Approval rejects as DECLINED while product JitGrant rejects as REJECTED; separate deployment OpApproval remains its own enum.

The canonical private cookie secret tail and fixed SessionRestoreResult source close the previous two literal references. Ordinary bootstrap/session credentials remain separate from OP/cold authority. Fixed restore owner invalidates restored live sessions and writes the exact zero-live canonical result marker atomically; no rollback/timeout marker, no replayed authority, no blanket invalidation of new post-NORMAL logins or genesis. Cold readiness, real independent review and first-control barriers remain mandatory. These are completed document bindings, not executed provider/crypto/SQL/runtime behavior.
''';p.write_text(s)
