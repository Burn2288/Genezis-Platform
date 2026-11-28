# CE11/12/13 targeted security review
Subject07595d0ec7151a2a3a88334879e193da2c9c6ed4. Root reviewer Stream4. Documentary only.

CE11 remains REVIEW_REQUIRED: DATA says immutable InitialSpacePolicy plus Community pointer CAS, but all resource.update and initial_spaces.publish requests must carry/check the same Community/config revision. A Resource.version CAS alone is insufficient. Verify stale Resource v6 after independent P4 publication cannot replace pointerP4 using oldP3 under unchanged Resource.version. Exact route request/schema+coordinator equality is the closure predicate, not immutable items alone.

CE13 remains REVIEW_REQUIRED: DATA reminder key includes resource/membership/entry_generation/policy revision and last_admitted_at on that episode row. This supplies per-episode rolling scheduling; it does not alone prove one notice per subject/Community across a new resource, policy revision or reentry. Shared suppression must lock unique(tenant,community,subject,notice_kind), check now>=next_eligible_at and atomically advance by86400s across all episode routes. UTC_day effect key is secondary. UNKNOWN preserves gate; cancellation does not automatically refund eligibility. Case23:59→00:01 is denied even across changed policy/episode. S4 own rules specify this shared authority.

CE12 exact IP caller reachability is reviewed by auth/storage component; a generic internal transition alias cannot replace a typed public→coordinator→writer chain. This file claims no full IP closure.
