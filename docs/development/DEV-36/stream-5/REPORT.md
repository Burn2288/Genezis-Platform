# DEV-36 Wave 2 Stream 5 Report (Voluntary Profile & Global Handle Registry / `portal/profile_handle.rs`)

- **Stream:** `S5` (single operator, zero subagents / nested AI delegation)
- **Branch:** `s5-dev36`
- **Base Wave 1 SHA:** `00de8c14fc68f937ac2b00ab738c3ac3b633d8f0` (tree `5304c18fd9b5166a337e111d32b08e185622bc3a`)
- **Governance Level:** `FUNCTIONAL_TEST` (`audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`)

## Exclusive Owned Files Modified / Created

1. `crates/runtime/src/core_ops/portal/profile_handle.rs`
2. `docs/development/DEV-36/stream-5/REPORT.md`

No other files were touched (zero changes to `portal/{mod,model,authz,support,op_handoff,plans}.rs`, `browser_session.rs`, `Cargo.*`, `vendor/**`, `docs/d2/v2/**`, or historical `DEV-01..35/**`).

## Implemented Contracts (All 11 Wave 2 Handlers)

### Voluntary Profile Lifecycle (`CR-15.profile.*`)
1. `handle_profile_create` (`CR-15.profile.create.v1`): `PortalProfileSelf`, requires `opt_in == true` (`400`), defaults strictly to `visibility = PRIVATE` and `published_fields = []`, rejects duplicate active profile (`409 PROFILE_ALREADY_EXISTS`), supports idempotency and audit/commit receipt.
2. `handle_profile_read` (`CR-15.profile.read.v1`, read-only): `PortalProfileSelf`, returns `own_profile` (`null` if missing/deleted), `uid_active: true`, `delete_watermark`/`deleted_watermark`, and `cache_ack_generation`.
3. `handle_profile_update` (`CR-15.profile.update.v1`): `PortalProfileSelf`, exact CAS `expected_version == profile.version` (`409 VERSION_CONFLICT`), non-deleted check (`404`), idempotency, audit/commit receipt.
4. `handle_profile_publish` (`CR-15.profile.publish.v1`): `PortalProfileSelf`, exact CAS, validates `visibility` in `COMMUNITY | PUBLIC` and whitelisted `published_fields` (`display_name`, `bio`, `preferred_badge`).
5. `handle_profile_lookup` (`CR-15.profile.lookup.v1`, read-only): `PortalProfileVisible`, rejects foreign/deleted/private profiles with `404 PROFILE_NOT_VISIBLE`, enforces audience isolation (`PUBLIC` against `COMMUNITY`-only -> `403 AUDIENCE_FORBIDDEN`), checks `expected_generation` (`409 STALE_PROFILE_GENERATION`), and projects ONLY `published_fields`.
6. `handle_profile_unpublish` (`CR-15.profile.unpublish.v1`): `PortalProfileSelf`, exact CAS, resets `visibility = PRIVATE` and `published_fields = []` while preserving private draft fields, operational UID (`uid_active = true`), and handle reservations (`withdraw != delete`).
7. `handle_profile_delete` (`CR-15.profile.delete.v1`): `PortalProfileSelf`, exact CAS, requires non-empty `reason_code` and `confirmation_ref`, marks `deleted = true`, clears projection fields, increments `generation`, `profile_delete_watermark`, and `profile_cache_ack_generation`, returning `uid_active: true`.

### Global Handle Registry (`CR-16.handle.*`)
8. `handle_handle_availability` (`CR-16.handle.availability.v1`): `PortalHandleSelf`, normalizes handles via `normalize_global_handle` (`trim`, strip `@`, ASCII lowercase, `^[a-z0-9_]{3,24}$` -> `400 HANDLE_INVALID`), enforces per-caller lookup quota (`429 RATE_LIMITED` after >25 lookups), and NEVER exposes `owner_subject_id` or `tenant_id`.
9. `handle_handle_claim` (`CR-16.handle.claim.v1`): `PortalHandleSelf`, normalizes handle, returns `409 HANDLE_ALREADY_CLAIMED` if `Claimed` and `409 HANDLE_QUARANTINED` if `Quarantined`, otherwise claims atomically (`generation = 1` or post-reissue generation) with fresh `handle_link_token`.
10. `handle_handle_release` (`CR-16.handle.release.v1`): `PortalHandleSelf`, validates owner match (`403`), `Claimed` state, matching `generation` (`409 STALE_HANDLE_GENERATION`), and exact CAS `expected_version` (`409 VERSION_CONFLICT`), transitioning to `Quarantined`.
11. `handle_handle_reissue_review` (`CR-16.handle.reissue.review.v1`): `PortalHandleReissue`, enforces explicit `403 STEP_UP_REQUIRED` on missing proof and consumes single-use target-bound Step-Up proof via `consume_portal_step_up(..., "CR-16.handle.reissue.review.v1", Some(&reservation_id), true)` BEFORE CAS/mutation; validates `Quarantined` state, matching `generation` (`409 STALE_HANDLE_GENERATION`), and CAS; on `APPROVE`, advances `generation += 1`, rotates `handle_link_token`, and transitions to `Available` (or claims to `reclaim_to_subject_id` if provided).

## Unit Tests & Local Static Verification

- Added 2 end-to-end unit test suites in `crates/runtime/src/core_ops/portal/profile_handle.rs` covering:
  1. `voluntary_profile_lifecycle_private_default_audience_withdraw_and_delete`
  2. `handle_availability_privacy_rate_limit_claim_release_quarantine_and_step_up_reissue`
- Local Windows host lacks `cargo`; full Rust/Clippy/CI verification runs on Linux `ubuntu-24.04` CI.
- Local Python static audit PASS: LF-only (`0` CR), `0` tabs, trailing LF, `0` non-ASCII/Cyrillic, `0` let-chains, `0` reserved `gen` identifiers, `0` ambient clocks, `0` `E0502` two-phase borrow conflicts, balanced delimiters, all 11 Wave 1 handler signatures exact, `0` unused imports, and exact model struct field verification.
