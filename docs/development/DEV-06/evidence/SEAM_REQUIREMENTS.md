# S5 consumer requirements and seam disposition

Chief published API_SEAMS.md at b68ade39e15e1a3f84192ebdec396c8c85943608.
The recovery mismatch below is resolved by DependencyReference::{Secret,Recovery}.
S5 now consumes the actual effective/resolver/snapshot APIs. Historical observations
below explain the earlier preparation boundary; they are not current blockers.

Chief owns the final import paths/signatures. S5 does not invent or implement
production seams. Until API_SEAMS.md is published, the integration test uses only
the accepted config module; runtime portions remain explicitly pending.

Observed published source mismatch to resolve before integration:

- S2 `0e5ec6c248f1ee373b1fb65bc9836049757a7414`, effective_config.rs, calls
  `SecretRef::parse_recovery` and stores every dependency as `SecretRef`.
- S3 `57871cdc70a8cf981eb4fb697097f3eb45045a2d` provides separate `RecoveryRef`,
  `RecoveryRef::parse` and `SecretResolver::resolve_recovery`; there is no
  `SecretRef::parse_recovery`. Generic SecretRef rejects slash-containing keys.
- Preserve the accepted recovery hierarchy/16-digit version/256-byte contract;
  do not narrow it to the generic single-key grammar to make imports compile.
  A typed dependency union with matching resolver dispatch is one compatible
  option; Chief and owners choose the actual API.

The test consumer needs:

1. EffectiveConfig construction from the one accepted loader, process-mode
   assertion and CLI provenance; all52 classifications and a listener plan.
2. Typed generic and recovery references without exposing their values in Debug.
3. Root-open/new FD resolver APIs, immutable-value short borrow, safe errors,
   authoritative epoch input/revoke and current credential-version/binding checks.
   Do not derive authority merely from the candidate reference or local cache.
4. Cache observability or deterministic private coverage for TTL60s; public API
   integration can additionally wait60s in a yielded subprocess. No production
   test flag or configurable UID/mode/size weakening is needed.
5. Immutable snapshot read handles, full candidate validation, version/parent
   checks, HOT/STATIC/FIXED decisions, atomic publication only after both CAS and
   mandatory audit, with unavailable-by-default production ports.
6. Startup stage observation: parse/validate before release; release before secret
   resolution; missing DB/CAS/Registry/OP/epochs cannot produce READY. Synthetic
   ports exist only in the integration test and cannot claim real authority.

S5 will use expose-style borrows only to calculate booleans. Never print,
serialize, hash or persist resolved values. Assertion failures must not include
actual values. Source synthetic fixture contents are the only allowed exception.

Directory/file mutations for cache tests are explicit test setup. Resolver and
snapshot production operations must not execute payload/SQL, open network sockets
or start listeners. Syscall tracing omits read/write buffers to avoid disclosure.
