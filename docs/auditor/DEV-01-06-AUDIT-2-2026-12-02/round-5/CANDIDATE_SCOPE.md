# Round 5 · Candidate scope

Independent author `GENEZIS_Platform_Independent_Auditor_2`, the same dedicated Codex audit-only session. Designated publisher is the Chief Engineer on `integration/dev-01-06-audit-execution`.

| Subject | Commit | Tree |
|---|---|---|
| Qualified source X6″ | 5ea7d559705d36c132706d2bafbe35579a091a76 | b6c88b29f7a08f45c95902fd7b4b1ef78d8c1bc6 |
| Qualified delivery D6″ | 79dbc24efb5321bbffeb9e4b58e61fab88e53a82 | 443af156a49496721852a3edc6d7d2bdb525c640 |
| Candidate M″ | d374827c65771fe27d97251aa7688d7b77e88b35 | 99dc22c5391b864486bed72c5f06ebc3d7515489 |

| Scope | Candidate comparison | Audit status |
|---|---|---|
| DEV-01–04 | Exact inputs already assessed through round 4 are preserved from D6″. | Qualified-pair PASS. Candidate-level final decision pending the separate integrity job. |
| DEV-05 | Installed verifier and standalone CLI seam retain the qualified R2 blobs. | Qualified-pair PASS. Candidate-level final decision pending the separate integrity job. |
| DEV-06 | Startup comparison and resolver lifecycle fixes retain the qualified R2 blobs. | Qualified-pair PASS with A2-01 and A2-02 closed. Candidate-level final decision pending the separate integrity job. |
| Composition | All participating product paths and qualified outputs have identical path, mode, type and blob identifiers between D6″ and M″. | Qualified-pair PASS. Candidate-level final decision pending the separate integrity job. |

M″ has two parent commits, D6″ and original frozen M′. The first-parent comparison is against D6″. Main baseline `c40fefe4fd4641304b2aeb902df1263f8fd292a0` is an ancestor, and the frozen D2 tree is `edc8f929ceea476e7a3a269e6417b69d10247f5f` in X6″, D6″ and M″.

The independent candidate checker accounts for 9,694 entries. All 8,615 entries of D6″ are present with identical metadata and content IDs. The 1,079 additions match the complete path/mode/type/blob allowlist at `ce689f61ea60a05ea6d5ac37ff6db44d6b51a4fa`. They comprise 50 auditor paths, 1,028 development evidence paths and one executable qualification workflow. The workflow and its three collector/control inputs match the successful qualification control commit. Its only trigger is a push to `auditor/dev06-approved-qualification`, with read-only contents permission. It does not execute on a push to the candidate branch or main.

[Independent candidate check](CANDIDATE_CHECK.json) · [Checker](check-candidate.cjs)
