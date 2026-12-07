# DEV-28 final independent audit — 2026-12-07

Auditor #9. PASS_FOR_DEV_28_FUNCTIONAL_TEST_SCOPE. DEV-28=ACCEPTED_PENDING_MERGE. Engineering 100%; acceptance 10/10.

## Identity and evidence
- Main control c77318d9363f99cfdfb9e25bf8cab41a91197348 unchanged.
- Accepted Delivery be0b41ad0e5d97e67dee2089b2689781110cf0b8 (reported tree 29eeffe3652bc15d57a45b138f4405a2df58cbd8).
- Tested Source 746429ca88a02441765fefe6cf7579b3b9e6fc15; manifest verified tree 11615df9ba59403596316bc51b66c751259fee6b.
- GitHub compare independently confirmed exact remote main and delivery HEAD; Tested Source to Delivery ahead 2 behind 0, 26 docs/evidence paths only. Prior delivery to corrected source contains two code/test files and two stream reports. Previous functional-07 archive unchanged in checked diff. CI applicability PASS.
- CI https://github.com/Burn2288/Genezis-Platform/actions/runs/47778298620 job 146490812218 success. Functional artifact 16041782704, screenshots 16041663268. Manifest/stdout independently read, 10/10 markers, 38.78s, runner exit 0, cleanup true.

## Disposition
B28-01 RESOLVED_FOR_FUNCTIONAL_TEST_SCOPE. Actual analytics.rs lines 816–990 inspected: zero excluded_non_comparable_count for suppressed discrepancy; top-suppressed groups/cursor removed; top suppression covers reentry; suppressed choice/campaign fields masked and small hidden UNKNOWN contribution omitted from returned unknown_count. Denominator-floor k=3 accepted only for declared synthetic contour. CI vector remains completion 10/12, observed 7/10, campaign 4/10, discrepancy 1/3, reentry 3/15; correction discrepancy 2/3, post-delete answered 9, stale cursor 409. This is not a guarantee of statistical privacy for real data or arbitrary combinations of queries; production suppression policy requires separate qualification. Residual combination/inference risks remain for STANDARD.

## Original criteria
C01 PASS integrated build; C02 PASS observed capture; C03 PASS campaign/self-report separation; C04 PASS first/last and confirmed reentry; C05 PASS scoped source read/correction; C06 PASS deletion/privacy consistency within current synthetic contour; C07 PASS metric correctness; C08 PASS time/coverage/suppression within synthetic policy; C09 PASS authority/isolation/durability; C10 PASS integrated browser/visual evidence. Prior source inspection plus corrected source and CI support verdict within current scope.

## Visual review
Independently downloaded screenshot ZIP 16041663268. SHA256 572ac9339f0d34a1b8c60554455d6d6e1fb60eaf2136ebc49c815d2cff1eec5f matches GitHub digest. All 18 original PNG decoded; byte sizes/dimensions/hashes checked against manifest; 18 unique digests. All 18 directly viewed via contact sheets. Suppressed cohort shows explicit suppression; empty cohort shows no data; source correction/delete flows visible. V28-01 nonblocking for FUNCTIONAL_TEST: UNKNOWN Answers card shows 0 even when small hidden UNKNOWN contribution is omitted; future UI must label visible-only counts or show suppression rather than imply full count. Tall mobile header, technical terminology and internal IDs remain visual notes. No final owner design approval.

## Boundaries
Read-only GitHub source/CI review and original PNG inspection, no independent runtime rerun. Functional ZIP not separately downloaded; tree SHA from manifest/ROOT rather than direct tree API; swarm states reported by ROOT. GUI_NOT_RUN=false; TELEGRAM_LIVE_GUI_NOT_RUN=true; audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST; production_ready=false; achieved_level=NONE. F14-01/F14-02/F17-02 deferred to later FUNCTIONAL_TEST, F17-01 to STANDARD. Existing DEV-26 multi-representation limitation retained. DEV-01–24 CLOSED_MERGED, DEV-25–28 ACCEPTED_PENDING_MERGE. 28/36 accepted (77.78%), 24/36 merged (66.67%), cycle DEV-25–30 4/6. Main and product branch not modified by auditor. DEV-29 requires explicit owner authorization; no product merge authorized.
