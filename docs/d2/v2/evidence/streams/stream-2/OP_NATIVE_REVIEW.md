# Personal OP upstream review

Exact source S4 cd4096ba08bf4c8bb325a7682feb438eb55160f8, tree aecfd047d81b8a0abac47c3cc4c5b3e9bc2c4e93. Read OP_SECURITY, OP_CONTRACTS, OP_S3_DELTA, OP_INTERNAL_PORTS and own UX/CLI schema definitions. No children launched/resumed. Existing no-subagent directive remains effective; undefined text in dispatch does not replace it.

Ten exact published OP contracts added to source-labelled OP_NATIVE mappings.139rows represent129current S3+10published S4, not a false claim of integrated S3 catalog139. Each OP row contains exact request/result definitions, OpError enum and pinned request/result/error refs, capability/assurance and fixed coordinator. All ten use separate OP origin/path/realm and OP_AUTH, not tenant cookie login. Primitive session/initiator secrets go only through protected FD/private headers stripped before handler; no raw provider assertion in general body.

Producer/consumer readback:
- LOGIN challenge→signed registered broker request→private provider FIDO2 assertion→COORD-op.login→OpPrincipal/Factor/Session/assertion receipt/challenge consume.
- STEP_UP→fresh provider assertion→OpProof; case open is reachable before JIT.
- REQUESTED JIT→independent AUTHORIZER fresh decision proof→OpApproval/ACTIVE grant; scope derives only from signed roster and immutable target.
- auth export is local formatter, not capability issuer. Config controller checks each fresh ConfigMigrate frame/step, same-PG proof+execution receipt+SQL UOW, external head checks outside local atomicity.
- OP control plane remains available during product maintenance; tenant installation and empty OP schema create no identity.
- Missing handle, lost issued secret, current revoke/expiry and external dual-control recovery have explicit routes without secret reissue or tenant bypass.

Finite three-level oracles:
FUNCTIONAL_TEST: synthetic provider/roster with distinct requester/authorizer, empty local store login, private FD routing, lost-handle cases, no secret stdout, one authorized step and refusal before approval. Mock provider explicitly labelled; achieved NONE.
STANDARD: selected real FIDO2/provider and independently provisioned people/trust, SQL concurrency/audit outage/revocation and per-step expiry/restore drills. Inputs must be validated before future exercise.
HIGH_PRODUCTION: bounded capacity/fault/provider compromise and dual-control recovery, current-head consistency and receipt/retention verification against agreed limits. None executed.

Remaining integration: S3 must publish OP namespace Registry/storage/transitions/descriptors and actual combined count; add-resource logical admission still awaiting exact producer. These are engineering source dependencies, not owner choices. No new concrete contradiction found in this bounded native UX reading. Final peer/integrated-SHA qualification remains open.
