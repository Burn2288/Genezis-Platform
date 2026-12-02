# New S3 recheck 07595d0

Reviewed 07595d0ec7151a2a3a88334879e193da2c9c6ed4 immediately after publication, following a59c7f9 review.

Resolved:
- Migration plan includes typed PREVIEW/COMMIT; start includes ACTIVATE/AUTHORIZE_ENFORCEMENT. UX can use the existing selected endpoints.
- Enrollment begin returns PENDING.
- Preferences authoritative presentation_preferences, community.description writer and onboarding_reminder producer are now explicitly documented in §09, with scoped keys/CAS/restart rules.
- Reminder next eligibility is24h after admission and UNKNOWN preserves suppression. Day key is secondary.
- All127 UX actions now use exact current request/result/error refs, authority and tx; all105 journey rows rejoined this source.

Remaining exact defects:
- CR-11.ticket.assign ST-054 still only OPEN→ASSIGNED; accepted change-assignee in ASSIGNED/IN_REVIEW lacks state-preserving transitions.
- CR-11.ticket.reply result enum still omits RESOLVED while ST-055 permits RESOLVED→SAME.
- ST-058 still says PROPOSED7-day; must use selected delegated cutoff.
- CE-R1-11 shared configuration CAS across resource.update and initial_spaces.publish needs an explicit shared checked version/mandatory expectedpolicy revision. Generic community pointer CAS does not explain stale resourcev6/P3 versus newly publishedP4. Exact UI must transmit the selected configuration revision returned by a defined read.
- Published S4 protection notice still UTC-day wording; normalize rolling24h for all notice types consistently.
- Manual protection start/read/stop must be reachable through exact typed public operation or explicit typed configuration payload; generic rule settings alone cannot imply these fields.

Integrated branch still1314c17 at this review and contains older UX denominator. Final integrated-SHA review cannot be truthfully claimed yet. No new children launched; both previous reviewers completed.
