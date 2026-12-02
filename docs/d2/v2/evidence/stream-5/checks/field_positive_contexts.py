"""Authored lifecycle/union contexts for field positives; never changes tested value.
These are shape fixtures, not authority/transaction/procedure execution evidence.
"""
import copy

def select_context(entity, field, value, base, published_records):
    # E2 settlement changes coupled accounting fields, not merely the state enum.
    # The selected current protocol uses a fixed10000 E1 liability in all phases.
    if entity == 'evaluation_reservation' and field in {'committed_plan_id','actual_compute_units'} and value is not None:
        candidate = copy.deepcopy(base)
        matched = field == 'committed_plan_id'
        actual = 300 if matched else value
        candidate.update(state='COMMITTED', completion_proven=True,
                         compute_units=10000, compute_upper_bound=10000,
                         actual_compute_units=actual, compute_debited=actual,
                         compute_refunded=10000-actual,
                         committed_plan_id=value if matched else None,
                         action_units=1 if matched else 0, event_units=1 if matched else 0,
                         lease_until='2026-11-28T20:00:20Z',
                         updated_at='2026-11-28T20:00:10Z',
                         expires_at='2026-11-29T20:00:00Z')
        candidate[field] = copy.deepcopy(value)
        yield candidate, 'proven E2 MATCH or zero-compute STOPPED settlement: original10000 liability, actual debit,10000-actual refund, whole-plan action/event counts only when plan exists'
        return
    if entity == 'step_up_proof' and field in {'state','binding_kind','operation_id','mutation_receipt_id'}:
        kind = base['binding_kind']
        if field == 'state' and value == 'BOUND': kind = 'LOCAL_MUTATION'
        elif field == 'binding_kind': kind = value
        elif field == 'operation_id' and value is not None: kind = 'EXTERNAL_OPERATION'
        elif field == 'mutation_receipt_id' and value is not None: kind = 'LOCAL_MUTATION'
        if kind in {'LOCAL_MUTATION','EXTERNAL_OPERATION'}:
            candidate = copy.deepcopy(base)
            external = kind == 'EXTERNAL_OPERATION'
            command = 'CR-08.restriction.apply.v1' if external else 'CR-09.rule.publish.v1'
            action = 'moderation.restrict' if external else 'rule.publish'
            tenant = candidate['scope'].get('tenant_id','fixture_tenant')
            candidate.update(binding_kind=kind,state='BOUND',version=2,
                             target_command=command,target_version=1,
                             target_scope={'kind':'TENANT','tenant_id':tenant},
                             operation_id='fixture_external_operation' if external else None,
                             mutation_receipt_id=None if external else 'fixture_local_receipt',
                             bound_at='2026-11-28T20:00:10Z',issued_at='2026-11-28T20:00:00Z',
                             updated_at='2026-11-28T20:00:10Z',expires_at='2026-11-28T20:02:00Z',
                             membership_epoch=1,binding_epoch=1)
            candidate['scope'].update(kind='TENANT',tenant_id=tenant,action_id=action,
                                      resource_id='fixture_resource',target_command=command,
                                      target_kind='MODERATION_RESTRICTION' if external else 'RULE_VERSION',
                                      target_mode='CREATE' if external else 'EXISTING',
                                      target_id='fixture_prospective_restriction' if external else 'fixture_rule_version',
                                      target_version=1,membership_epoch=1,binding_epoch=1,
                                      deadline_at='2026-11-28T20:02:00Z')
            candidate[field] = copy.deepcopy(value)
            yield candidate, 'bound proof with coherent local rule-publication or external restriction target/action, XOR binding, epochs and issuance/binding/expiry times; synthetic hashes/IDs are shape data, not verified crypto/authority evidence'
            return
    # Prefer an actual source-published full record in the selected lifecycle state.
    for record in published_records:
        if record.get('entity') == entity and record.get('fixture', {}).get(field, object()) == value:
            candidate = copy.deepcopy(record['fixture'])
            candidate[field] = copy.deepcopy(value)
            yield candidate, 'source full-state/entity fixture ' + str(record.get('transition_id', entity))
    if entity == 'custody_intake' and field == 'verified_phase_ref' and value is not None:
        for record in published_records:
            fixture = record.get('fixture', {})
            if record.get('entity') == entity and fixture.get('state') == 'VERIFIED' and fixture.get('verification_attestation'):
                candidate = copy.deepcopy(fixture)
                candidate[field] = copy.deepcopy(value)
                context = candidate['verification_attestation'].get('context', {})
                for name in ['tenant_id','actor_id','audience','control_evidence_id','control_evidence_revision']:
                    if name in candidate and name in context: context[name] = candidate[name]
                yield candidate, 'custody VERIFIED source full-state context with non-null verifier attestation; opaque phase reference boundary preserved'
                break
    candidate = copy.deepcopy(base)
    notes = None
    scoped = {'session','privacy_watermark','privacy_store_ack','mutation_receipt',
              'consumer_application','presentation_preferences','idempotency_record','session_refresh_use'}
    if entity in scoped and field in {'scope_kind','tenant_id','global_owner_id'}:
        global_scope = ((field == 'scope_kind' and value == 'GLOBAL_OWNER') or
                        (field == 'tenant_id' and value is None) or
                        (field == 'global_owner_id' and value is not None))
        candidate.update(scope_kind='GLOBAL_OWNER' if global_scope else 'TENANT',
                         tenant_id=None if global_scope else 'fixture_tenant',
                         global_owner_id='fixture_global_owner' if global_scope else None)
        notes = 'entity allOf owner-scope branch: exactly one tenant/global owner'
    elif entity == 'resource_control_attempt':
        binding_fields = {'binding_id','binding_version','binding_epoch','credential_epoch'}
        existing = candidate.get('source_kind') == 'EXISTING_BINDING'
        if field == 'source_kind': existing = value == 'EXISTING_BINDING'
        elif field in binding_fields: existing = value is not None
        candidate.update(source_kind='EXISTING_BINDING' if existing else 'CANDIDATE_TOKEN',
                         binding_id='fixture_current_binding' if existing else None,
                         binding_version=1 if existing else None,
                         binding_epoch=1 if existing else None,
                         credential_epoch=1 if existing else None,
                         created_at='2026-11-28T20:00:00Z',
                         deadline='2026-11-28T20:00:30Z')
        if field == 'evidence_id' and value is not None:
            candidate.update(state='VERIFIED',reason_code='VERIFIED',version=2,
                             updated_at='2026-11-28T20:00:10Z')
        notes = 'resource-control source XOR: existing current binding tuple versus ephemeral candidate; VERIFIED evidence reference only after terminal T1. Synthetic IDs do not prove FK/provider/authority.'
    elif entity == 'step_up_proof':
        kind = candidate['binding_kind']
        if field == 'state' and value == 'BOUND': kind = 'LOCAL_MUTATION'
        elif field == 'binding_kind': kind = value
        elif field == 'operation_id' and value is not None: kind = 'EXTERNAL_OPERATION'
        elif field == 'mutation_receipt_id' and value is not None: kind = 'LOCAL_MUTATION'
        candidate.update(binding_kind=kind, state='ACTIVE' if kind == 'UNBOUND' else 'BOUND',
                         operation_id='fixture_external_operation' if kind == 'EXTERNAL_OPERATION' else None,
                         mutation_receipt_id='fixture_local_receipt' if kind == 'LOCAL_MUTATION' else None,
                         bound_at=None if kind == 'UNBOUND' else '2026-11-28T20:00:00Z')
        notes = 'proof allOf: ACTIVE/UNBOUND or BOUND exact LOCAL_MUTATION/EXTERNAL_OPERATION reference'
    elif entity == 'factor_enrollment':
        kinds = {'FIRST_FACTOR':'permit_id','RECOVERY':'recovery_authorization_id',
                 'ADDITIONAL':'authorizing_proof_id','INVITED_FIRST_FACTOR':'invited_permit_id'}
        kind = candidate['admission_kind']
        if field == 'admission_kind': kind = value
        elif field in kinds.values():
            if value is not None: kind = next(k for k,v in kinds.items() if v == field)
            elif kinds[kind] == field: kind = next(k for k,v in kinds.items() if v != field)
        candidate['admission_kind'] = kind
        for name in kinds.values(): candidate[name] = 'fixture_admission_reference' if name == kinds[kind] else None
        if field == 'state' and value == 'VERIFIED': candidate['factor_id'] = 'fixture_verified_factor'
        notes = 'enrollment oneOf/allOf: selected admission kind with one exclusive authorizer; VERIFIED has factor'
    elif entity == 'evaluation_reservation' and field in {'committed_plan_id','actual_compute_units'} and value is not None:
        candidate.update(state='COMMITTED', completion_proven=True, actual_compute_units=0,
                         committed_plan_id='fixture_committed_plan')
        notes = 'reservation completed-proven E2 branch; RESERVED/ambiguous R have NULL actual/plan'
    elif entity == 'admission_space_grant':
        denied = ((field == 'outcome_code' and value == 'DENIED') or
                  (field == 'access_grant_id' and value is None) or
                  (field == 'denial_reason' and value is not None))
        candidate.update(outcome_code='DENIED' if denied else 'GRANTED',
                         access_grant_id=None if denied else 'fixture_access_grant',
                         denial_reason='RESOURCE_REMOVED' if denied else None)
        notes = 'admission terminal outcome allOf: GRANTED grant reference or DENIED reason, no invented grant'
    elif entity == 'evaluation_commit' and field == 'reservation_id' and value is None:
        candidate.update(status='STOPPED', actual_units=0, committed_intents=0, plan_id=None)
        notes = 'reservation-free STOPPED receipt allOf, zero actual/intent cost and no plan'
    elif entity == 'invited_factor_permit':
        transfer = ((field == 'source_kind' and value == 'OWNER_TRANSFER') or
                    (field == 'team_invitation_id' and value is None) or
                    (field == 'owner_transfer_id' and value is not None))
        candidate.update(source_kind='OWNER_TRANSFER' if transfer else 'TEAM_INVITATION',
                         team_invitation_id=None if transfer else 'fixture_team_invitation',
                         owner_transfer_id='fixture_owner_transfer' if transfer else None)
        notes = 'invited permit allOf: exactly selected invitation or owner-transfer source'
    elif entity == 'sealed_credential' and field == 'encrypted_blob' and value is None:
        candidate['state'] = 'REVOKED'
        notes = 'sealed credential ciphertext erasure allowed only terminal REVOKED/EXPIRED'
    if notes:
        candidate[field] = copy.deepcopy(value)
        yield candidate, notes
