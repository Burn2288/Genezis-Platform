# DEV-08 acceptance criteria

All criteria are mandatory. Expected results derive from cited frozen D2. Each actual row must record requirement ID, normative source, expected, actual, exit status, evidence path and exact source SHA. Mock is not evidence for PostgreSQL semantics.

A clean locked build; B confirmed atomic commit; C rollback leaves no mutations; D stale expected version rejected; E real concurrent CAS; F no lost update; G identical authorized replay; H differing payload conflict; I same-key concurrent requests execute once; J mandatory audit failure rolls back; K mutation/result/audit identity consistent; L transaction or ambiguous commit never false success; M no infrastructure authority bypass; N no sensitive diagnostics; O fail-closed startup preserved; P all previous DEV01–07 behavior preserved.

Retain Counter of 290 ordinary tests,11 historical isolated test names,160 actual isolated executions,68+21+8+2 rows and all inherited DEV01–06 counts. New test counts are additional, never substitutes. Boundary256/257 retained. Source vs delivery distinct; all consumed inputs preserved by path/mode/type/blob and program hashes. Concrete full scenario matrix follows normative review; unexecuted means NOT_RUN, not PASS.
