# R2 actual acceptance obligations

- A2-01-T01 — matched real installed deployment permits preparation, never READY.
- A2-01-T02 — individually valid mismatched config/protected deployment fails at release.
- A2-01-T03 — mismatch syscall proof no secretroot/file open.
- A2-01-T04 — invalid/expired authorization fails before secrets even with matchingID.
- A2-01-T05 — exactOpaqueId and safe non-echo diagnostics.
- A2-01-T06 — standaloneDEV05CLI/auditor controls preserved.
- A2-02-T01 — rootA:E1 resolve, revokeE1toE2, oldepoch refusal.
- A2-02-T02 — rootB change fails before open on sameport.
- A2-02-T03 — afterrootfailure E2toE1 refused/currentE2preserved.
- A2-02-T04 — rootB plus missingrequiredsecret fails without replacingresolver/history.
- A2-02-T05 — validrootAworks atE2 after rejectedpreparations.
- A2-02-T06 — same-root TTL60/cache/version/revoke retained.
- A2-02-T07 — ordinary and recovery references preserve retired-epoch protection.
- A2-02-T08 — staticrootchange publishes no snapshot/READY and requires externalrestartprovisioning.

See ENGINEER_PROMPT §§4–5 for exact acceptance properties. New production branches require actual independently provisioned synthetic context/signedrelease/readonlyserviceUIDroots and observable syscall evidence; cfgtestsuccessports alone are insufficient. Preserve all prior qualification groups; actual inventory determines new strict denominators.
