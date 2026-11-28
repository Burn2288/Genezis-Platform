# D2-CORRECTION-R1 document vectors

Current reproducible baseline is [V1 audit reproduction](../evidence/stream-5/V1_AUDIT_REPRODUCTION.json). It pins subject3564b6bc4273e6098aec05bdac487e7b91ca189b and audit ea3167e7b4751532341fb3df81c72e1861ae2130. Corrected schemas must be separately validated on their actual delivered SHA.

[Correction vector interface](CORRECTION_VECTOR_INTERFACE.json) maps every audit defect to acceptance A-69…A-78. A-69 is first MFA bootstrap with no pre-existing factor, separate from normal addition/recovery; A-70 is local-only proof binding to a mutation/receipt without invented Telegram Operation. A-71 reviews every transition; A-72 global/tenant scope and RESTORE; A-73 durable consumer/evaluation; A-74 anti-flood boundaries; A-75 saved initial spaces; A-76 migration restart; A-77 build/config; A-78 unified operational clock.

[Document checker interface](../evidence/stream-5/CHECK_INTERFACE.md) describes actual schema/ref/public/internal/calendar and transition/status/scope checks. [Conformance checker](../evidence/stream-5/checks/check_document_conformance.py) imports no product modules. All semantic cases remain NOT_RUN.

Corrected concrete requests/results and changed neighbor references are filled only from current canonical contracts. An interface awaiting a schema is not a delivered corrected fixture or a PASS claim.
