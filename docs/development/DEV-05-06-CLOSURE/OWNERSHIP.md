# Владение файлами закрытия

| Поток | Единственный редактор |
| --- | --- |
| S1 | GIT_INTEGRITY.json, evidence/git/** |
| S2 | .github/workflows/dev06-independent-qualification.yml, DEV_06_QUALIFICATION.md, evidence/qualification/** |
| S3 | CONTRACT_CHECKS.md, evidence/contract-checks/** |
| S4 | AUDIT_SCOPE_MATRIX.md, SECOND_AUDIT_HANDOFF.md, evidence/audit-scope/** |
| S5 | MERGE_CANDIDATE.md, evidence/integration/** |
| Chief | README, OWNERSHIP, ENGINEER_PROMPT, STREAM_REPORTS, CLOSURE_MATRIX, RESULT, HANDOFF, Draft PR |

Все работы выполняют пять существующих потоков лично. Второй аудитор назначается независимо от инженерных потоков. Подготовленный workflow запускает Главный аудитор после проверки и утверждения. Продуктовые изменения выполняются только по предметному согласованному замечанию.
