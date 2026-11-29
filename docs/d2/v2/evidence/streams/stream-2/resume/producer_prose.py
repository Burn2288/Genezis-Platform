from pathlib import Path
R=Path('docs/d2/v2');S='110ad669ccc18c992d1ff87a97052574f197bb06'
for name in ['05_UX.md','06_ONBOARDING.md','07_SUPPORT_ENTITLEMENTS_UX.md']:
 p=R/name;s=p.read_text();a=s.index('### D2-RESUME-01: current common and private-source readback');b=s.find('\n## ',a+5);end=b if b>=0 else len(s)
 s=s[:a]+'''### D2-RESUME-01: actual producer readback

Current common source110ad669ccc18c992d1ff87a97052574f197bb06 includes byte-exact S4 private673a987 and actual bootstrap/OP_CASE producer joins. S1 build/readiness41bf4b678613ebe764b8507af6bf57a8914f2726 supplies the matching config/readiness boundary. [Producer readback](evidence/streams/stream-2/resume/PRODUCER_READBACK.json) records seven bootstrap owner sources, actual Grant/Approval/proof/read joins and exact unchanged-input applicability for the nine prior schema witnesses; those cases were not rerun. All146 Registry actions are pinned to actual current definitions; eight private bootstrap adapters and cold ports remain outside that denominator. Two literal protocol refs remain absent in this actual tree: PrivateCookieFrame and SessionRestoreResult. They are recorded as S2-SESSION-CODEC-REF and S2-RESTORE-RESULT-REF in the existing59-row evidence, not silently promoted from WIP. Available producer/UOW readback is complete; total S2 completion remains PARTIAL until these two schema refs resolve. Runtime/levels NONE, independent PASS not assigned.

'''+s[end:]
 s=s.replace('Next common integrated provider/session/nomination producer still needs final readback.','Actual common110ad669 provider/session/nomination source and same-UOW producer are now read back; normal private-cookie schema ref remains the separate bounded source blocker.')
 s=s.replace('S4 private meaning is read, while next common integrated source readback remains pending.','S4 private meaning and actual common110ad669 producer are read back; normal session codec/restore refs are bounded separately.')
 s=s.replace('Next common producer integration/source joins remain the next targeted readback.','Actual common110ad669 producer/read source joins are now read back.')
 s=s.replace('Common producer integration/source joins remain the next targeted readback.','Actual common110ad669 producer/read source joins are now read back.')
 s=s.replace('final exact common root/coordinator/writer/caller/UOW integration remains pending next S3 SHA.','actual common110ad669 root/coordinator/writer/caller/UOW integration has been read back. The unresolved normal-session codec reference still prevents claiming a fully closed source graph.')
 s=s.replace('full changed private-security readback remains pending.','changed private security/actual common producer readback is complete except the two explicitly named literal schema refs.')
 s=s.replace('Next common private codec/restore disposition must be read back explicitly.','Those two literal references are also still absent at110ad669 and are explicit S2 source blockers; no substitute schema is fabricated.')
 s=s.replace('next common source readback must confirm every startup/worker/OP/bootstrap gate and exact restore caller/UOW.','actual common110ad669 and S1 41bf4b6 readback confirms startup/worker/OP/bootstrap gates and fixed restore caller/UOW. The canonical SessionRestoreResult schema reference still does not resolve, so its exact digest codec is not declared complete.')
 s=s.replace('Private bootstrap/OP_CASE/cold source673a987 теперь опубликован и прочитан; final common producer/caller/UOW ещё требует следующего integrated S3 SHA. Наличие common поля не заменяет такую сверку.','Private bootstrap/OP_CASE/cold source673a987 и actual common110ad669 producer/caller/UOW прочитаны. Остаются два точных отсутствующих schema refs session codec/restore result, а не blanket ожидание общего DONE.')
 s=s.replace('Full private definitions now exist; only actual common producer integration/readback remains pending.','Full private definitions and actual common110ad669 producer/readback now exist; no blanket OP_CASE producer dependency remains. Two normal-session/restore codec references are tracked separately.')
 s=s.replace('Common/product source remains fa09ddae28765d35133a52ce5e535752a380c003','Common/product source is '+S)
 s=s.replace('Pinned source is fa09ddae28765d35133a52ce5e535752a380c003.','Pinned source is '+S+'.')
 p.write_text(s.rstrip()+'\n')
