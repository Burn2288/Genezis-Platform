# DEV-36 Stream 2 (S2) Report -- Support Tickets, Hours, Appeals & Diagnostic Link (`portal/support.rs`)

- **Stream:** `s2` (`Genezis_Platform_Stream 2`, executed personally without subagents or extra AI sessions)
- **Active Level:** `FUNCTIONAL_TEST` (`production_ready=false`, `achieved_level=NONE`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`)
- **Branch:** `s2-dev36`
- **Base Commit (Wave 1 Merge):** `00de8c14fc68f937ac2b00ab738c3ac3b633d8f0` (tree `5304c18fd9b5166a337e111d32b08e185622bc3a`)

## Exclusive Owned Files Modified / Added

1. `crates/runtime/src/core_ops/portal/support.rs` -- Full implementation of all 11 `CR-11.*` support, availability, appeal, and redacted diagnostic link handlers preserving exact Wave 1 signatures, plus inline `#[cfg(test)] mod tests`.
2. `docs/development/DEV-36/stream-2/REPORT.md` -- This stream delivery report.

Zero files outside `S2` exclusive ownership were created or modified.

## Implemented Handlers & Invariants (11/11)

1. `handle_ticket_get_availability` (`CR-11.ticket.get_availability.v1`, read-only): enforces `PortalSupportRead`, tenant isolation (`404 COMMUNITY_NOT_FOUND` on foreign/missing community), returns `support_hours_to_wire`.
2. `handle_ticket_create` (`CR-11.ticket.create.v1`, mutating): enforces `PortalSupportSelf`, `idempotency_key`, `expected_version >= 1`, `GENERAL` or `APPEAL` (requiring non-empty tenant-scoped `restriction_id` owned by caller unless `PortalSupportTeam`; `400` if missing, `404` if missing/foreign).
3. `handle_ticket_list` (`CR-11.ticket.list.v1`, read-only): enforces `PortalSupportRead`, `view="QUEUE"` requires `PortalSupportTeam` (`403` for member), `view="MY"` scopes strictly to caller's tickets, filters `INTERNAL` messages for non-team callers.
4. `handle_ticket_read` (`CR-11.ticket.read.v1`, read-only): `404` if missing or foreign tenant, `403` if neither author nor `PortalSupportTeam`, hides `INTERNAL` messages for non-team authors.
5. `handle_ticket_assign` (`CR-11.ticket.assign.v1`, mutating): requires `PortalSupportTeam`, pre-CAS idempotency, CAS `expected_version == ticket.version` (`409 VERSION_CONFLICT`), transitions `Open`/`Reopened -> Assigned`.
6. `handle_ticket_reply` (`CR-11.ticket.reply.v1`, mutating): `PortalSupportSelf` for `PUBLIC` on own ticket; `PortalSupportTeam` required for `INTERNAL` notes or replying to another user's ticket; rejects closed tickets (`409 TICKET_CLOSED`); CAS `expected_version == ticket.version`.
7. `handle_ticket_escalate` (`CR-11.ticket.escalate.v1`, mutating): requires `PortalSupportTeam`, CAS `expected_version == ticket.version`, transitions to `Escalated` with `escalated_queue_id`.
8. `handle_ticket_close` (`CR-11.ticket.close.v1`, mutating): requires `PortalSupportTeam`, non-empty `resolution_note` (`400` if blank), CAS `expected_version == ticket.version`, transitions to `Closed`.
9. `handle_ticket_reopen` (`CR-11.ticket.reopen.v1`, mutating): own closed ticket or `PortalSupportTeam`, requires `state == Closed` (`409 INVALID_STATE` otherwise) + exact CAS `expected_version == ticket.version` (`409 VERSION_CONFLICT`), transitions to `Reopened` and appends public message.
10. `handle_appeal_review` (`CR-11.appeal.review.v1`, mutating): requires `PortalSupportAppeal`, CAS `expected_version == ticket.version`, updates ONLY `ticket.restriction_id` (`UPHOLD -> UPHELD`, `OVERTURN -> OVERTURNED`, `REDUCE -> REDUCED`) leaving all sibling restrictions untouched.
11. `handle_ticket_link_diagnostic` (`CR-11.ticket.link_diagnostic.v1`, mutating): requires `PortalSupportTeam`, CAS `expected_version == ticket.version`, links tenant-scoped `OP_REDACTED` diagnostic ref (`404` on foreign/missing diagnostic) without expanding tenant visibility.

## Inline Unit Tests Added (`crates/runtime/src/core_ops/portal/support.rs`)

1. `ticket_lifecycle_isolates_internal_notes_enforces_cas_and_links_redacted_diagnostics` -- End-to-end availability read + foreign `404`, `GENERAL` ticket create, member `QUEUE`/`INTERNAL` `403`, assign + `INTERNAL`/`PUBLIC` replies, member `ticket.read` stripping `INTERNAL`, escalate, foreign diagnostic `404` + alpha `OP_REDACTED` link, early reopen `409 INVALID_STATE`, empty close `400`, close + stale CAS reopen `409 VERSION_CONFLICT` + valid reopen `REOPENED`.
2. `appeal_review_updates_only_target_restriction_leaving_sibling_untouched` -- Missing `restriction_id` `400`, `APPEAL` creation, member appeal review `403`, mod `OVERTURN` updating `restr-appeal-1` to `OVERTURNED` while `restr-sibling-2` remains completely untouched.

## Verification Note

- Local Windows host has no `cargo` toolchain installed; full compilation and test execution run in Linux CI (`ubuntu-24.04`, `cargo +1.85.0 test --locked`).
- Local Python static audit PASS on both owned files: LF-only (`0` CR), `0` tabs, `100%` ASCII, balanced delimiters, zero ambient wall-clock calls, zero Rust 1.85 let-chains, zero Rust 2024 reserved `gen` identifiers, explicit turbofish on `serde_json::from_value`, and all 11 exact Wave 1 signatures preserved.
