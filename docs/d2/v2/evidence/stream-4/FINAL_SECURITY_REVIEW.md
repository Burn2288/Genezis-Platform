# Current D2-R1 Stream 4 security review

Subject S3 766a6815221946a8b942e68df367a34b4c38bfc7, chief 5b85af8 and CE-R1-AUTH-01 at88be6df244f96f74ad4177898b6122c9d65f27a2, S5 994211e. This report is the current assessment of the older source-pinned reviews in this directory. Documentary validation only; product/runtime/live NOT_RUN and implementation NONE.

## Current findings

Bootstrap session and nominated staged project have a restricted path. FIRST_OWNER now names COORD-first-owner.activate.v1, expected Tenant.version, exact first grant/session promotion/local receipt/proof writes in one transaction. It creates no BotBinding effect. Typed public WebAuthn creation/request options and bounded raw registration/assertion inputs now have reachable producers and trusted verification. These close the original missing-path documentary findings AUTH-01/AUTH-02 and browser transport omission within this reviewed scope. Enrollment is PENDING, permit TTL300s, initial nominee plus ONE independent reviewer and lost-all recovery TWO reviewers are current. No independent physical-human identity proof is claimed.

Proof schema and §09 proof_binding_xor now enforce reference XOR for terminal states as well; §09 terminal rule requires retaining the previous binding arm. This closes the terminal-shape shortcut finding AUTH-04 as a documentary requirement. Execution of immutable historical binding is not tested.

CE-R1-AUTH-02 selects INVITED_FIRST_FACTOR for addressed zero-factor Admin/Moderator or transfer recipient in ACTIVE tenant. S3 still lacks its typed permit/admission/storage/status path. It must preserve current independent parent approval, issuer authority/epoch, expiry/revoke at issue/begin/complete and grant no tenant privilege before separate guarded acceptance. S4-R1-INVITED-01 remains OPEN.

Four substantive S3 rule/storage findings remain OPEN: phase-specific precharge writer still contains measured/min(remaining) assignment; zero-budget EvaluationCommit requires nonexistent reservation; protection mode/newcomer fact physical mapping lacks generation/coverage/counters and typed controls; AutomationWindow incorrectly reuses AuthorityScope TENANT/GLOBAL_OWNER instead of TENANT/RESOURCE. Exact evidence is RULES_DELTA and SCOPE_DOMAIN_REVIEW. Shared config CAS/reminder and other IP reachability received targeted inspection, not an exhaustive independent acceptance of all89 ports.

Canonical retry is RETRY-INDEXED-1, default5 total attempts including initial, hard10, indexed [1,5,30,120,600], provider retry_after lower bound and UNKNOWN reconciliation only. S3 §10 at the reviewed SHA still has8/jitter and needs synchronization. Daily backup/support/RPO/RTO profile stays OPS-DAILY-UTC-1. Operational storage9-record inventory and phase-zero trust/config/nonce procedures were published at4d1c1d2983cceeeb9e81a2f368ed8357e4b8e534 and remain documentary contracts.

## Own six packages

| Package | Assessment | Remaining boundary |
| --- | --- | --- |
| D2R1-S4-01 bootstrap/proof | Authored, current schema mapping reviewed; PARTIAL | INVITED_FIRST_FACTOR S3 integration and independent end-to-end walkthrough |
| D2R1-S4-02 anti-flood | Authored and document-validated; receive-time storage reviewed | Protection/newcomer record and control integration |
| D2R1-S4-03 evaluator budgets | Authored CE reserve-before-work protocol; PARTIAL | Exact precharge writer, zero-reservation receipt and quota scope kind |
| D2R1-S4-04 security/storage review | Targeted current review completed; PARTIAL | Open substantive findings above; no whole-packet PASS |
| D2R1-S4-05 build/config | Authored schemas/inventory/controller/phase-zero specification validated | Independent build/admission walkthrough; build/runtime NOT_RUN |
| D2R1-S4-06 operations | Authored profile and indexed retry schema validated | S3 retry propagation and integrated recovery walkthrough |

## Payload and validation

All changed payloads were inspected for credential/private-key/token/contact patterns and content provenance. Values are policy constants, public source identifiers or explicitly synthetic examples. No actual secrets or personal data identified; no replacement was required. Checks do not validate live credentials or deployment inputs. JSON schemas receive Draft202012 meta-validation; configuration fixture and bounded retry negatives are checked; matrix has127 unique operations. Manifest binds exact bytes/SHA256 and excludes itself. Final tree comparison precedes commit publication.

Children /root/auth, /root/ops and /root/rules completed their scoped edits/reviews. No additional children were created. The parent owns final review/publication. No product code, main merge, deployment or external messages are part of this payload.
