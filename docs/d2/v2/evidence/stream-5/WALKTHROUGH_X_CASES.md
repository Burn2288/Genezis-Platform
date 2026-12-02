# X-01…X-12 · конкретный документарный walkthrough

Этот разбор использует фактические request/result/initial rows из проверенного subject `3564b6bc4273e6098aec05bdac487e7b91ca189b`, `docs/d2/v1/examples/MULTISTEP_X_TRACES.json` и `SEMANTIC_X_VECTORS.json`. JSON ниже — точные исходные fixtures; они сохранены как контроль воспроизведения и не объявляются исправленными v2 DTO. Их параметры/статусы и transaction prose должны сверяться с текущим каталогом. Известные дефекты v1 не исправляются молча в исторической цитате. Конкретные исправляющие ветви взяты из текущего `examples/CORRECTION_SEMANTIC_CASES.json`; это documentary assertion vectors до rebind на окончательные entity/operation schemas S3/S4. Все runtime статусы NOT_RUN.

Для каждого X показаны точные initial rows, перечень public/internal request/result контролей и positive/negative/concurrent write sets. Это позволяет независимому reader увидеть конкретный вход и ответ, а не угадывать их по перечню семейств. Наличие schema-valid fixture не подтверждает сохранение state, authority или external effect. Окончательная замкнутость v2 дополнительно проверяет непрерывность server-returned IDs/versions между шагами, повторную авторизацию и actual records на каждом crash cut.


## Ограничение последовательности baseline и исправленный порядок v2

Нумерация ниже воспроизводит исходный массив fixtures, а не доказывает достижимость непрерывной последовательности. Повторно просмотрены все86 шагов. В baseline обнаружены конкретные ошибки связности, перечисленные здесь. Их нельзя закрыть простым schema PASS каждого payload. В исправленных X каждый successive selector приходит из предыдущего результата, expected_version берётся из текущего owning aggregate; terminal alternatives используют отдельную исходную копию. Таблица даёт ожидаемый state book для преобразования примеров, а JSON исторических контролей ниже сохраняется неизменным.

| Trace / контроль | Обнаруженная конкретная несвязность | Требуемый непрерывный state book либо отдельная ветвь v2 |
| --- | --- | --- |
| X-01 steps3→4→5→6 | activate возвращает binding ACTIVEv2, read затем STAGED/epoch1; rotatev2→ACTIVEv3, следующий read снова STAGED/epoch1. initial binding_X01 отличается от selector demo_binding_id | Один returned binding_id из stage используется дальше. Stagev1→activatev2ACTIVE→readACTIVE с текущимepoch→rotatev3ACTIVE с увеличеннымcredential epoch→read новойepoch. Loss-rights branch отдельно понижает readiness и явно объясняет observation. |
| X-02 steps1→2→3→4 | evaluate reference_id=demo_reference_id, establish challenge_id=demo_challenge_id. Invitation result id=demo_id, accept selector=demo_invitation_id. Один proof не покрывает две разные мутации | challenge_id берётся из evaluate.reference_id; fresh proof ID из establish. invite возвращает конкретный invitation ID, accept использует его. Transfer создаёт отдельный intent/proof и независимый approval; recipient accept использует отдельный recipient proof. |
| X-03 steps3→4→6→7→9 | form.read требует demo_submission_id ещё до onboarding.start, access.create result.id=demo_id, decide.request_id=demo_request_id; Home остаётся NOT_STARTED/NONE после SUBMITTED+approve | Public Home→onboarding.start возвращает submission ID и frozen form/default revision→form.read этогоID→source.submitv1→SUBMITTEDv2→access.request возвращает requestID→decide этогоIDv1→APPROVEDv2. До внешнейobservation Home показывает SUBMITTED и pendingdecision/effect; после подтверждения — currentmembership. |
| X-04 steps3→4→5 | Submittedv2 не отражён finalHome, где NOT_STARTED/nullsubmission; audience_bot_id отличается от requestedbot без declared mapping | Bind session к провереннойaudience из botselector. Start/submit в другомcommunity создают localIDB, finalHomeB хранит егоsubmissionv2 и не содержит tenantA payload. Linkage positive и no-linkage negative — отдельные branches от собственнойinit. |
| X-05 steps6→7 | GRANTEDv2→EXPIREDv3→REVOKEDv4 предполагает неперечисленный переход terminal grant; read spaces пуст и не подтверждает конкретнуюкарточку | Ветвь expiry начинается GRANTEDv2 и заканчивается EXPIREDv3; ветвь revoke независимо начинается GRANTEDv2 и заканчивается REVOKEDv3. Оба дают локальныйdeny, targetobservation/UNKNOWN удаления отдельно. Initialgrant и independentsanction остаются отдельнымиrecords. |
| X-06 steps4→5→6 | cancel ожидаетoperationv1 и возвращает CANCELLEDv2; затем reconcile сноваexpectedv1 и resultQUEUED. Это не legal последовательность | Unsents branch: QUEUEDv1→CANCELLEDv2→readCANCELLED. Possiblesend branch: RUNNINGv1→UNKNOWNv2→reconcileexpectedv2→подтверждённыйoutcome либоUNKNOWN; старый actorgrant не разрешает новуюотправку. Raceapprove/decline независимы на одномrequestv1. |
| X-07 steps3→4→6→8 | submitv1→SUBMITTEDv2, correctionexpectedv1 stale; deleteexpectedv2 ссылается на прежнююверсию; rejoin возвращает тотжеsubmissionv1, хотя этотIDужеудаляется | Существующая frozenformv1 поддерживает submitv1→v2; correctionexpectedv2→v3; deleteexpectedv3→v4DELETION_PENDING с отдельнымwatermarkID. Rejoinновойattempt возвращает новыйsubmissionID и принятуюcurrentformrevision, старыйanswer не переосмысляется. Analytics read интервал должен иметь from<to. |
| X-08 steps1→4 | profile.create PRIVATEfields{}, publishdisplay_name=Demo без preceding update; finaldelete имеет неподтверждённые cleanup states | Insert profile.update с ожидаемойversion1 и display_name=Demo, затем publishтекущейversion. Unpublishbranch сохраняетreservation; releasebranch сохраняетprofile; deletebranch запускает release/cleanup по выбранномуконтракту. Newclaimaftercooldown использует новуюgeneration и не наследует oldprofile/links. |
| X-09 steps1→2→5→6→7→8→9 | Saveaggregatev2 затемpreviewresultv1; evaluateNO_MATCH/action0, ноoperation.read использует несозданныйdemo_operation_id. Disabledrule повторноevaluate имеет NO_MATCHбез declaredstateguard | Различить aggregateversion от immutableRuleSpecversion. Publishиспользует currentaggregate CAS. MATCHpositive создаёт planID иoperationID; NO_MATCHbranch завершается безoutbox и читается поevaluationID. Kill-switchbranch проверяет previouslyplannedunsentintent, disablednewevaluate получаетRULE_DISABLED/STOPPED; старыйexacteventreplay возвращает прежнийвидимыйreceipt безfreshplan. |
| X-10 steps4→5→6→7 | JIT.request возвращает PENDING, diagnostics.read идёт до независимогоapproval/activeJIT. TicketkindHELP затем appeal.review и ticketversion1 конфликтуют с ужеIN_REVIEWv3 | Helpbranch: OPENv1→ASSIGNEDv2→IN_REVIEWv3→replyv4→RESOLVEDv5→CLOSEDv6. APPEALbranch отдельно начинается ticketkindAPPEAL и использует текущуюversion. OPbranch содержит request→independentapproval→activeJITread, только затемdiagnostics; close/revoke блокируетповтор. |
| X-11 steps1…4 | Разные delete/revoke/rotate/disable возвращают одинdemo_operation_id, что не доказывает разныеintents. Restoremetadata не содержит полный exact-scopegeneration quorum | Использовать разные operation/receipt refs для каждогоeffect; localdisable не требуетфиктивнойOperation. Backupдоchanges и журналпослеchanges имеют concretewatermarks. Storegenerationg2 получает manifestg2; oldg1ACK отклонён. Restoreчтениеоткрывается толькопослеallrequiredg2consumers. |
| X-12 steps1…5 | Отдельные validpreference/preview/Home fixtures не показывают downgrade, quotaCAS, advancedpreservation и текущуюlocaleversion | Две независимыеmutationslocalev1→v2 иplanv1→v2 имеют собственныеkeys/CAS. Послеdowngrade readexistingdata доступен, increaseoverFREEcap отклонён. RU/EN results одинаковы поIDs/authority, SIMPLEreadonlysummary сохраняетadvancedRuleSpechash. |
| Все protected/time-dependent ветви | Baseline scene at16:00Z содержит session/challenge/proof expires00:00Z того жедня; freshness не проходит | Исправленныйtrace устанавливает один явныйclock, issued_at иexpires_at поacceptedTTL. Обычная positiveветвь доexpiry; at==expiry отдельнаяnegative. Восстановленныйhistoricalreceipt не продлеваетsession/proofTTL. |

Неизвестные aggregate/response поля в этой таблице не создают новый API: точная структура приходит из итогового COMMAND_CATALOG/schema. Таблица фиксирует требуемую связность и конкретный дефект исходногоfixture; final JSON создаёт редакторexamples послеrebind. Пока runtimeстатус NOT_RUN и schema/type результата не проверена новойv2схемой, исправляющаяветвь остаётся документарнымassertion.

## X-01

Связанный исходный fixture — [многошаговый набор](../../../v1/examples/MULTISTEP_X_TRACES.json), scenario_id `X-01`.

### Начальные authoritative строки контрольного примера

```json
{
  "bot_binding": {
    "id": "binding_X01",
    "state": "STAGED",
    "version": 1,
    "credential_epoch": 1
  },
  "ownership_evidence": {
    "id": "evidence_X01",
    "actor_id": "owner_demo",
    "resource_id": "demo_resource_id",
    "verified": true
  }
}
```


### Шаг 1 · CR-01.project.create.v1

Baseline JSON Pointer `/traces/0/steps/0`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-01_step_1",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "name": "demo_name"
    },
    "idempotency_key": "idem_X-01_1",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-01.project.create.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-01_step_1",
    "result": {
      "id": "demo_id",
      "version": 1,
      "state": "STAGED"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-01.project.create.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "project.create",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Tenant + owner capability + audit + idempotency"
}
```


### Шаг 2 · CR-01.binding.stage.v1

Baseline JSON Pointer `/traces/0/steps/1`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-01_step_2",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "bot_id": "demo_bot_id",
      "secret_receipt_id": "demo_secret_receipt_id",
      "resource_id": "demo_resource_id"
    },
    "idempotency_key": "idem_X-01_2",
    "expected_version": 1,
    "security_references": {
      "proof_id": "proof_X-01_2"
    }
  },
  "request_schema": "schemas/CR-01.binding.stage.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-01_step_2",
    "result": {
      "binding_id": "demo_binding_id",
      "version": 1,
      "state": "STAGED",
      "operation_id": "demo_operation_id"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-01.binding.stage.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "binding.manage",
    "assurance": "STEP_UP_AND_APPLICABLE_APPROVAL",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Binding CAS + epoch + audit + outbox + idempotency"
}
```


### Шаг 3 · CR-01.binding.activate.v1

Baseline JSON Pointer `/traces/0/steps/2`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-01_step_3",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "binding_id": "demo_binding_id",
      "verification_id": "demo_verification_id"
    },
    "idempotency_key": "idem_X-01_3",
    "expected_version": 1,
    "security_references": {
      "proof_id": "proof_X-01_3"
    }
  },
  "request_schema": "schemas/CR-01.binding.activate.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-01_step_3",
    "result": {
      "binding_id": "demo_binding_id",
      "version": 2,
      "state": "ACTIVE",
      "operation_id": "demo_operation_id"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-01.binding.activate.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "binding.manage",
    "assurance": "STEP_UP_AND_APPLICABLE_APPROVAL",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Binding CAS + epoch + audit + outbox + idempotency"
}
```


### Шаг 4 · CR-01.binding.read.v1

Baseline JSON Pointer `/traces/0/steps/3`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-01_step_4",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "binding_id": "demo_binding_id"
    }
  },
  "request_schema": "schemas/CR-01.binding.read.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-01_step_4",
    "result": {
      "binding_id": "demo_binding_id",
      "binding_state": "STAGED",
      "binding_epoch": 1,
      "rights": {
        "can_invite_users": false,
        "can_restrict_members": false,
        "can_delete_messages": false
      },
      "guard_capable": false,
      "guard_assigned": false,
      "checked_at": "2026-11-28T00:00:00Z"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-01.binding.read.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "binding.read",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "visible binding",
  "transaction_write_set": "Read scoped latest rights projection"
}
```


### Шаг 5 · CR-01.binding.rotate.v1

Baseline JSON Pointer `/traces/0/steps/4`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-01_step_5",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "binding_id": "demo_binding_id",
      "secret_receipt_id": "demo_secret_receipt_id"
    },
    "idempotency_key": "idem_X-01_5",
    "expected_version": 2,
    "security_references": {
      "proof_id": "proof_X-01_5"
    }
  },
  "request_schema": "schemas/CR-01.binding.rotate.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-01_step_5",
    "result": {
      "binding_id": "demo_binding_id",
      "version": 3,
      "state": "ACTIVE",
      "operation_id": "demo_operation_id"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-01.binding.rotate.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "binding.manage",
    "assurance": "STEP_UP_AND_APPLICABLE_APPROVAL",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Binding CAS + epoch + audit + outbox + idempotency"
}
```


### Шаг 6 · CR-01.binding.read.v1

Baseline JSON Pointer `/traces/0/steps/5`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-01_step_6",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "binding_id": "demo_binding_id"
    }
  },
  "request_schema": "schemas/CR-01.binding.read.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-01_step_6",
    "result": {
      "binding_id": "demo_binding_id",
      "binding_state": "STAGED",
      "binding_epoch": 1,
      "rights": {
        "can_invite_users": false,
        "can_restrict_members": false,
        "can_delete_messages": false
      },
      "guard_capable": false,
      "guard_assigned": false,
      "checked_at": "2026-11-28T00:00:00Z"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-01.binding.read.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "binding.read",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "visible binding",
  "transaction_write_set": "Read scoped latest rights projection"
}
```


### Отказные и конкурентные контрольные записи

```json
{
  "vector_id": "X-01.positive",
  "prestate": {
    "bot_binding": {
      "id": "binding_X01",
      "state": "STAGED",
      "version": 1,
      "credential_epoch": 1
    },
    "ownership_evidence": {
      "id": "evidence_X01",
      "actor_id": "owner_demo",
      "resource_id": "demo_resource_id",
      "verified": true
    }
  },
  "request": {
    "request_id": "request_X-01",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "bot_id": "demo_bot_id",
      "secret_receipt_id": "demo_secret_receipt_id",
      "resource_id": "demo_resource_id"
    },
    "idempotency_key": "idem_X-01",
    "expected_version": 1
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "local_outcome": "COMMIT",
    "transaction_write_set": [
      {
        "table": "bot_binding",
        "key": "binding_X01",
        "set": {
          "version": 2,
          "state": "STAGED",
          "secret_receipt_id": "demo_secret_receipt_id"
        }
      },
      {
        "table": "outbox",
        "key": "verify_X01",
        "set": {
          "effect": "VERIFY_RIGHTS",
          "binding_epoch": 1
        }
      }
    ],
    "atomic_includes": [
      "redacted audit record",
      "idempotency digest/result for mutation"
    ],
    "external_effect": "separate Operation after commit; never in local transaction",
    "recovery_and_ui": "Binding remains staged until independently verified rights; loss of rights closes effects, recovery rechecks epoch and ownership"
  },
  "authorityInvariants": [
    {
      "serverContext": "actor/tenant/resource derived from authenticated routing",
      "selectorAuthority": "none",
      "versionGuard": "compare expected_version against owning aggregate when mutation; read projection uses current scope",
      "on_failure": "safe canonical authorization/state/CAS error before owning write"
    }
  ],
  "runtime_status": "NOT_RUN"
}
```

```json
{
  "vector_id": "X-01.negative",
  "prestate": {
    "bot_binding": {
      "id": "binding_X01",
      "state": "STAGED",
      "version": 1,
      "credential_epoch": 1
    },
    "ownership_evidence": {
      "id": "evidence_X01",
      "actor_id": "owner_demo",
      "resource_id": "demo_resource_id",
      "verified": true
    }
  },
  "request": {
    "request_id": "request_X-01",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "bot_id": "demo_bot_id",
      "secret_receipt_id": "demo_secret_receipt_id",
      "resource_id": "demo_resource_id"
    },
    "idempotency_key": "idem_X-01",
    "expected_version": 1
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "error_code": "FORBIDDEN",
    "transaction_write_set": [],
    "effect_count": 0,
    "audit": "redacted denial if audit available; no raw proof/answers",
    "recovery_and_ui": "Binding remains staged until independently verified rights; loss of rights closes effects, recovery rechecks epoch and ownership"
  },
  "authorityInvariants": [
    {
      "serverContext": "actor/tenant/resource derived from authenticated routing",
      "selectorAuthority": "none",
      "versionGuard": "compare expected_version against owning aggregate when mutation; read projection uses current scope",
      "on_failure": "safe canonical authorization/state/CAS error before owning write"
    }
  ],
  "runtime_status": "NOT_RUN"
}
```

```json
{
  "vector_id": "X-01.concurrent",
  "prestate": {
    "bot_binding": {
      "id": "binding_X01",
      "state": "STAGED",
      "version": 1,
      "credential_epoch": 1
    },
    "ownership_evidence": {
      "id": "evidence_X01",
      "actor_id": "owner_demo",
      "resource_id": "demo_resource_id",
      "verified": true
    }
  },
  "request": {
    "request_id": "request_X-01",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "bot_id": "demo_bot_id",
      "secret_receipt_id": "demo_secret_receipt_id",
      "resource_id": "demo_resource_id"
    },
    "idempotency_key": "idem_X-01",
    "expected_version": 1
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "outcome": "VERSION_CONFLICT",
    "second_write_set": [],
    "recovery_and_ui": "Binding remains staged until independently verified rights; loss of rights closes effects, recovery rechecks epoch and ownership"
  },
  "authorityInvariants": [
    {
      "serverContext": "actor/tenant/resource derived from authenticated routing",
      "selectorAuthority": "none",
      "versionGuard": "compare expected_version against owning aggregate when mutation; read projection uses current scope",
      "on_failure": "safe canonical authorization/state/CAS error before owning write"
    }
  ],
  "runtime_status": "NOT_RUN"
}
```


### Исправляющие конкретные ветви v2

```json
{
  "case_id": "R1-BOOTSTRAP",
  "acceptance": [
    "A-69"
  ],
  "finding": [
    "D2-A01"
  ],
  "prestate": {
    "actor": "actor_first",
    "factor_count": 0,
    "verified_audience": "bot_A",
    "independent_review": {
      "reviewer": "reviewer_B",
      "state": "APPROVED"
    },
    "permit": {
      "subject": "actor_first",
      "audience": "bot_A",
      "purpose": "FIRST_FACTOR",
      "state": "ISSUED",
      "expires_at": "2026-11-28T12:05:00Z",
      "version": 1
    }
  },
  "positive": {
    "at": "2026-11-28T12:01:00Z",
    "enrollment_state": "PENDING",
    "ordinary_proof_required": false,
    "permit_state_after": "CONSUMED",
    "transaction": [
      "permit CAS1→2 CONSUMED",
      "durable enrollment PENDING version1",
      "redacted audit",
      "idempotency receipt"
    ]
  },
  "negative": [
    {
      "mutation": "permit.subject=other_actor",
      "expected": "DENY zero enrollment writes"
    },
    {
      "mutation": "at=2026-11-28T12:05:00Z",
      "expected": "EXPIRED permit zero enrollment writes"
    },
    {
      "mutation": "independent reviewer=actor_first",
      "expected": "DENY independent approval required"
    }
  ],
  "concurrent": {
    "interleaving": "two complete calls expected enrollment version1",
    "expected": "one VERIFIED enrollment and one ACTIVE factor; second returns same authorized receipt or CAS conflict; no duplicate factor"
  },
  "restart": {
    "durable": "consumed permit and PENDING enrollment survive crash",
    "expected": "resume same enrollment; do not consume another permit"
  },
  "integration_delta": "S3/S4 must provide actual bootstrap permit/enrollment request/entity/ports; fixture defines foundation obligations, not invented endpoint",
  "runtime": "NOT_RUN",
  "foundation_commit": "94f91d93dea8766845c2ff9eeab0e44c09b78508"
}
```


### Интерпретация crash/replay для этого пути

До commit binding activation повтор не имеет права открывать routing. После commit и потери ответа тот же ключ возвращает staged/active receipt по текущей видимости. После rotation epoch прежний callback не активирует новую версию. First-factor permit и enrollment нужны до защищённой activation, а исходный fixture с уже имеющимся owner их не доказывает.


## X-02

Связанный исходный fixture — [многошаговый набор](../../../v1/examples/MULTISTEP_X_TRACES.json), scenario_id `X-02`.

### Начальные authoritative строки контрольного примера

```json
{
  "tenant": {
    "id": "demo_tenant_id",
    "version": 1,
    "owner_id": "owner_demo"
  },
  "proof": {
    "id": "demo_proof_id",
    "actor": "owner_demo",
    "intent": "transfer_X02",
    "state": "ACTIVE"
  },
  "approval": {
    "id": "demo_approval_id",
    "approver_id": "approver_other",
    "intent": "transfer_X02",
    "state": "APPROVED"
  }
}
```


### Шаг 1 · CR-14.assurance.evaluate.v1

Baseline JSON Pointer `/traces/1/steps/0`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-02_step_1",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "action_id": "demo_action_id",
      "target_id": "demo_target_id",
      "intent_hash": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
      "purpose": "STEP_UP",
      "target_version": 1
    },
    "idempotency_key": "idem_X-02_1",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-14.assurance.evaluate.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-02_step_1",
    "result": {
      "reference_id": "demo_reference_id",
      "state": "CHALLENGE",
      "expires_at": "2026-11-28T00:00:00Z",
      "proof_status": "NOT_ISSUED",
      "approval_status": "NOT_REQUIRED",
      "next_action": "VERIFY_FACTOR",
      "approval_reference_id": null,
      "version": 1
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-14.assurance.evaluate.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "assurance.self",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Challenge/proof/approval/JIT CAS + audit + idempotency"
}
```


### Шаг 2 · CR-14.assurance.establish.v1

Baseline JSON Pointer `/traces/1/steps/1`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-02_step_2",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "challenge_id": "demo_challenge_id",
      "factor_receipt_id": "demo_factor_receipt_id"
    },
    "idempotency_key": "idem_X-02_2",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-14.assurance.establish.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-02_step_2",
    "result": {
      "reference_id": "demo_reference_id",
      "state": "ACTIVE",
      "expires_at": "2026-11-28T00:00:00Z",
      "proof_status": "ACTIVE",
      "approval_status": "NOT_REQUIRED",
      "next_action": "REQUEST_APPROVAL",
      "challenge_version": 2,
      "version": 1
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-14.assurance.establish.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "assurance.self",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Challenge/proof/approval/JIT CAS + audit + idempotency"
}
```


### Шаг 3 · CR-12.capability.invite.v1

Baseline JSON Pointer `/traces/1/steps/2`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-02_step_3",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "recipient_selector": "demo_recipient_selector",
      "capability": "demo_capability",
      "resource_id": "demo_resource_id"
    },
    "idempotency_key": "idem_X-02_3",
    "expected_version": 1,
    "security_references": {
      "proof_id": "proof_X-02_3"
    }
  },
  "request_schema": "schemas/CR-12.capability.invite.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-02_step_3",
    "result": {
      "id": "demo_id",
      "version": 1,
      "state": "PENDING"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-12.capability.invite.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "capability.delegate",
    "assurance": "STEP_UP_AND_APPLICABLE_APPROVAL",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Capability grant/invitation CAS + revocation graph + audit + idempotency"
}
```


### Шаг 4 · CR-12.capability.accept.v1

Baseline JSON Pointer `/traces/1/steps/3`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-02_step_4",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "invitation_id": "demo_invitation_id"
    },
    "idempotency_key": "idem_X-02_4",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-12.capability.accept.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-02_step_4",
    "result": {
      "id": "demo_id",
      "version": 2,
      "state": "ACTIVE"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-12.capability.accept.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "invitation.accept",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Capability grant/invitation CAS + revocation graph + audit + idempotency"
}
```


### Шаг 5 · CR-12.owner.transfer.v1

Baseline JSON Pointer `/traces/1/steps/4`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-02_step_5",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "recipient_selector": "demo_recipient_selector",
      "approval_id": "demo_approval_id",
      "proof_id": "proof_X-02_5"
    },
    "expected_version": 1,
    "idempotency_key": "idem_X-02_5",
    "security_references": {
      "proof_id": "proof_X-02_5",
      "approval_ids": [
        "demo_approval_id"
      ]
    }
  },
  "request_schema": "schemas/CR-12.owner.transfer.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-02_step_5",
    "result": {
      "transfer_id": "demo_transfer_id",
      "state": "PENDING_ACCEPTANCE",
      "version": 1
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-12.owner.transfer.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "owner.transfer",
    "assurance": "STEP_UP_AND_APPLICABLE_APPROVAL",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Stage OwnershipTransfer + independent approval/proof intent binding + audit + idempotency. No owner reference change until acceptance."
}
```


### Шаг 6 · CR-12.owner.transfer.accept.v1

Baseline JSON Pointer `/traces/1/steps/5`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-02_step_6",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "transfer_id": "demo_transfer_id",
      "proof_id": "proof_X-02_6"
    },
    "expected_version": 1,
    "idempotency_key": "idem_X-02_6",
    "security_references": {
      "proof_id": "proof_X-02_6"
    }
  },
  "request_schema": "schemas/CR-12.owner.transfer.accept.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-02_step_6",
    "result": {
      "transfer_id": "demo_transfer_id",
      "state": "COMPLETED",
      "version": 2,
      "ownership_epoch": 1
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-12.owner.transfer.accept.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "owner.transfer.accept",
    "assurance": "STEP_UP_AND_APPLICABLE_APPROVAL",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "PENDING_ACCEPTANCE",
  "transaction_write_set": "OwnershipTransfer CAS + tenant owner/ownership epoch + revocation of prior ownership-derived chain + pending invitations cancellation + audit + idempotency atomically. Binding transfer separate."
}
```


### Отказные и конкурентные контрольные записи

```json
{
  "vector_id": "X-02.positive",
  "prestate": {
    "tenant": {
      "id": "demo_tenant_id",
      "version": 1,
      "owner_id": "owner_demo"
    },
    "proof": {
      "id": "demo_proof_id",
      "actor": "owner_demo",
      "intent": "transfer_X02",
      "state": "ACTIVE"
    },
    "approval": {
      "id": "demo_approval_id",
      "approver_id": "approver_other",
      "intent": "transfer_X02",
      "state": "APPROVED"
    }
  },
  "request": {
    "request_id": "request_X-02",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "recipient_selector": "demo_recipient_selector",
      "approval_id": "demo_approval_id",
      "proof_id": "demo_proof_id"
    },
    "expected_version": 1,
    "idempotency_key": "idem_X-02",
    "security_references": {
      "proof_id": "demo_proof_id",
      "approval_ids": [
        "demo_approval_id"
      ]
    }
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "local_outcome": "COMMIT",
    "transaction_write_set": [
      {
        "table": "owner_transfer",
        "key": "transfer_X02",
        "set": {
          "state": "PENDING_ACCEPTANCE",
          "source_owner_id": "owner_demo",
          "target_selector": "demo_recipient_selector",
          "version": 1
        }
      },
      {
        "table": "step_up_proof",
        "key": "demo_proof_id",
        "set": {
          "intent_id": "transfer_X02"
        }
      }
    ],
    "atomic_includes": [
      "redacted audit record",
      "idempotency digest/result for mutation"
    ],
    "external_effect": "separate Operation after commit; never in local transaction",
    "recovery_and_ui": "Keep current owner until recipient authenticated acceptance; revoked proof requires fresh proof and approval for current intent",
    "proof_admission": "atomically bind ACTIVE proof to transfer_X02; BOUND continues only this admitted operation, fresh reference cannot replace expired binding on replay"
  },
  "authorityInvariants": [
    {
      "record": "proof.demo_proof_id",
      "required_state": "ACTIVE or BOUND to this exact intent/Operation",
      "actor": "owner_demo",
      "audience": "server expected bot",
      "intent": "transfer_X02",
      "epoch": "current ownership/session/binding epoch",
      "on_mismatch": "STEP_UP_REQUIRED or safe INVALID_CONTEXT before commit"
    },
    {
      "record": "approval.demo_approval_id",
      "required_state": "APPROVED and unrevoked",
      "approver": "independent verified approver",
      "target": "recipient and ownership version1",
      "on_failure": "APPROVAL_REQUIRED before transfer record commit"
    },
    {
      "record": "tenant/demo_tenant_id",
      "CAS_expected_version": 1,
      "on_conflict": "VERSION_CONFLICT; no transfer/owner mutation"
    }
  ],
  "runtime_status": "NOT_RUN"
}
```

```json
{
  "vector_id": "X-02.negative",
  "prestate": {
    "tenant": {
      "id": "demo_tenant_id",
      "version": 1,
      "owner_id": "owner_demo"
    },
    "proof": {
      "id": "demo_proof_id",
      "actor": "owner_demo",
      "intent": "transfer_X02",
      "state": "ACTIVE"
    },
    "approval": {
      "id": "demo_approval_id",
      "approver_id": "approver_other",
      "intent": "transfer_X02",
      "state": "APPROVED"
    }
  },
  "request": {
    "request_id": "request_X-02",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "recipient_selector": "demo_recipient_selector",
      "approval_id": "demo_approval_id",
      "proof_id": "demo_proof_id"
    },
    "expected_version": 1,
    "idempotency_key": "idem_X-02",
    "security_references": {
      "proof_id": "demo_proof_id",
      "approval_ids": [
        "demo_approval_id"
      ]
    }
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "error_code": "APPROVAL_REQUIRED",
    "transaction_write_set": [],
    "effect_count": 0,
    "audit": "redacted denial if audit available; no raw proof/answers",
    "recovery_and_ui": "Keep current owner until recipient authenticated acceptance; revoked proof requires fresh proof and approval for current intent",
    "proof_admission": "atomically bind ACTIVE proof to transfer_X02; BOUND continues only this admitted operation, fresh reference cannot replace expired binding on replay"
  },
  "authorityInvariants": [
    {
      "record": "proof.demo_proof_id",
      "required_state": "ACTIVE or BOUND to this exact intent/Operation",
      "actor": "owner_demo",
      "audience": "server expected bot",
      "intent": "transfer_X02",
      "epoch": "current ownership/session/binding epoch",
      "on_mismatch": "STEP_UP_REQUIRED or safe INVALID_CONTEXT before commit"
    },
    {
      "record": "approval.demo_approval_id",
      "required_state": "APPROVED and unrevoked",
      "approver": "independent verified approver",
      "target": "recipient and ownership version1",
      "on_failure": "APPROVAL_REQUIRED before transfer record commit"
    },
    {
      "record": "tenant/demo_tenant_id",
      "CAS_expected_version": 1,
      "on_conflict": "VERSION_CONFLICT; no transfer/owner mutation"
    }
  ],
  "runtime_status": "NOT_RUN"
}
```

```json
{
  "vector_id": "X-02.concurrent",
  "prestate": {
    "tenant": {
      "id": "demo_tenant_id",
      "version": 1,
      "owner_id": "owner_demo"
    },
    "proof": {
      "id": "demo_proof_id",
      "actor": "owner_demo",
      "intent": "transfer_X02",
      "state": "ACTIVE"
    },
    "approval": {
      "id": "demo_approval_id",
      "approver_id": "approver_other",
      "intent": "transfer_X02",
      "state": "APPROVED"
    }
  },
  "request": {
    "request_id": "request_X-02",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "recipient_selector": "demo_recipient_selector",
      "approval_id": "demo_approval_id",
      "proof_id": "demo_proof_id"
    },
    "expected_version": 1,
    "idempotency_key": "idem_X-02",
    "security_references": {
      "proof_id": "demo_proof_id",
      "approval_ids": [
        "demo_approval_id"
      ]
    }
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "outcome": "VERSION_CONFLICT",
    "second_write_set": [],
    "recovery_and_ui": "Keep current owner until recipient authenticated acceptance; revoked proof requires fresh proof and approval for current intent",
    "proof_admission": "atomically bind ACTIVE proof to transfer_X02; BOUND continues only this admitted operation, fresh reference cannot replace expired binding on replay"
  },
  "authorityInvariants": [
    {
      "record": "proof.demo_proof_id",
      "required_state": "ACTIVE or BOUND to this exact intent/Operation",
      "actor": "owner_demo",
      "audience": "server expected bot",
      "intent": "transfer_X02",
      "epoch": "current ownership/session/binding epoch",
      "on_mismatch": "STEP_UP_REQUIRED or safe INVALID_CONTEXT before commit"
    },
    {
      "record": "approval.demo_approval_id",
      "required_state": "APPROVED and unrevoked",
      "approver": "independent verified approver",
      "target": "recipient and ownership version1",
      "on_failure": "APPROVAL_REQUIRED before transfer record commit"
    },
    {
      "record": "tenant/demo_tenant_id",
      "CAS_expected_version": 1,
      "on_conflict": "VERSION_CONFLICT; no transfer/owner mutation"
    }
  ],
  "runtime_status": "NOT_RUN"
}
```


### Исправляющие конкретные ветви v2

```json
{
  "case_id": "R1-BOOTSTRAP",
  "acceptance": [
    "A-69"
  ],
  "finding": [
    "D2-A01"
  ],
  "prestate": {
    "actor": "actor_first",
    "factor_count": 0,
    "verified_audience": "bot_A",
    "independent_review": {
      "reviewer": "reviewer_B",
      "state": "APPROVED"
    },
    "permit": {
      "subject": "actor_first",
      "audience": "bot_A",
      "purpose": "FIRST_FACTOR",
      "state": "ISSUED",
      "expires_at": "2026-11-28T12:05:00Z",
      "version": 1
    }
  },
  "positive": {
    "at": "2026-11-28T12:01:00Z",
    "enrollment_state": "PENDING",
    "ordinary_proof_required": false,
    "permit_state_after": "CONSUMED",
    "transaction": [
      "permit CAS1→2 CONSUMED",
      "durable enrollment PENDING version1",
      "redacted audit",
      "idempotency receipt"
    ]
  },
  "negative": [
    {
      "mutation": "permit.subject=other_actor",
      "expected": "DENY zero enrollment writes"
    },
    {
      "mutation": "at=2026-11-28T12:05:00Z",
      "expected": "EXPIRED permit zero enrollment writes"
    },
    {
      "mutation": "independent reviewer=actor_first",
      "expected": "DENY independent approval required"
    }
  ],
  "concurrent": {
    "interleaving": "two complete calls expected enrollment version1",
    "expected": "one VERIFIED enrollment and one ACTIVE factor; second returns same authorized receipt or CAS conflict; no duplicate factor"
  },
  "restart": {
    "durable": "consumed permit and PENDING enrollment survive crash",
    "expected": "resume same enrollment; do not consume another permit"
  },
  "integration_delta": "S3/S4 must provide actual bootstrap permit/enrollment request/entity/ports; fixture defines foundation obligations, not invented endpoint",
  "runtime": "NOT_RUN",
  "foundation_commit": "94f91d93dea8766845c2ff9eeab0e44c09b78508"
}
```

```json
{
  "case_id": "R1-LOCAL-PROOF",
  "acceptance": [
    "A-70"
  ],
  "finding": [
    "D2-A02"
  ],
  "prestate": {
    "proof": {
      "id": "proof_local",
      "state": "ACTIVE",
      "intent": "intent_publish",
      "version": 1
    },
    "rule": {
      "version": 5,
      "state": "DRAFT"
    }
  },
  "positive": {
    "binding": {
      "kind": "LOCAL_MUTATION",
      "mutation_id": "mutation_publish",
      "operation_id": null
    },
    "result": {
      "rule_version": 6,
      "state": "PUBLISHED",
      "external_effect_count": 0
    },
    "transaction": [
      "rule CAS5→6",
      "proof ACTIVE→BOUND LOCAL_MUTATION mutation_publish",
      "receipt keyed actor/command/key",
      "audit + RulePublished event"
    ]
  },
  "negative": [
    {
      "mutation": "binding.kind=LOCAL_MUTATION and mutation_id=null",
      "expected": "INVALID binding; zero publish"
    },
    {
      "mutation": "same proof bound to different mutation",
      "expected": "DENY; existing receipt preserved"
    }
  ],
  "concurrent": {
    "interleaving": "two intents use same ACTIVE proof",
    "expected": "one bind/publish; second proof conflict; no external Operation invented"
  },
  "restart": {
    "durable": "proof BOUND plus mutation receipt",
    "expected": "same key returns permitted historical receipt; other key cannot reuse proof"
  },
  "integration_delta": "Actual v2 binding discriminator/receipt identity must match foundation; v1 operation_id-only schema is known failing control",
  "runtime": "NOT_RUN",
  "foundation_commit": "94f91d93dea8766845c2ff9eeab0e44c09b78508"
}
```


### Интерпретация crash/replay для этого пути

Invite commit до получения ответа оставляет адресное приглашение; duplicate accept не создаёт второе делегирование. Transfer owner требует distinct approver/recipient evidence и fresh proof текущего intent. Proof, consumed для invitation, не переиспользуется для transfer. Local mutation сохраняет mutation receipt; внешняя Operation создаётся только при настоящем external intent.


## X-03

Связанный исходный fixture — [многошаговый набор](../../../v1/examples/MULTISTEP_X_TRACES.json), scenario_id `X-03`.

### Начальные authoritative строки контрольного примера

```json
{
  "community": {
    "id": "demo_community_id",
    "form_version": 2,
    "rules_version": 3
  },
  "submission": null,
  "membership": {
    "state": "PENDING"
  },
  "observation": {
    "state": "UNKNOWN"
  }
}
```


### Шаг 1 · CR-02.session.establish.v1

Baseline JSON Pointer `/traces/2/steps/0`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-03_step_1",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "launch_context": "demo_launch_context",
      "bot_id": "demo_bot_id",
      "resource_id": "demo_resource_id"
    },
    "idempotency_key": "idem_X-03_1",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-02.session.establish.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-03_step_1",
    "result": {
      "session_id": "demo_session_id",
      "subject_id": "demo_subject_id",
      "expires_at": "2026-11-28T00:00:00Z",
      "audience_bot_id": "demo_audience_bot_id",
      "version": 1
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-02.session.establish.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "session.establish",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Session + provider proof + audit + idempotency"
}
```


### Шаг 2 · CR-03.home.read.v1

Baseline JSON Pointer `/traces/2/steps/1`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-03_step_2",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "community_id": "demo_community_id"
    }
  },
  "request_schema": "schemas/CR-03.home.read.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-03_step_2",
    "result": {
      "community_id": "demo_community_id",
      "name": "demo_name",
      "description": "demo_description",
      "rules_version": 1,
      "onboarding": {
        "state": "NOT_STARTED",
        "submission_id": null
      },
      "grant": {
        "state": "NONE",
        "version": null
      },
      "observation": "PRESENT",
      "observed_at": "2026-11-28T00:00:00Z",
      "actions": []
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-03.home.read.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "home.read",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "consistent read model"
}
```


### Шаг 3 · CR-04.form.read.v1

Baseline JSON Pointer `/traces/2/steps/2`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-03_step_3",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "submission_id": "demo_submission_id"
    }
  },
  "request_schema": "schemas/CR-04.form.read.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-03_step_3",
    "result": {
      "form_id": "demo_form_id",
      "version": 1,
      "rules_text": "demo_rules_text",
      "choices": []
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-04.form.read.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "submission.self",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "read frozen version"
}
```


### Шаг 4 · CR-04.onboarding.start.v1

Baseline JSON Pointer `/traces/2/steps/3`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-03_step_4",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "community_id": "demo_community_id"
    },
    "idempotency_key": "idem_X-03_4",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-04.onboarding.start.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-03_step_4",
    "result": {
      "submission_id": "demo_submission_id",
      "form_version": 1,
      "version": 1,
      "state": "IN_PROGRESS",
      "next_action": "COMPLETE"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-04.onboarding.start.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "onboarding.self",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Submission + membership episode + audit + idempotency"
}
```


### Шаг 5 · CR-05.source.submit.v1

Baseline JSON Pointer `/traces/2/steps/4`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-03_step_5",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "submission_id": "demo_submission_id",
      "form_version": 1,
      "answer": {
        "choice_id": "demo_choice_id"
      },
      "rules_version": 1,
      "accepted_rules": true
    },
    "idempotency_key": "idem_X-03_5",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-05.source.submit.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-03_step_5",
    "result": {
      "submission_id": "demo_submission_id",
      "version": 2,
      "state": "SUBMITTED"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-05.source.submit.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "submission.self",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Submission CAS + self-report + audit + idempotency"
}
```


### Шаг 6 · CR-06.access.request.v1

Baseline JSON Pointer `/traces/2/steps/5`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-03_step_6",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "resource_id": "demo_resource_id",
      "kind": "JOIN"
    },
    "idempotency_key": "idem_X-03_6",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-06.access.request.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-03_step_6",
    "result": {
      "id": "demo_id",
      "version": 1,
      "state": "PENDING"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-06.access.request.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "access.self",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "AccessRequest CAS + audit + idempotency"
}
```


### Шаг 7 · CR-07.request.decide.v1

Baseline JSON Pointer `/traces/2/steps/6`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-03_step_7",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "request_id": "demo_request_id",
      "decision": "APPROVE",
      "reason": "demo_reason"
    },
    "idempotency_key": "idem_X-03_7",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-07.request.decide.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-03_step_7",
    "result": {
      "request_id": "demo_request_id",
      "version": 2,
      "decision": "APPROVE",
      "operation_id": "demo_operation_id"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-07.request.decide.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "request.decide",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Request CAS + grant + audit + outbox + idempotency"
}
```


### Шаг 8 · CR-10.operation.read.v1

Baseline JSON Pointer `/traces/2/steps/7`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-03_step_8",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "operation_id": "demo_operation_id"
    }
  },
  "request_schema": "schemas/CR-10.operation.read.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-03_step_8",
    "result": {
      "operation_id": "demo_operation_id",
      "state": "QUEUED",
      "reason_code": "demo_reason_code",
      "observed_at": "2026-11-28T00:00:00Z"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-10.operation.read.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "operation.self",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "read current outcome"
}
```


### Шаг 9 · CR-03.home.read.v1

Baseline JSON Pointer `/traces/2/steps/8`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-03_step_9",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "community_id": "demo_community_id"
    }
  },
  "request_schema": "schemas/CR-03.home.read.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-03_step_9",
    "result": {
      "community_id": "demo_community_id",
      "name": "demo_name",
      "description": "demo_description",
      "rules_version": 1,
      "onboarding": {
        "state": "NOT_STARTED",
        "submission_id": null
      },
      "grant": {
        "state": "NONE",
        "version": null
      },
      "observation": "PRESENT",
      "observed_at": "2026-11-28T00:00:00Z",
      "actions": []
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-03.home.read.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "home.read",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "consistent read model"
}
```


### Отказные и конкурентные контрольные записи

```json
{
  "vector_id": "X-03.positive",
  "prestate": {
    "community": {
      "id": "demo_community_id",
      "form_version": 2,
      "rules_version": 3
    },
    "submission": null,
    "membership": {
      "state": "PENDING"
    },
    "observation": {
      "state": "UNKNOWN"
    }
  },
  "request": {
    "request_id": "request_X-03",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "community_id": "demo_community_id"
    },
    "idempotency_key": "idem_X-03",
    "expected_version": 1
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "local_outcome": "COMMIT",
    "transaction_write_set": [
      {
        "table": "onboarding_submission",
        "key": "submission_X03",
        "set": {
          "state": "IN_PROGRESS",
          "form_version": 2,
          "rules_version": 3,
          "version": 1
        }
      },
      {
        "table": "community_membership",
        "key": "membership_X03",
        "set": {
          "state": "PENDING",
          "version": 1
        }
      }
    ],
    "atomic_includes": [
      "redacted audit record",
      "idempotency digest/result for mutation"
    ],
    "external_effect": "separate Operation after commit; never in local transaction",
    "recovery_and_ui": "Home shows form and pending admission. Submit/decision create their own transactions; only actual Telegram observation confirms membership"
  },
  "authorityInvariants": [
    {
      "serverContext": "actor/tenant/resource derived from authenticated routing",
      "selectorAuthority": "none",
      "versionGuard": "compare expected_version against owning aggregate when mutation; read projection uses current scope",
      "on_failure": "safe canonical authorization/state/CAS error before owning write"
    }
  ],
  "runtime_status": "NOT_RUN"
}
```

```json
{
  "vector_id": "X-03.negative",
  "prestate": {
    "community": {
      "id": "demo_community_id",
      "form_version": 2,
      "rules_version": 3
    },
    "submission": null,
    "membership": {
      "state": "PENDING"
    },
    "observation": {
      "state": "UNKNOWN"
    }
  },
  "request": {
    "request_id": "request_X-03",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "community_id": "demo_community_id"
    },
    "idempotency_key": "idem_X-03",
    "expected_version": 1
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "error_code": "INVALID_STATE",
    "transaction_write_set": [],
    "effect_count": 0,
    "audit": "redacted denial if audit available; no raw proof/answers",
    "recovery_and_ui": "Home shows form and pending admission. Submit/decision create their own transactions; only actual Telegram observation confirms membership"
  },
  "authorityInvariants": [
    {
      "serverContext": "actor/tenant/resource derived from authenticated routing",
      "selectorAuthority": "none",
      "versionGuard": "compare expected_version against owning aggregate when mutation; read projection uses current scope",
      "on_failure": "safe canonical authorization/state/CAS error before owning write"
    }
  ],
  "runtime_status": "NOT_RUN"
}
```

```json
{
  "vector_id": "X-03.concurrent",
  "prestate": {
    "community": {
      "id": "demo_community_id",
      "form_version": 2,
      "rules_version": 3
    },
    "submission": null,
    "membership": {
      "state": "PENDING"
    },
    "observation": {
      "state": "UNKNOWN"
    }
  },
  "request": {
    "request_id": "request_X-03",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "community_id": "demo_community_id"
    },
    "idempotency_key": "idem_X-03",
    "expected_version": 1
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "outcome": "IDEMPOTENT_RESUME",
    "second_write_set": "same original scoped record or latest read projection, no duplicate effect",
    "recovery_and_ui": "Home shows form and pending admission. Submit/decision create their own transactions; only actual Telegram observation confirms membership"
  },
  "authorityInvariants": [
    {
      "serverContext": "actor/tenant/resource derived from authenticated routing",
      "selectorAuthority": "none",
      "versionGuard": "compare expected_version against owning aggregate when mutation; read projection uses current scope",
      "on_failure": "safe canonical authorization/state/CAS error before owning write"
    }
  ],
  "runtime_status": "NOT_RUN"
}
```


### Исправляющие конкретные ветви v2

```json
{
  "case_id": "R1-DEFAULTS",
  "acceptance": [
    "A-75"
  ],
  "finding": [
    "D2-A07"
  ],
  "prestate": {
    "policy_id": "entry_A",
    "version": 1,
    "initial_space_ids": [
      "space_old"
    ],
    "submission_A": {
      "frozen_policy_version": 1
    }
  },
  "positive": {
    "save": {
      "expected_version": 1,
      "initial_space_ids": [
        "space_new"
      ]
    },
    "stored_after": {
      "policy_id": "entry_A",
      "version": 2,
      "initial_space_ids": [
        "space_new"
      ]
    },
    "new_submission": {
      "frozen_policy_version": 2
    },
    "existing_submission": {
      "frozen_policy_version": 1
    }
  },
  "negative": [
    {
      "mutation": "space_new belongs tenant_B",
      "expected": "DENY zero policy writes"
    },
    {
      "mutation": "expected_version=1 after policy version2",
      "expected": "VERSION_CONFLICT"
    }
  ],
  "restart": {
    "expected": "readback version2 and exact IDs; new admission deterministic grants keyed frozen submission/policy/space; previous grants unchanged"
  },
  "integration_delta": "actual EntryPolicy writer/readback/frozen linkage required",
  "runtime": "NOT_RUN",
  "foundation_commit": "94f91d93dea8766845c2ff9eeab0e44c09b78508"
}
```


### Интерпретация crash/replay для этого пути

Form policy/version freeze, submission и initial grants должны связываться с фактически сохранёнными ключами. Crash после admission commit до ответа не дублирует grants. Telegram approve может быть отправлен при потерянном результате: Home остаётся в ожидании/UNKNOWN до отдельной достаточной observation. Изменение current defaults не переопределяет frozen revision.


## X-04

Связанный исходный fixture — [многошаговый набор](../../../v1/examples/MULTISTEP_X_TRACES.json), scenario_id `X-04`.

### Начальные authoritative строки контрольного примера

```json
{
  "binding": {
    "bot_id": "demo_bot_id",
    "tenant_id": "demo_tenant_id",
    "epoch": 1
  },
  "verified_assertion": {
    "audience": "demo_bot_id",
    "subject": "telegram_demo"
  },
  "tenant_subject": null,
  "reuse_policy": "DISABLED_PENDING_Q12"
}
```


### Шаг 1 · CR-02.session.establish.v1

Baseline JSON Pointer `/traces/3/steps/0`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-04_step_1",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "launch_context": "demo_launch_context",
      "bot_id": "demo_bot_id",
      "resource_id": "demo_resource_id"
    },
    "idempotency_key": "idem_X-04_1",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-02.session.establish.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-04_step_1",
    "result": {
      "session_id": "demo_session_id",
      "subject_id": "demo_subject_id",
      "expires_at": "2026-11-28T00:00:00Z",
      "audience_bot_id": "demo_audience_bot_id",
      "version": 1
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-02.session.establish.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "session.establish",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Session + provider proof + audit + idempotency"
}
```


### Шаг 2 · CR-03.home.read.v1

Baseline JSON Pointer `/traces/3/steps/1`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-04_step_2",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "community_id": "demo_community_id"
    }
  },
  "request_schema": "schemas/CR-03.home.read.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-04_step_2",
    "result": {
      "community_id": "demo_community_id",
      "name": "demo_name",
      "description": "demo_description",
      "rules_version": 1,
      "onboarding": {
        "state": "NOT_STARTED",
        "submission_id": null
      },
      "grant": {
        "state": "NONE",
        "version": null
      },
      "observation": "PRESENT",
      "observed_at": "2026-11-28T00:00:00Z",
      "actions": []
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-03.home.read.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "home.read",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "consistent read model"
}
```


### Шаг 3 · CR-04.onboarding.start.v1

Baseline JSON Pointer `/traces/3/steps/2`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-04_step_3",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "community_id": "demo_community_id"
    },
    "idempotency_key": "idem_X-04_3",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-04.onboarding.start.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-04_step_3",
    "result": {
      "submission_id": "demo_submission_id",
      "form_version": 1,
      "version": 1,
      "state": "IN_PROGRESS",
      "next_action": "COMPLETE"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-04.onboarding.start.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "onboarding.self",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Submission + membership episode + audit + idempotency"
}
```


### Шаг 4 · CR-05.source.submit.v1

Baseline JSON Pointer `/traces/3/steps/3`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-04_step_4",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "submission_id": "demo_submission_id",
      "form_version": 1,
      "answer": {
        "choice_id": "demo_choice_id"
      },
      "rules_version": 1,
      "accepted_rules": true
    },
    "idempotency_key": "idem_X-04_4",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-05.source.submit.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-04_step_4",
    "result": {
      "submission_id": "demo_submission_id",
      "version": 2,
      "state": "SUBMITTED"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-05.source.submit.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "submission.self",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Submission CAS + self-report + audit + idempotency"
}
```


### Шаг 5 · CR-03.home.read.v1

Baseline JSON Pointer `/traces/3/steps/4`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-04_step_5",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "community_id": "demo_community_id"
    }
  },
  "request_schema": "schemas/CR-03.home.read.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-04_step_5",
    "result": {
      "community_id": "demo_community_id",
      "name": "demo_name",
      "description": "demo_description",
      "rules_version": 1,
      "onboarding": {
        "state": "NOT_STARTED",
        "submission_id": null
      },
      "grant": {
        "state": "NONE",
        "version": null
      },
      "observation": "PRESENT",
      "observed_at": "2026-11-28T00:00:00Z",
      "actions": []
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-03.home.read.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "home.read",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "consistent read model"
}
```


### Отказные и конкурентные контрольные записи

```json
{
  "vector_id": "X-04.positive",
  "prestate": {
    "binding": {
      "bot_id": "demo_bot_id",
      "tenant_id": "demo_tenant_id",
      "epoch": 1
    },
    "verified_assertion": {
      "audience": "demo_bot_id",
      "subject": "telegram_demo"
    },
    "tenant_subject": null,
    "reuse_policy": "DISABLED_PENDING_Q12"
  },
  "request": {
    "request_id": "request_X-04",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "launch_context": "demo_launch_context",
      "bot_id": "demo_bot_id",
      "resource_id": "demo_resource_id"
    },
    "idempotency_key": "idem_X-04",
    "expected_version": 1
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "local_outcome": "COMMIT",
    "transaction_write_set": [
      {
        "table": "session",
        "key": "session_X04",
        "set": {
          "tenant_id": "demo_tenant_id",
          "subject_id": "local_subject_X04",
          "audience": "demo_bot_id",
          "state": "ACTIVE"
        }
      },
      {
        "table": "tenant_subject",
        "key": "local_subject_X04",
        "set": {
          "tenant_id": "demo_tenant_id"
        }
      }
    ],
    "atomic_includes": [
      "redacted audit record",
      "idempotency digest/result for mutation"
    ],
    "external_effect": "none in this local step",
    "recovery_and_ui": "Require new verified audience after epoch change; no membership or answers from prior tenant enter response"
  },
  "authorityInvariants": [
    {
      "serverContext": "actor/tenant/resource derived from authenticated routing",
      "selectorAuthority": "none",
      "versionGuard": "compare expected_version against owning aggregate when mutation; read projection uses current scope",
      "on_failure": "safe canonical authorization/state/CAS error before owning write"
    }
  ],
  "runtime_status": "NOT_RUN"
}
```

```json
{
  "vector_id": "X-04.negative",
  "prestate": {
    "binding": {
      "bot_id": "demo_bot_id",
      "tenant_id": "demo_tenant_id",
      "epoch": 1
    },
    "verified_assertion": {
      "audience": "demo_bot_id",
      "subject": "telegram_demo"
    },
    "tenant_subject": null,
    "reuse_policy": "DISABLED_PENDING_Q12"
  },
  "request": {
    "request_id": "request_X-04",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "launch_context": "demo_launch_context",
      "bot_id": "demo_bot_id",
      "resource_id": "demo_resource_id"
    },
    "idempotency_key": "idem_X-04",
    "expected_version": 1
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "error_code": "INVALID_CONTEXT",
    "transaction_write_set": [],
    "effect_count": 0,
    "audit": "redacted denial if audit available; no raw proof/answers",
    "recovery_and_ui": "Require new verified audience after epoch change; no membership or answers from prior tenant enter response"
  },
  "authorityInvariants": [
    {
      "serverContext": "actor/tenant/resource derived from authenticated routing",
      "selectorAuthority": "none",
      "versionGuard": "compare expected_version against owning aggregate when mutation; read projection uses current scope",
      "on_failure": "safe canonical authorization/state/CAS error before owning write"
    }
  ],
  "runtime_status": "NOT_RUN"
}
```

```json
{
  "vector_id": "X-04.concurrent",
  "prestate": {
    "binding": {
      "bot_id": "demo_bot_id",
      "tenant_id": "demo_tenant_id",
      "epoch": 1
    },
    "verified_assertion": {
      "audience": "demo_bot_id",
      "subject": "telegram_demo"
    },
    "tenant_subject": null,
    "reuse_policy": "DISABLED_PENDING_Q12"
  },
  "request": {
    "request_id": "request_X-04",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "launch_context": "demo_launch_context",
      "bot_id": "demo_bot_id",
      "resource_id": "demo_resource_id"
    },
    "idempotency_key": "idem_X-04",
    "expected_version": 1
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "outcome": "INVALID_CONTEXT",
    "second_write_set": [],
    "recovery_and_ui": "Require new verified audience after epoch change; no membership or answers from prior tenant enter response"
  },
  "authorityInvariants": [
    {
      "serverContext": "actor/tenant/resource derived from authenticated routing",
      "selectorAuthority": "none",
      "versionGuard": "compare expected_version against owning aggregate when mutation; read projection uses current scope",
      "on_failure": "safe canonical authorization/state/CAS error before owning write"
    }
  ],
  "runtime_status": "NOT_RUN"
}
```


### Исправляющие конкретные ветви v2

```json
{
  "case_id": "R1-PRIVACY",
  "acceptance": [
    "A-72"
  ],
  "finding": [
    "D2-A04"
  ],
  "prestate": {
    "global_scope": {
      "kind": "GLOBAL_OWNER",
      "owner_ref": "identity_A"
    },
    "tenant_scope": {
      "kind": "TENANT",
      "tenant_id": "tenant_A"
    },
    "watermark_revision": 8,
    "target_revision": 9,
    "sealed_consumers": [
      {
        "subsystem": "SOURCE",
        "store_id": "source_A",
        "generation": 3
      },
      {
        "subsystem": "CACHE",
        "store_id": "cache_A",
        "generation": 4
      },
      {
        "subsystem": "RESTORE",
        "store_id": "restore_A",
        "generation": 7
      }
    ]
  },
  "positive": {
    "scope": {
      "kind": "GLOBAL_OWNER",
      "owner_ref": "identity_A"
    },
    "acknowledgments": [
      {
        "subsystem": "SOURCE",
        "store_id": "source_A",
        "generation": 3,
        "watermark_revision": 8,
        "applied_revision": 9
      },
      {
        "subsystem": "CACHE",
        "store_id": "cache_A",
        "generation": 4,
        "watermark_revision": 8,
        "applied_revision": 9
      },
      {
        "subsystem": "RESTORE",
        "store_id": "restore_A",
        "generation": 7,
        "watermark_revision": 8,
        "applied_revision": 9
      }
    ],
    "expected": "exact sealed quorum; visibility can open only permitted current projection"
  },
  "negative": [
    {
      "mutation": "ACK scope=TENANT tenant_A for GLOBAL_OWNER watermark",
      "expected": "DENY scope mismatch; incomplete"
    },
    {
      "mutation": "RESTORE generation6 instead of7",
      "expected": "STALE; no completion"
    },
    {
      "mutation": "three SOURCE copies replacing missing CACHE/RESTORE",
      "expected": "no quorum despite equal count"
    }
  ],
  "restart": {
    "durable": "sealed scope/consumer generations/revisions plus perstore ACK keys",
    "expected": "new restore generation invalidates old generation ACK before reopening reads"
  },
  "integration_delta": "Actual v2 Scope schema, SQL uniqueness and RESTORE enum must encode same chosen foundation",
  "runtime": "NOT_RUN",
  "foundation_commit": "94f91d93dea8766845c2ff9eeab0e44c09b78508"
}
```


### Интерпретация crash/replay для этого пути

Бот B проверяет собственную audience до создания сессии. Даже при совпавшем provider subject локальный результат не раскрывает tenant A. Replay сохранённого Home после отзыва scoped права проходит новую visibility проверку. GLOBAL_OWNER privacy scope относится к собственному профилю и не открывает чужие membership.


## X-05

Связанный исходный fixture — [многошаговый набор](../../../v1/examples/MULTISTEP_X_TRACES.json), scenario_id `X-05`.

### Начальные authoritative строки контрольного примера

```json
{
  "base_grant": {
    "id": "grant_base",
    "state": "GRANTED",
    "version": 1
  },
  "target_resource": {
    "id": "demo_resource_id",
    "kind": "PRIVATE_CHAT"
  },
  "eligibility": {
    "allowed": true
  },
  "target_request": null
}
```


### Шаг 1 · CR-03.spaces.list.v1

Baseline JSON Pointer `/traces/4/steps/0`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-05_step_1",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "page": {}
    }
  },
  "request_schema": "schemas/CR-03.spaces.list.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-05_step_1",
    "result": {
      "items": [],
      "next_cursor": null
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-03.spaces.list.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "space.list",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "read snapshot"
}
```


### Шаг 2 · CR-06.access.request.v1

Baseline JSON Pointer `/traces/4/steps/1`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-05_step_2",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "resource_id": "demo_resource_id",
      "kind": "JOIN"
    },
    "idempotency_key": "idem_X-05_2",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-06.access.request.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-05_step_2",
    "result": {
      "id": "demo_id",
      "version": 1,
      "state": "PENDING"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-06.access.request.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "access.self",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "AccessRequest CAS + audit + idempotency"
}
```


### Шаг 3 · CR-07.request.decide.v1

Baseline JSON Pointer `/traces/4/steps/2`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-05_step_3",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "request_id": "demo_request_id",
      "decision": "APPROVE",
      "reason": "demo_reason"
    },
    "idempotency_key": "idem_X-05_3",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-07.request.decide.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-05_step_3",
    "result": {
      "request_id": "demo_request_id",
      "version": 2,
      "decision": "APPROVE",
      "operation_id": "demo_operation_id"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-07.request.decide.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "request.decide",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Request CAS + grant + audit + outbox + idempotency"
}
```


### Шаг 4 · CR-08.grant.grant.v1

Baseline JSON Pointer `/traces/4/steps/3`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-05_step_4",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "grant_id": "demo_grant_id",
      "resource_id": "demo_resource_id",
      "subject_selector": "demo_subject_selector",
      "reason": "demo_reason"
    },
    "idempotency_key": "idem_X-05_4",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-08.grant.grant.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-05_step_4",
    "result": {
      "grant_id": "demo_grant_id",
      "version": 2,
      "state": "GRANTED",
      "operation_id": "demo_operation_id"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-08.grant.grant.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "access.manage",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Grant CAS + version watermark + audit + outbox + idempotency"
}
```


### Шаг 5 · CR-10.operation.read.v1

Baseline JSON Pointer `/traces/4/steps/4`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-05_step_5",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "operation_id": "demo_operation_id"
    }
  },
  "request_schema": "schemas/CR-10.operation.read.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-05_step_5",
    "result": {
      "operation_id": "demo_operation_id",
      "state": "QUEUED",
      "reason_code": "demo_reason_code",
      "observed_at": "2026-11-28T00:00:00Z"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-10.operation.read.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "operation.self",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "read current outcome"
}
```


### Шаг 6 · CR-08.grant.expire.v1

Baseline JSON Pointer `/traces/4/steps/5`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-05_step_6",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "grant_id": "demo_grant_id",
      "resource_id": "demo_resource_id",
      "subject_selector": "demo_subject_selector",
      "reason": "demo_reason"
    },
    "idempotency_key": "idem_X-05_6",
    "expected_version": 2
  },
  "request_schema": "schemas/CR-08.grant.expire.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-05_step_6",
    "result": {
      "grant_id": "demo_grant_id",
      "version": 3,
      "state": "EXPIRED",
      "operation_id": "demo_operation_id"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-08.grant.expire.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "access.manage",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Grant CAS + version watermark + audit + outbox + idempotency"
}
```


### Шаг 7 · CR-08.grant.revoke.v1

Baseline JSON Pointer `/traces/4/steps/6`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-05_step_7",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "grant_id": "demo_grant_id",
      "resource_id": "demo_resource_id",
      "subject_selector": "demo_subject_selector",
      "reason": "demo_reason"
    },
    "idempotency_key": "idem_X-05_7",
    "expected_version": 3
  },
  "request_schema": "schemas/CR-08.grant.revoke.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-05_step_7",
    "result": {
      "grant_id": "demo_grant_id",
      "version": 4,
      "state": "REVOKED",
      "operation_id": "demo_operation_id"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-08.grant.revoke.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "access.manage",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Grant CAS + version watermark + audit + outbox + idempotency"
}
```


### Шаг 8 · CR-03.spaces.list.v1

Baseline JSON Pointer `/traces/4/steps/7`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-05_step_8",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "page": {}
    }
  },
  "request_schema": "schemas/CR-03.spaces.list.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-05_step_8",
    "result": {
      "items": [],
      "next_cursor": null
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-03.spaces.list.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "space.list",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "read snapshot"
}
```


### Отказные и конкурентные контрольные записи

```json
{
  "vector_id": "X-05.positive",
  "prestate": {
    "base_grant": {
      "id": "grant_base",
      "state": "GRANTED",
      "version": 1
    },
    "target_resource": {
      "id": "demo_resource_id",
      "kind": "PRIVATE_CHAT"
    },
    "eligibility": {
      "allowed": true
    },
    "target_request": null
  },
  "request": {
    "request_id": "request_X-05",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "resource_id": "demo_resource_id",
      "kind": "JOIN"
    },
    "idempotency_key": "idem_X-05",
    "expected_version": 1
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "local_outcome": "COMMIT",
    "transaction_write_set": [
      {
        "table": "access_request",
        "key": "request_X05",
        "set": {
          "resource_id": "demo_resource_id",
          "state": "PENDING",
          "version": 1
        }
      }
    ],
    "atomic_includes": [
      "redacted audit record",
      "idempotency digest/result for mutation"
    ],
    "external_effect": "separate Operation after commit; never in local transaction",
    "recovery_and_ui": "Decline or target expiry preserves base grant. Local revoke immediately denies target UI while external removal remains reconciling"
  },
  "authorityInvariants": [
    {
      "serverContext": "actor/tenant/resource derived from authenticated routing",
      "selectorAuthority": "none",
      "versionGuard": "compare expected_version against owning aggregate when mutation; read projection uses current scope",
      "on_failure": "safe canonical authorization/state/CAS error before owning write"
    }
  ],
  "runtime_status": "NOT_RUN"
}
```

```json
{
  "vector_id": "X-05.negative",
  "prestate": {
    "base_grant": {
      "id": "grant_base",
      "state": "GRANTED",
      "version": 1
    },
    "target_resource": {
      "id": "demo_resource_id",
      "kind": "PRIVATE_CHAT"
    },
    "eligibility": {
      "allowed": true
    },
    "target_request": null
  },
  "request": {
    "request_id": "request_X-05",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "resource_id": "demo_resource_id",
      "kind": "JOIN"
    },
    "idempotency_key": "idem_X-05",
    "expected_version": 1
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "error_code": "FORBIDDEN",
    "transaction_write_set": [],
    "effect_count": 0,
    "audit": "redacted denial if audit available; no raw proof/answers",
    "recovery_and_ui": "Decline or target expiry preserves base grant. Local revoke immediately denies target UI while external removal remains reconciling"
  },
  "authorityInvariants": [
    {
      "serverContext": "actor/tenant/resource derived from authenticated routing",
      "selectorAuthority": "none",
      "versionGuard": "compare expected_version against owning aggregate when mutation; read projection uses current scope",
      "on_failure": "safe canonical authorization/state/CAS error before owning write"
    }
  ],
  "runtime_status": "NOT_RUN"
}
```

```json
{
  "vector_id": "X-05.concurrent",
  "prestate": {
    "base_grant": {
      "id": "grant_base",
      "state": "GRANTED",
      "version": 1
    },
    "target_resource": {
      "id": "demo_resource_id",
      "kind": "PRIVATE_CHAT"
    },
    "eligibility": {
      "allowed": true
    },
    "target_request": null
  },
  "request": {
    "request_id": "request_X-05",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "resource_id": "demo_resource_id",
      "kind": "JOIN"
    },
    "idempotency_key": "idem_X-05",
    "expected_version": 1
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "outcome": "RETURN_EXISTING_REQUEST",
    "second_write_set": "same original scoped record or latest read projection, no duplicate effect",
    "recovery_and_ui": "Decline or target expiry preserves base grant. Local revoke immediately denies target UI while external removal remains reconciling"
  },
  "authorityInvariants": [
    {
      "serverContext": "actor/tenant/resource derived from authenticated routing",
      "selectorAuthority": "none",
      "versionGuard": "compare expected_version against owning aggregate when mutation; read projection uses current scope",
      "on_failure": "safe canonical authorization/state/CAS error before owning write"
    }
  ],
  "runtime_status": "NOT_RUN"
}
```


### Исправляющие конкретные ветви v2

```json
{
  "case_id": "R1-DEFAULTS",
  "acceptance": [
    "A-75"
  ],
  "finding": [
    "D2-A07"
  ],
  "prestate": {
    "policy_id": "entry_A",
    "version": 1,
    "initial_space_ids": [
      "space_old"
    ],
    "submission_A": {
      "frozen_policy_version": 1
    }
  },
  "positive": {
    "save": {
      "expected_version": 1,
      "initial_space_ids": [
        "space_new"
      ]
    },
    "stored_after": {
      "policy_id": "entry_A",
      "version": 2,
      "initial_space_ids": [
        "space_new"
      ]
    },
    "new_submission": {
      "frozen_policy_version": 2
    },
    "existing_submission": {
      "frozen_policy_version": 1
    }
  },
  "negative": [
    {
      "mutation": "space_new belongs tenant_B",
      "expected": "DENY zero policy writes"
    },
    {
      "mutation": "expected_version=1 after policy version2",
      "expected": "VERSION_CONFLICT"
    }
  ],
  "restart": {
    "expected": "readback version2 and exact IDs; new admission deterministic grants keyed frozen submission/policy/space; previous grants unchanged"
  },
  "integration_delta": "actual EntryPolicy writer/readback/frozen linkage required",
  "runtime": "NOT_RUN",
  "foundation_commit": "94f91d93dea8766845c2ff9eeab0e44c09b78508"
}
```

```json
{
  "case_id": "R1-MIGRATION",
  "acceptance": [
    "A-76"
  ],
  "finding": [
    "D2-A08"
  ],
  "prestate": {
    "campaign_id": "migration_A",
    "state": "DRAFT",
    "version": 1,
    "cohort_snapshot_id": "cohort_A",
    "observed_count": 3,
    "coverage": "OBSERVED_SUBSET",
    "cursor": 0
  },
  "positive": {
    "transitions": [
      {
        "action": "start",
        "from": "DRAFT",
        "to": "RUNNING",
        "version": 2
      },
      {
        "action": "pause",
        "from": "RUNNING",
        "to": "PAUSED",
        "version": 3,
        "cursor": 2
      },
      {
        "action": "resume",
        "from": "PAUSED",
        "to": "RUNNING",
        "version": 4,
        "cursor": 2
      },
      {
        "action": "finish",
        "from": "RUNNING",
        "to": "FINISHED",
        "version": 5,
        "cursor": 3
      }
    ]
  },
  "negative": [
    {
      "mutation": "resume version2 while campaign version3",
      "expected": "VERSION_CONFLICT; cursor remains2"
    },
    {
      "mutation": "coverage=ALL_TELEGRAM_MEMBERS without evidence",
      "expected": "unsupported claim"
    }
  ],
  "restart": {
    "durable": "campaign PAUSEDv3 cohort_A cursor2 job receipts",
    "expected": "resume same snapshot at cursor2; previously submitted external Operations keep independent UNKNOWN"
  },
  "integration_delta": "final action/state vocabulary must bind actual S3 campaign enum; fixture state FINISHED is explicit expected direction until source sync",
  "runtime": "NOT_RUN",
  "foundation_commit": "94f91d93dea8766845c2ff9eeab0e44c09b78508"
}
```


### Интерпретация crash/replay для этого пути

После confirmed grant commit повтор request возвращает прежнюю заявку; expiry и revoke имеют разные допустимые исходные состояния. Нельзя выполнить expire→revoke как два неоговорённых перехода одной и той же уже terminal записи. В конечном fixture это независимые ветви от исходного grant. Внешнее удаление UNKNOWN не возвращает локальное право и не снимает независимую sanction.


## X-06

Связанный исходный fixture — [многошаговый набор](../../../v1/examples/MULTISTEP_X_TRACES.json), scenario_id `X-06`.

### Начальные authoritative строки контрольного примера

```json
{
  "access_request": {
    "id": "demo_request_id",
    "state": "PENDING",
    "version": 1
  },
  "actor_grant": {
    "state": "ACTIVE",
    "version": 1
  },
  "operation": null
}
```


### Шаг 1 · CR-07.request.decide.v1

Baseline JSON Pointer `/traces/5/steps/0`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-06_step_1",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "request_id": "demo_request_id",
      "decision": "APPROVE",
      "reason": "demo_reason"
    },
    "idempotency_key": "idem_X-06_1",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-07.request.decide.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-06_step_1",
    "result": {
      "request_id": "demo_request_id",
      "version": 2,
      "decision": "APPROVE",
      "operation_id": "demo_operation_id"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-07.request.decide.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "request.decide",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Request CAS + grant + audit + outbox + idempotency"
}
```


### Шаг 2 · CR-10.operation.read.v1

Baseline JSON Pointer `/traces/5/steps/1`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-06_step_2",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "operation_id": "demo_operation_id"
    }
  },
  "request_schema": "schemas/CR-10.operation.read.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-06_step_2",
    "result": {
      "operation_id": "demo_operation_id",
      "state": "QUEUED",
      "reason_code": "demo_reason_code",
      "observed_at": "2026-11-28T00:00:00Z"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-10.operation.read.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "operation.self",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "read current outcome"
}
```


### Шаг 3 · CR-12.capability.revoke.v1

Baseline JSON Pointer `/traces/5/steps/2`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-06_step_3",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "capability_grant_id": "demo_capability_grant_id",
      "reason": "demo_reason"
    },
    "idempotency_key": "idem_X-06_3",
    "expected_version": 1,
    "security_references": {
      "proof_id": "proof_X-06_3"
    }
  },
  "request_schema": "schemas/CR-12.capability.revoke.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-06_step_3",
    "result": {
      "id": "demo_id",
      "version": 2,
      "state": "REVOKED"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-12.capability.revoke.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "capability.delegate",
    "assurance": "STEP_UP_AND_APPLICABLE_APPROVAL",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Capability grant/invitation CAS + revocation graph + audit + idempotency"
}
```


### Шаг 4 · CR-10.operation.cancel.v1

Baseline JSON Pointer `/traces/5/steps/3`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-06_step_4",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "operation_id": "demo_operation_id"
    },
    "idempotency_key": "idem_X-06_4",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-10.operation.cancel.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-06_step_4",
    "result": {
      "operation_id": "demo_operation_id",
      "state": "CANCELLED",
      "reason_code": "demo_reason_code",
      "observed_at": "2026-11-28T00:00:00Z",
      "version": 2
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-10.operation.cancel.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "operation.manage",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Operation CAS + audit + reconciliation intent + idempotency"
}
```


### Шаг 5 · CR-10.operation.reconcile.v1

Baseline JSON Pointer `/traces/5/steps/4`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-06_step_5",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "operation_id": "demo_operation_id"
    },
    "idempotency_key": "idem_X-06_5",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-10.operation.reconcile.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-06_step_5",
    "result": {
      "operation_id": "demo_operation_id",
      "state": "QUEUED",
      "reason_code": "demo_reason_code",
      "observed_at": "2026-11-28T00:00:00Z"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-10.operation.reconcile.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "operation.manage",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Operation CAS + audit + reconciliation intent + idempotency"
}
```


### Шаг 6 · CR-10.operation.read.v1

Baseline JSON Pointer `/traces/5/steps/5`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-06_step_6",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "operation_id": "demo_operation_id"
    }
  },
  "request_schema": "schemas/CR-10.operation.read.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-06_step_6",
    "result": {
      "operation_id": "demo_operation_id",
      "state": "QUEUED",
      "reason_code": "demo_reason_code",
      "observed_at": "2026-11-28T00:00:00Z"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-10.operation.read.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "operation.self",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "read current outcome"
}
```


### Отказные и конкурентные контрольные записи

```json
{
  "vector_id": "X-06.positive",
  "prestate": {
    "access_request": {
      "id": "demo_request_id",
      "state": "PENDING",
      "version": 1
    },
    "actor_grant": {
      "state": "ACTIVE",
      "version": 1
    },
    "operation": null
  },
  "request": {
    "request_id": "request_X-06",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "request_id": "demo_request_id",
      "decision": "APPROVE",
      "reason": "demo_reason"
    },
    "idempotency_key": "idem_X-06",
    "expected_version": 1
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "local_outcome": "COMMIT",
    "transaction_write_set": [
      {
        "table": "access_request",
        "key": "demo_request_id",
        "set": {
          "state": "APPROVED",
          "version": 2
        }
      },
      {
        "table": "access_grant",
        "key": "grant_X06",
        "set": {
          "state": "GRANTED",
          "version": 1
        }
      },
      {
        "table": "operation",
        "key": "operation_X06",
        "set": {
          "state": "QUEUED",
          "version": 1
        }
      },
      {
        "table": "outbox",
        "key": "outbox_X06",
        "set": {
          "operation_id": "operation_X06"
        }
      }
    ],
    "atomic_includes": [
      "redacted audit record",
      "idempotency digest/result for mutation"
    ],
    "external_effect": "separate Operation after commit; never in local transaction",
    "recovery_and_ui": "Same key/payload returns result only after visibility check; changed payload IDEMPOTENCY_CONFLICT; pre-send revoke cancels, possible prior send UNKNOWN until read-back",
    "operation_precision": "QUEUED before send; revoke cancels if no attempt; possible prior send UNKNOWN; local APPROVED decision is not Telegram confirmation"
  },
  "authorityInvariants": [
    {
      "serverContext": "actor/tenant/resource derived from authenticated routing",
      "selectorAuthority": "none",
      "versionGuard": "compare expected_version against owning aggregate when mutation; read projection uses current scope",
      "on_failure": "safe canonical authorization/state/CAS error before owning write"
    }
  ],
  "runtime_status": "NOT_RUN"
}
```

```json
{
  "vector_id": "X-06.negative",
  "prestate": {
    "access_request": {
      "id": "demo_request_id",
      "state": "PENDING",
      "version": 1
    },
    "actor_grant": {
      "state": "ACTIVE",
      "version": 1
    },
    "operation": null
  },
  "request": {
    "request_id": "request_X-06",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "request_id": "demo_request_id",
      "decision": "APPROVE",
      "reason": "demo_reason"
    },
    "idempotency_key": "idem_X-06",
    "expected_version": 1
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "error_code": "FORBIDDEN",
    "transaction_write_set": [],
    "effect_count": 0,
    "audit": "redacted denial if audit available; no raw proof/answers",
    "recovery_and_ui": "Same key/payload returns result only after visibility check; changed payload IDEMPOTENCY_CONFLICT; pre-send revoke cancels, possible prior send UNKNOWN until read-back",
    "operation_precision": "QUEUED before send; revoke cancels if no attempt; possible prior send UNKNOWN; local APPROVED decision is not Telegram confirmation"
  },
  "authorityInvariants": [
    {
      "serverContext": "actor/tenant/resource derived from authenticated routing",
      "selectorAuthority": "none",
      "versionGuard": "compare expected_version against owning aggregate when mutation; read projection uses current scope",
      "on_failure": "safe canonical authorization/state/CAS error before owning write"
    }
  ],
  "runtime_status": "NOT_RUN"
}
```

```json
{
  "vector_id": "X-06.concurrent",
  "prestate": {
    "access_request": {
      "id": "demo_request_id",
      "state": "PENDING",
      "version": 1
    },
    "actor_grant": {
      "state": "ACTIVE",
      "version": 1
    },
    "operation": null
  },
  "request": {
    "request_id": "request_X-06",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "request_id": "demo_request_id",
      "decision": "APPROVE",
      "reason": "demo_reason"
    },
    "idempotency_key": "idem_X-06",
    "expected_version": 1
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "outcome": "VERSION_CONFLICT",
    "second_write_set": [],
    "recovery_and_ui": "Same key/payload returns result only after visibility check; changed payload IDEMPOTENCY_CONFLICT; pre-send revoke cancels, possible prior send UNKNOWN until read-back",
    "operation_precision": "QUEUED before send; revoke cancels if no attempt; possible prior send UNKNOWN; local APPROVED decision is not Telegram confirmation"
  },
  "authorityInvariants": [
    {
      "serverContext": "actor/tenant/resource derived from authenticated routing",
      "selectorAuthority": "none",
      "versionGuard": "compare expected_version against owning aggregate when mutation; read projection uses current scope",
      "on_failure": "safe canonical authorization/state/CAS error before owning write"
    }
  ],
  "runtime_status": "NOT_RUN"
}
```


### Исправляющие конкретные ветви v2

```json
{
  "case_id": "R1-LOCAL-PROOF",
  "acceptance": [
    "A-70"
  ],
  "finding": [
    "D2-A02"
  ],
  "prestate": {
    "proof": {
      "id": "proof_local",
      "state": "ACTIVE",
      "intent": "intent_publish",
      "version": 1
    },
    "rule": {
      "version": 5,
      "state": "DRAFT"
    }
  },
  "positive": {
    "binding": {
      "kind": "LOCAL_MUTATION",
      "mutation_id": "mutation_publish",
      "operation_id": null
    },
    "result": {
      "rule_version": 6,
      "state": "PUBLISHED",
      "external_effect_count": 0
    },
    "transaction": [
      "rule CAS5→6",
      "proof ACTIVE→BOUND LOCAL_MUTATION mutation_publish",
      "receipt keyed actor/command/key",
      "audit + RulePublished event"
    ]
  },
  "negative": [
    {
      "mutation": "binding.kind=LOCAL_MUTATION and mutation_id=null",
      "expected": "INVALID binding; zero publish"
    },
    {
      "mutation": "same proof bound to different mutation",
      "expected": "DENY; existing receipt preserved"
    }
  ],
  "concurrent": {
    "interleaving": "two intents use same ACTIVE proof",
    "expected": "one bind/publish; second proof conflict; no external Operation invented"
  },
  "restart": {
    "durable": "proof BOUND plus mutation receipt",
    "expected": "same key returns permitted historical receipt; other key cannot reuse proof"
  },
  "integration_delta": "Actual v2 binding discriminator/receipt identity must match foundation; v1 operation_id-only schema is known failing control",
  "runtime": "NOT_RUN",
  "foundation_commit": "94f91d93dea8766845c2ff9eeab0e44c09b78508"
}
```

```json
{
  "case_id": "R1-CONSUMER",
  "acceptance": [
    "A-73"
  ],
  "finding": [
    "D2-A05"
  ],
  "prestate": {
    "event_id": "event_A",
    "consumers": [
      "projection_A",
      "runner_A"
    ],
    "applications": [
      {
        "consumer_id": "projection_A",
        "event_id": "event_A",
        "state": "APPLIED",
        "version": 1
      }
    ]
  },
  "positive": {
    "after_restart": [
      {
        "consumer_id": "projection_A",
        "event_id": "event_A",
        "state": "APPLIED",
        "version": 1
      },
      {
        "consumer_id": "runner_A",
        "event_id": "event_A",
        "state": "APPLIED",
        "version": 1
      }
    ],
    "writes": "runner_A only; projection duplicate skipped"
  },
  "negative": [
    {
      "mutation": "inbox APPLIED with no consumer identity",
      "expected": "insufficient evidence; cannot infer both consumers committed"
    }
  ],
  "concurrent": {
    "interleaving": "same event delivered twice to runner_A",
    "expected": "unique consumer/event commit; one domain effect/outbox"
  },
  "restart": {
    "crash": "projection commits before runner starts",
    "expected": "projection remains applied; runner pending independently"
  },
  "integration_delta": "S3 exact applied-marker PK and atomic domain/write/outbox boundary required",
  "runtime": "NOT_RUN",
  "foundation_commit": "94f91d93dea8766845c2ff9eeab0e44c09b78508"
}
```

```json
{
  "case_id": "R1-RESERVATION",
  "acceptance": [
    "A-73"
  ],
  "finding": [
    "D2-A05"
  ],
  "prestate": {
    "root_id": "root_A",
    "intent_limit": 8,
    "intents_committed": 5,
    "compute_limit": 100000,
    "compute_charged": 1000,
    "reservation": {
      "id": "res_A",
      "evaluation_id": "eval_A",
      "amount": 2,
      "state": "RESERVED",
      "lease_epoch": 3
    }
  },
  "positive": {
    "after_commit": {
      "reservation_state": "COMMITTED",
      "intents_committed": 7,
      "evaluation_state": "PLANNED",
      "plan_id": "plan_A",
      "outbox_plan_id": "plan_A"
    },
    "transaction": [
      "reserve identity/amount/lease fence",
      "evaluation dedup event/rule/version/mode",
      "plan and outbox correlation",
      "root budget CAS"
    ]
  },
  "negative": [
    {
      "mutation": "parallel reservation amount2 after committed7/limit8",
      "expected": "STOPPED no partial plan"
    },
    {
      "mutation": "NO_MATCH compute cost100 not charged",
      "expected": "invalid budget accounting"
    }
  ],
  "restart": {
    "crash_before_commit": "RESERVED without commit evidence released/reconciled once under lease fence",
    "crash_after_commit": "COMMITTED reservation not released; existing plan/outbox remains",
    "late_replay": "closed-root marker denies fresh budget"
  },
  "integration_delta": "S3/S4 select one pre-reservation/compute protocol and exact recovery keys; totals alone never identify ownership",
  "runtime": "NOT_RUN",
  "foundation_commit": "94f91d93dea8766845c2ff9eeab0e44c09b78508"
}
```


### Интерпретация crash/replay для этого пути

Два решения с expected_version1 конкурируют за одну запись. Успех создаёт v2 и один outbox intent; проигравший получает CAS conflict. Потеря ответа после commit не допускает нового эффекта с тем же ключом. Новый payload при прежнем ключе — idempotency conflict. Lease expiry не является доказательством отсутствия отправки; revoke до actual send и revoke после possible send различаются.


## X-07

Связанный исходный fixture — [многошаговый набор](../../../v1/examples/MULTISTEP_X_TRACES.json), scenario_id `X-07`.

### Начальные authoritative строки контрольного примера

```json
{
  "submission": {
    "id": "demo_submission_id",
    "version": 1,
    "form_version": 2,
    "choice_id": "old_choice"
  },
  "observed_touch": {
    "invite_id": "invite_demo",
    "first_seen": "2026-11-28T16:00:00Z"
  },
  "privacy_watermark": 1
}
```


### Шаг 1 · CR-04.form.draft.save.v1

Baseline JSON Pointer `/traces/6/steps/0`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-07_step_1",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "community_id": "demo_community_id",
      "choices": [],
      "rules_text": "demo_rules_text"
    },
    "idempotency_key": "idem_X-07_1",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-04.form.draft.save.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-07_step_1",
    "result": {
      "form_id": "demo_form_id",
      "version": 2,
      "state": "DRAFT"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-04.form.draft.save.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "form.draft",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Draft CAS + audit + idempotency"
}
```


### Шаг 2 · CR-04.form.publish.v1

Baseline JSON Pointer `/traces/6/steps/1`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-07_step_2",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "community_id": "demo_community_id",
      "choices": [],
      "rules_text": "demo_rules_text"
    },
    "idempotency_key": "idem_X-07_2",
    "expected_version": 2,
    "security_references": {
      "proof_id": "proof_X-07_2"
    }
  },
  "request_schema": "schemas/CR-04.form.publish.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-07_step_2",
    "result": {
      "form_id": "demo_form_id",
      "version": 3
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-04.form.publish.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "form.publish",
    "assurance": "STEP_UP",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Immutable form version + audit + idempotency"
}
```


### Шаг 3 · CR-05.source.submit.v1

Baseline JSON Pointer `/traces/6/steps/2`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-07_step_3",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "submission_id": "demo_submission_id",
      "form_version": 1,
      "answer": {
        "choice_id": "demo_choice_id"
      },
      "rules_version": 1,
      "accepted_rules": true
    },
    "idempotency_key": "idem_X-07_3",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-05.source.submit.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-07_step_3",
    "result": {
      "submission_id": "demo_submission_id",
      "version": 2,
      "state": "SUBMITTED"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-05.source.submit.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "submission.self",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Submission CAS + self-report + audit + idempotency"
}
```


### Шаг 4 · CR-13.submission.correct.v1

Baseline JSON Pointer `/traces/6/steps/3`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-07_step_4",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "submission_id": "demo_submission_id",
      "answer": {
        "choice_id": "demo_choice_id"
      }
    },
    "idempotency_key": "idem_X-07_4",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-13.submission.correct.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-07_step_4",
    "result": {
      "submission_id": "demo_submission_id",
      "version": 2,
      "state": "CORRECTED",
      "correction_id": "demo_correction_id"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-13.submission.correct.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "submission.self_or_privacy_agent",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Submission CAS + privacy watermark + invalidation jobs + audit + idempotency"
}
```


### Шаг 5 · CR-13.correction.read.v1

Baseline JSON Pointer `/traces/6/steps/4`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-07_step_5",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "correction_id": "demo_correction_id"
    }
  },
  "request_schema": "schemas/CR-13.correction.read.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-07_step_5",
    "result": {
      "correction_id": "demo_correction_id",
      "state": "ACCEPTED",
      "version": 1,
      "remaining_projections": []
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-13.correction.read.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "submission.self",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Fresh authorization + current visibility/privacy epoch + consistent scoped read; no domain mutation or external effect."
}
```


### Шаг 6 · CR-13.submission.delete.v1

Baseline JSON Pointer `/traces/6/steps/5`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-07_step_6",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "submission_id": "demo_submission_id"
    },
    "idempotency_key": "idem_X-07_6",
    "expected_version": 2
  },
  "request_schema": "schemas/CR-13.submission.delete.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-07_step_6",
    "result": {
      "submission_id": "demo_submission_id",
      "version": 3,
      "state": "DELETION_PENDING",
      "correction_id": "demo_correction_id"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-13.submission.delete.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "submission.self_or_privacy_agent",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Submission CAS + privacy watermark + invalidation jobs + audit + idempotency"
}
```


### Шаг 7 · CR-05.analytics.read.v1

Baseline JSON Pointer `/traces/6/steps/6`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-07_step_7",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "from": "2026-11-28T12:00:00Z",
      "to": "2026-11-28T12:00:00Z"
    }
  },
  "request_schema": "schemas/CR-05.analytics.read.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-07_step_7",
    "result": {
      "eligible_count": 1,
      "answered_count": 1,
      "unknown_count": 1,
      "suppressed": false,
      "coverage_start": "2026-11-28T00:00:00Z"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-05.analytics.read.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "source.aggregate.read",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "read projection"
}
```


### Шаг 8 · CR-04.onboarding.start.v1

Baseline JSON Pointer `/traces/6/steps/7`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-07_step_8",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "community_id": "demo_community_id"
    },
    "idempotency_key": "idem_X-07_8",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-04.onboarding.start.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-07_step_8",
    "result": {
      "submission_id": "demo_submission_id",
      "form_version": 1,
      "version": 1,
      "state": "IN_PROGRESS",
      "next_action": "COMPLETE"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-04.onboarding.start.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "onboarding.self",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Submission + membership episode + audit + idempotency"
}
```


### Отказные и конкурентные контрольные записи

```json
{
  "vector_id": "X-07.positive",
  "prestate": {
    "submission": {
      "id": "demo_submission_id",
      "version": 1,
      "form_version": 2,
      "choice_id": "old_choice"
    },
    "observed_touch": {
      "invite_id": "invite_demo",
      "first_seen": "2026-11-28T16:00:00Z"
    },
    "privacy_watermark": 1
  },
  "request": {
    "request_id": "request_X-07",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "submission_id": "demo_submission_id",
      "answer": {
        "choice_id": "demo_choice_id"
      }
    },
    "idempotency_key": "idem_X-07",
    "expected_version": 1
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "local_outcome": "COMMIT",
    "transaction_write_set": [
      {
        "table": "onboarding_submission",
        "key": "demo_submission_id",
        "set": {
          "version": 2,
          "answer": {
            "choice_id": "demo_choice_id"
          },
          "form_version": 2
        }
      },
      {
        "table": "privacy_watermark",
        "key": "submission:demo_submission_id",
        "set": {
          "version": 2
        }
      },
      {
        "table": "read_projection",
        "key": "answer_X07",
        "set": {
          "state": "INVALIDATED"
        }
      }
    ],
    "atomic_includes": [
      "redacted audit record",
      "idempotency digest/result for mutation"
    ],
    "external_effect": "none in this local step",
    "recovery_and_ui": "Observed touch never overwritten by self-report; deletion suppresses projections/jobs; statistics use eligible submissions denominator and explicit unknown bucket"
  },
  "authorityInvariants": [
    {
      "serverContext": "actor/tenant/resource derived from authenticated routing",
      "selectorAuthority": "none",
      "versionGuard": "compare expected_version against owning aggregate when mutation; read projection uses current scope",
      "on_failure": "safe canonical authorization/state/CAS error before owning write"
    }
  ],
  "runtime_status": "NOT_RUN"
}
```

```json
{
  "vector_id": "X-07.negative",
  "prestate": {
    "submission": {
      "id": "demo_submission_id",
      "version": 1,
      "form_version": 2,
      "choice_id": "old_choice"
    },
    "observed_touch": {
      "invite_id": "invite_demo",
      "first_seen": "2026-11-28T16:00:00Z"
    },
    "privacy_watermark": 1
  },
  "request": {
    "request_id": "request_X-07",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "submission_id": "demo_submission_id",
      "answer": {
        "choice_id": "demo_choice_id"
      }
    },
    "idempotency_key": "idem_X-07",
    "expected_version": 1
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "error_code": "VERSION_CONFLICT",
    "transaction_write_set": [],
    "effect_count": 0,
    "audit": "redacted denial if audit available; no raw proof/answers",
    "recovery_and_ui": "Observed touch never overwritten by self-report; deletion suppresses projections/jobs; statistics use eligible submissions denominator and explicit unknown bucket"
  },
  "authorityInvariants": [
    {
      "serverContext": "actor/tenant/resource derived from authenticated routing",
      "selectorAuthority": "none",
      "versionGuard": "compare expected_version against owning aggregate when mutation; read projection uses current scope",
      "on_failure": "safe canonical authorization/state/CAS error before owning write"
    }
  ],
  "runtime_status": "NOT_RUN"
}
```

```json
{
  "vector_id": "X-07.concurrent",
  "prestate": {
    "submission": {
      "id": "demo_submission_id",
      "version": 1,
      "form_version": 2,
      "choice_id": "old_choice"
    },
    "observed_touch": {
      "invite_id": "invite_demo",
      "first_seen": "2026-11-28T16:00:00Z"
    },
    "privacy_watermark": 1
  },
  "request": {
    "request_id": "request_X-07",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "submission_id": "demo_submission_id",
      "answer": {
        "choice_id": "demo_choice_id"
      }
    },
    "idempotency_key": "idem_X-07",
    "expected_version": 1
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "outcome": "INVALID_STATE",
    "second_write_set": [],
    "recovery_and_ui": "Observed touch never overwritten by self-report; deletion suppresses projections/jobs; statistics use eligible submissions denominator and explicit unknown bucket"
  },
  "authorityInvariants": [
    {
      "serverContext": "actor/tenant/resource derived from authenticated routing",
      "selectorAuthority": "none",
      "versionGuard": "compare expected_version against owning aggregate when mutation; read projection uses current scope",
      "on_failure": "safe canonical authorization/state/CAS error before owning write"
    }
  ],
  "runtime_status": "NOT_RUN"
}
```


### Исправляющие конкретные ветви v2

```json
{
  "case_id": "R1-PRIVACY",
  "acceptance": [
    "A-72"
  ],
  "finding": [
    "D2-A04"
  ],
  "prestate": {
    "global_scope": {
      "kind": "GLOBAL_OWNER",
      "owner_ref": "identity_A"
    },
    "tenant_scope": {
      "kind": "TENANT",
      "tenant_id": "tenant_A"
    },
    "watermark_revision": 8,
    "target_revision": 9,
    "sealed_consumers": [
      {
        "subsystem": "SOURCE",
        "store_id": "source_A",
        "generation": 3
      },
      {
        "subsystem": "CACHE",
        "store_id": "cache_A",
        "generation": 4
      },
      {
        "subsystem": "RESTORE",
        "store_id": "restore_A",
        "generation": 7
      }
    ]
  },
  "positive": {
    "scope": {
      "kind": "GLOBAL_OWNER",
      "owner_ref": "identity_A"
    },
    "acknowledgments": [
      {
        "subsystem": "SOURCE",
        "store_id": "source_A",
        "generation": 3,
        "watermark_revision": 8,
        "applied_revision": 9
      },
      {
        "subsystem": "CACHE",
        "store_id": "cache_A",
        "generation": 4,
        "watermark_revision": 8,
        "applied_revision": 9
      },
      {
        "subsystem": "RESTORE",
        "store_id": "restore_A",
        "generation": 7,
        "watermark_revision": 8,
        "applied_revision": 9
      }
    ],
    "expected": "exact sealed quorum; visibility can open only permitted current projection"
  },
  "negative": [
    {
      "mutation": "ACK scope=TENANT tenant_A for GLOBAL_OWNER watermark",
      "expected": "DENY scope mismatch; incomplete"
    },
    {
      "mutation": "RESTORE generation6 instead of7",
      "expected": "STALE; no completion"
    },
    {
      "mutation": "three SOURCE copies replacing missing CACHE/RESTORE",
      "expected": "no quorum despite equal count"
    }
  ],
  "restart": {
    "durable": "sealed scope/consumer generations/revisions plus perstore ACK keys",
    "expected": "new restore generation invalidates old generation ACK before reopening reads"
  },
  "integration_delta": "Actual v2 Scope schema, SQL uniqueness and RESTORE enum must encode same chosen foundation",
  "runtime": "NOT_RUN",
  "foundation_commit": "94f91d93dea8766845c2ff9eeab0e44c09b78508"
}
```


### Интерпретация crash/replay для этого пути

Publish новой формы не изменяет смысл старых option IDs. Correction и delete создают текущие revision/watermark; возврат старого read receipt без visibility check запрещён. Analytics denominator строится по версии и наблюдаемому coverage, не по всему воображаемому населению Telegram. Внешние effects не входят в local correction transaction.


## X-08

Связанный исходный fixture — [многошаговый набор](../../../v1/examples/MULTISTEP_X_TRACES.json), scenario_id `X-08`.

### Начальные authoritative строки контрольного примера

```json
{
  "profile": {
    "id": "profile_X08",
    "state": "PRIVATE",
    "owner_identity_id": "owner_demo",
    "version": 1
  },
  "registry": {
    "normalized_key": "demo_handle",
    "reservation": null,
    "generation": 1
  }
}
```


### Шаг 1 · CR-15.profile.create.v1

Baseline JSON Pointer `/traces/7/steps/0`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-08_step_1",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "notice_version": 1,
      "opt_in": true
    },
    "idempotency_key": "idem_X-08_1",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-15.profile.create.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-08_step_1",
    "result": {
      "profile_id": "demo_profile_id",
      "version": 1,
      "state": "PRIVATE",
      "fields": {}
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-15.profile.create.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "profile.self",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Profile CAS + projection watermark + audit + idempotency"
}
```


### Шаг 2 · CR-16.handle.availability.v1

Baseline JSON Pointer `/traces/7/steps/1`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-08_step_2",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "handle": "demo_handle"
    }
  },
  "request_schema": "schemas/CR-16.handle.availability.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-08_step_2",
    "result": {
      "availability": "AVAILABLE",
      "reservation_generation": 1
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-16.handle.availability.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "handle.self",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "bounded read"
}
```


### Шаг 3 · CR-16.handle.claim.v1

Baseline JSON Pointer `/traces/7/steps/2`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-08_step_3",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "handle": "demo_handle"
    },
    "idempotency_key": "idem_X-08_3",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-16.handle.claim.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-08_step_3",
    "result": {
      "availability": "UNAVAILABLE",
      "reservation_generation": 1,
      "version": 1
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-16.handle.claim.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "handle.self",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Authoritative normalized handle unique CAS + profile pointer + audit + idempotency"
}
```


### Шаг 4 · CR-15.profile.publish.v1

Baseline JSON Pointer `/traces/7/steps/3`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-08_step_4",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "published_fields": [
        "display_name"
      ],
      "visibility": {
        "audience": "EXPLICIT_CONTEXT",
        "context_ids": [
          "community_demo"
        ]
      }
    },
    "idempotency_key": "idem_X-08_4",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-15.profile.publish.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-08_step_4",
    "result": {
      "profile_id": "demo_profile_id",
      "version": 2,
      "state": "PUBLISHED",
      "fields": {
        "display_name": "Demo"
      },
      "privacy_epoch": 2
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-15.profile.publish.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "profile.self",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Profile CAS + projection watermark + audit + idempotency"
}
```


### Шаг 5 · CR-15.profile.unpublish.v1

Baseline JSON Pointer `/traces/7/steps/4`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-08_step_5",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {},
    "idempotency_key": "idem_X-08_5",
    "expected_version": 2
  },
  "request_schema": "schemas/CR-15.profile.unpublish.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-08_step_5",
    "result": {
      "profile_id": "demo_profile_id",
      "version": 3,
      "state": "PRIVATE",
      "fields": {},
      "privacy_epoch": 2
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-15.profile.unpublish.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "profile.self",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Profile CAS + projection watermark + audit + idempotency"
}
```


### Шаг 6 · CR-16.handle.release.v1

Baseline JSON Pointer `/traces/7/steps/5`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-08_step_6",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "handle": "demo_handle",
      "generation": 1
    },
    "idempotency_key": "idem_X-08_6",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-16.handle.release.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-08_step_6",
    "result": {
      "availability": "UNAVAILABLE",
      "reservation_generation": 1,
      "version": 2
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-16.handle.release.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "handle.self",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Authoritative normalized handle unique CAS + profile pointer + audit + idempotency"
}
```


### Шаг 7 · CR-15.profile.delete.v1

Baseline JSON Pointer `/traces/7/steps/6`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-08_step_7",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "confirmation": "DELETE_PROFILE"
    },
    "idempotency_key": "idem_X-08_7",
    "expected_version": 3
  },
  "request_schema": "schemas/CR-15.profile.delete.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-08_step_7",
    "result": {
      "profile_id": "demo_profile_id",
      "version": 4,
      "state": "DELETION_PENDING",
      "fields": {},
      "profile_state": "DISABLED",
      "operation_id": "demo_operation_id",
      "privacy_epoch": 2
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-15.profile.delete.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "profile.self",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Profile CAS + projection watermark + audit + idempotency"
}
```


### Шаг 8 · CR-10.operation.read.v1

Baseline JSON Pointer `/traces/7/steps/7`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-08_step_8",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "operation_id": "demo_operation_id"
    }
  },
  "request_schema": "schemas/CR-10.operation.read.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-08_step_8",
    "result": {
      "operation_id": "demo_operation_id",
      "state": "QUEUED",
      "reason_code": "demo_reason_code",
      "observed_at": "2026-11-28T00:00:00Z"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-10.operation.read.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "operation.self",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "read current outcome"
}
```


### Отказные и конкурентные контрольные записи

```json
{
  "vector_id": "X-08.positive",
  "prestate": {
    "profile": {
      "id": "profile_X08",
      "state": "PRIVATE",
      "owner_identity_id": "owner_demo",
      "version": 1
    },
    "registry": {
      "normalized_key": "demo_handle",
      "reservation": null,
      "generation": 1
    }
  },
  "request": {
    "request_id": "request_X-08",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "handle": "demo_handle"
    },
    "idempotency_key": "idem_X-08",
    "expected_version": 1
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "local_outcome": "COMMIT",
    "transaction_write_set": [
      {
        "table": "handle_reservation",
        "key": "demo_handle",
        "set": {
          "owner_identity_id": "owner_demo",
          "state": "RESERVED",
          "generation": 1,
          "version": 1
        }
      },
      {
        "table": "profile",
        "key": "profile_X08",
        "set": {
          "handle": "demo_handle",
          "version": 2
        }
      }
    ],
    "atomic_includes": [
      "redacted audit record",
      "idempotency digest/result for mutation"
    ],
    "external_effect": "none in this local step",
    "recovery_and_ui": "Unique key admits one owner; unpublish preserves reservation; release starts cooldown/review; delete watermark blocks replay and reissue uses new generation without old identity links",
    "profile_delete_state": "DELETION_PENDING with immediate empty public fields; DELETED only after purge transition ST-034"
  },
  "authorityInvariants": [
    {
      "serverContext": "actor/tenant/resource derived from authenticated routing",
      "selectorAuthority": "none",
      "versionGuard": "compare expected_version against owning aggregate when mutation; read projection uses current scope",
      "on_failure": "safe canonical authorization/state/CAS error before owning write"
    }
  ],
  "runtime_status": "NOT_RUN"
}
```

```json
{
  "vector_id": "X-08.negative",
  "prestate": {
    "profile": {
      "id": "profile_X08",
      "state": "PRIVATE",
      "owner_identity_id": "owner_demo",
      "version": 1
    },
    "registry": {
      "normalized_key": "demo_handle",
      "reservation": null,
      "generation": 1
    }
  },
  "request": {
    "request_id": "request_X-08",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "handle": "demo_handle"
    },
    "idempotency_key": "idem_X-08",
    "expected_version": 1
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "error_code": "HANDLE_UNAVAILABLE",
    "transaction_write_set": [],
    "effect_count": 0,
    "audit": "redacted denial if audit available; no raw proof/answers",
    "recovery_and_ui": "Unique key admits one owner; unpublish preserves reservation; release starts cooldown/review; delete watermark blocks replay and reissue uses new generation without old identity links",
    "profile_delete_state": "DELETION_PENDING with immediate empty public fields; DELETED only after purge transition ST-034"
  },
  "authorityInvariants": [
    {
      "serverContext": "actor/tenant/resource derived from authenticated routing",
      "selectorAuthority": "none",
      "versionGuard": "compare expected_version against owning aggregate when mutation; read projection uses current scope",
      "on_failure": "safe canonical authorization/state/CAS error before owning write"
    }
  ],
  "runtime_status": "NOT_RUN"
}
```

```json
{
  "vector_id": "X-08.concurrent",
  "prestate": {
    "profile": {
      "id": "profile_X08",
      "state": "PRIVATE",
      "owner_identity_id": "owner_demo",
      "version": 1
    },
    "registry": {
      "normalized_key": "demo_handle",
      "reservation": null,
      "generation": 1
    }
  },
  "request": {
    "request_id": "request_X-08",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "handle": "demo_handle"
    },
    "idempotency_key": "idem_X-08",
    "expected_version": 1
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "outcome": "HANDLE_UNAVAILABLE",
    "second_write_set": [],
    "recovery_and_ui": "Unique key admits one owner; unpublish preserves reservation; release starts cooldown/review; delete watermark blocks replay and reissue uses new generation without old identity links",
    "profile_delete_state": "DELETION_PENDING with immediate empty public fields; DELETED only after purge transition ST-034"
  },
  "authorityInvariants": [
    {
      "serverContext": "actor/tenant/resource derived from authenticated routing",
      "selectorAuthority": "none",
      "versionGuard": "compare expected_version against owning aggregate when mutation; read projection uses current scope",
      "on_failure": "safe canonical authorization/state/CAS error before owning write"
    }
  ],
  "runtime_status": "NOT_RUN"
}
```


### Исправляющие конкретные ветви v2

```json
{
  "case_id": "R1-PRIVACY",
  "acceptance": [
    "A-72"
  ],
  "finding": [
    "D2-A04"
  ],
  "prestate": {
    "global_scope": {
      "kind": "GLOBAL_OWNER",
      "owner_ref": "identity_A"
    },
    "tenant_scope": {
      "kind": "TENANT",
      "tenant_id": "tenant_A"
    },
    "watermark_revision": 8,
    "target_revision": 9,
    "sealed_consumers": [
      {
        "subsystem": "SOURCE",
        "store_id": "source_A",
        "generation": 3
      },
      {
        "subsystem": "CACHE",
        "store_id": "cache_A",
        "generation": 4
      },
      {
        "subsystem": "RESTORE",
        "store_id": "restore_A",
        "generation": 7
      }
    ]
  },
  "positive": {
    "scope": {
      "kind": "GLOBAL_OWNER",
      "owner_ref": "identity_A"
    },
    "acknowledgments": [
      {
        "subsystem": "SOURCE",
        "store_id": "source_A",
        "generation": 3,
        "watermark_revision": 8,
        "applied_revision": 9
      },
      {
        "subsystem": "CACHE",
        "store_id": "cache_A",
        "generation": 4,
        "watermark_revision": 8,
        "applied_revision": 9
      },
      {
        "subsystem": "RESTORE",
        "store_id": "restore_A",
        "generation": 7,
        "watermark_revision": 8,
        "applied_revision": 9
      }
    ],
    "expected": "exact sealed quorum; visibility can open only permitted current projection"
  },
  "negative": [
    {
      "mutation": "ACK scope=TENANT tenant_A for GLOBAL_OWNER watermark",
      "expected": "DENY scope mismatch; incomplete"
    },
    {
      "mutation": "RESTORE generation6 instead of7",
      "expected": "STALE; no completion"
    },
    {
      "mutation": "three SOURCE copies replacing missing CACHE/RESTORE",
      "expected": "no quorum despite equal count"
    }
  ],
  "restart": {
    "durable": "sealed scope/consumer generations/revisions plus perstore ACK keys",
    "expected": "new restore generation invalidates old generation ACK before reopening reads"
  },
  "integration_delta": "Actual v2 Scope schema, SQL uniqueness and RESTORE enum must encode same chosen foundation",
  "runtime": "NOT_RUN",
  "foundation_commit": "94f91d93dea8766845c2ff9eeab0e44c09b78508"
}
```


### Интерпретация crash/replay для этого пути

Claim одной normalized строки двумя users допускает ровно одного owner. Unpublish, Release и Delete проверяются на отдельных исходных snapshots: первый скрывает публикацию и сохраняет reservation, второй освобождает handle с cooldown, третий закрывает профиль и запускает cleanup lifecycle. Старый generation URL или replay не ссылается на нового владельца.


## X-09

Связанный исходный fixture — [многошаговый набор](../../../v1/examples/MULTISTEP_X_TRACES.json), scenario_id `X-09`.

### Начальные authoritative строки контрольного примера

```json
{
  "rule": {
    "id": "demo_rule_id",
    "version": 1,
    "state": "PUBLISHED"
  },
  "causal_root": {
    "id": "demo_causal_root_id",
    "intent_limit": 2,
    "intents_reserved": 0,
    "path": []
  },
  "evaluation": null
}
```


### Шаг 1 · CR-09.rule.draft.save.v1

Baseline JSON Pointer `/traces/8/steps/0`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-09_step_1",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "rule_id": "demo_rule_id",
      "rule_version": 1,
      "rule": {
        "ruleId": "demo_rule_id",
        "tenantId": "demo_tenant_id",
        "resourceId": "demo_resource_id",
        "version": 1,
        "enabled": true,
        "trigger": "MESSAGE",
        "predicate": {
          "op": "contains",
          "field": "event.text",
          "value": "sale"
        },
        "actions": [
          {
            "type": "warn"
          }
        ],
        "limitsVersion": 1
      }
    },
    "idempotency_key": "idem_X-09_1",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-09.rule.draft.save.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-09_step_1",
    "result": {
      "rule_id": "demo_rule_id",
      "version": 2,
      "state": "DRAFT",
      "evaluation": "NOT_EVALUATED"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-09.rule.draft.save.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "rule.draft.save",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Rule version CAS + audit + idempotency"
}
```


### Шаг 2 · CR-09.rule.preview.v1

Baseline JSON Pointer `/traces/8/steps/1`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-09_step_2",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "rule_id": "demo_rule_id",
      "rule_version": 1,
      "sample_event_ids": []
    }
  },
  "request_schema": "schemas/CR-09.rule.preview.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-09_step_2",
    "result": {
      "rule_id": "demo_rule_id",
      "version": 1,
      "state": "DRAFT",
      "evaluation": "NOT_EVALUATED"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-09.rule.preview.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "rule.preview",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Preview read only"
}
```


### Шаг 3 · CR-14.assurance.evaluate.v1

Baseline JSON Pointer `/traces/8/steps/2`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-09_step_3",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "action_id": "demo_action_id",
      "target_id": "demo_target_id",
      "intent_hash": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
      "purpose": "STEP_UP",
      "target_version": 1
    },
    "idempotency_key": "idem_X-09_3",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-14.assurance.evaluate.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-09_step_3",
    "result": {
      "reference_id": "demo_reference_id",
      "state": "CHALLENGE",
      "expires_at": "2026-11-28T00:00:00Z",
      "proof_status": "NOT_ISSUED",
      "approval_status": "NOT_REQUIRED",
      "next_action": "VERIFY_FACTOR",
      "approval_reference_id": null,
      "version": 1
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-14.assurance.evaluate.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "assurance.self",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Challenge/proof/approval/JIT CAS + audit + idempotency"
}
```


### Шаг 4 · CR-14.assurance.establish.v1

Baseline JSON Pointer `/traces/8/steps/3`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-09_step_4",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "challenge_id": "demo_challenge_id",
      "factor_receipt_id": "demo_factor_receipt_id"
    },
    "idempotency_key": "idem_X-09_4",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-14.assurance.establish.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-09_step_4",
    "result": {
      "reference_id": "demo_reference_id",
      "state": "ACTIVE",
      "expires_at": "2026-11-28T00:00:00Z",
      "proof_status": "ACTIVE",
      "approval_status": "NOT_REQUIRED",
      "next_action": "REQUEST_APPROVAL",
      "challenge_version": 2,
      "version": 1
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-14.assurance.establish.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "assurance.self",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Challenge/proof/approval/JIT CAS + audit + idempotency"
}
```


### Шаг 5 · CR-09.rule.publish.v1

Baseline JSON Pointer `/traces/8/steps/4`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-09_step_5",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "rule_id": "demo_rule_id",
      "rule_version": 1
    },
    "idempotency_key": "idem_X-09_5",
    "expected_version": 2,
    "security_references": {
      "proof_id": "proof_X-09_5"
    }
  },
  "request_schema": "schemas/CR-09.rule.publish.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-09_step_5",
    "result": {
      "rule_id": "demo_rule_id",
      "version": 3,
      "state": "PUBLISHED",
      "evaluation": "NOT_EVALUATED"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-09.rule.publish.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "rule.publish",
    "assurance": "STEP_UP",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Rule version CAS + audit + idempotency"
}
```


### Шаг 6 · CR-18.rule.evaluate.v1

Baseline JSON Pointer `/traces/8/steps/5`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-09_step_6",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "rule_id": "demo_rule_id",
      "rule_version": 1,
      "event_id": "demo_event_id",
      "causal_root_id": "demo_causal_root_id",
      "mode": "EXECUTE"
    },
    "idempotency_key": "idem_X-09_6",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-18.rule.evaluate.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-09_step_6",
    "result": {
      "evaluation_id": "demo_evaluation_id",
      "state": "NO_MATCH",
      "planned_action_count": 0,
      "reason": "OK"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-18.rule.evaluate.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "system.rule.evaluate",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Execute: evaluation + root quota reservation + plan/outbox atomically. Preview: no durable quota/effect"
}
```


### Шаг 7 · CR-10.operation.read.v1

Baseline JSON Pointer `/traces/8/steps/6`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-09_step_7",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "operation_id": "demo_operation_id"
    }
  },
  "request_schema": "schemas/CR-10.operation.read.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-09_step_7",
    "result": {
      "operation_id": "demo_operation_id",
      "state": "QUEUED",
      "reason_code": "demo_reason_code",
      "observed_at": "2026-11-28T00:00:00Z"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-10.operation.read.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "operation.self",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "read current outcome"
}
```


### Шаг 8 · CR-09.rule.disable.v1

Baseline JSON Pointer `/traces/8/steps/7`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-09_step_8",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "rule_id": "demo_rule_id",
      "rule_version": 1
    },
    "idempotency_key": "idem_X-09_8",
    "expected_version": 3
  },
  "request_schema": "schemas/CR-09.rule.disable.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-09_step_8",
    "result": {
      "rule_id": "demo_rule_id",
      "version": 4,
      "state": "DISABLED",
      "evaluation": "NOT_EVALUATED"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-09.rule.disable.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "rule.disable",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Rule version CAS + audit + idempotency"
}
```


### Шаг 9 · CR-18.rule.evaluate.v1

Baseline JSON Pointer `/traces/8/steps/8`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-09_step_9",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "rule_id": "demo_rule_id",
      "rule_version": 1,
      "event_id": "demo_event_id",
      "causal_root_id": "demo_causal_root_id",
      "mode": "EXECUTE"
    },
    "idempotency_key": "idem_X-09_9",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-18.rule.evaluate.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-09_step_9",
    "result": {
      "evaluation_id": "demo_evaluation_id",
      "state": "NO_MATCH",
      "planned_action_count": 0,
      "reason": "OK"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-18.rule.evaluate.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "system.rule.evaluate",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Execute: evaluation + root quota reservation + plan/outbox atomically. Preview: no durable quota/effect"
}
```


### Отказные и конкурентные контрольные записи

```json
{
  "vector_id": "X-09.positive",
  "prestate": {
    "rule": {
      "id": "demo_rule_id",
      "version": 1,
      "state": "PUBLISHED"
    },
    "causal_root": {
      "id": "demo_causal_root_id",
      "intent_limit": 2,
      "intents_reserved": 0,
      "path": []
    },
    "evaluation": null
  },
  "request": {
    "request_id": "request_X-09",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "rule_id": "demo_rule_id",
      "rule_version": 1,
      "event_id": "demo_event_id",
      "causal_root_id": "demo_causal_root_id",
      "mode": "EXECUTE"
    },
    "idempotency_key": "idem_X-09",
    "expected_version": 1
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "local_outcome": "COMMIT",
    "transaction_write_set": [
      {
        "table": "causal_root",
        "key": "demo_causal_root_id",
        "set": {
          "intents_reserved": 1
        }
      },
      {
        "table": "rule_evaluation",
        "key": "evaluation_X09",
        "set": {
          "state": "PLANNED",
          "rule_version": 1
        }
      },
      {
        "table": "outbox",
        "key": "rule_intent_X09",
        "set": {
          "operation_id": "operation_rule_X09"
        }
      }
    ],
    "atomic_includes": [
      "redacted audit record",
      "idempotency digest/result for mutation"
    ],
    "external_effect": "separate Operation after commit; never in local transaction",
    "recovery_and_ui": "STOPPED discards current plan; atomic reservation protects parallel branches; kill switch blocks unsent plans; own Telegram update inherits root or stops on ambiguous provenance",
    "kill_switch_state": "DISABLED; queued worker rechecks rule version/state before effect; interrupted evaluation releases/discards its incomplete plan"
  },
  "authorityInvariants": [
    {
      "serverContext": "actor/tenant/resource derived from authenticated routing",
      "selectorAuthority": "none",
      "versionGuard": "compare expected_version against owning aggregate when mutation; read projection uses current scope",
      "on_failure": "safe canonical authorization/state/CAS error before owning write"
    }
  ],
  "runtime_status": "NOT_RUN"
}
```

```json
{
  "vector_id": "X-09.negative",
  "prestate": {
    "rule": {
      "id": "demo_rule_id",
      "version": 1,
      "state": "PUBLISHED"
    },
    "causal_root": {
      "id": "demo_causal_root_id",
      "intent_limit": 2,
      "intents_reserved": 0,
      "path": []
    },
    "evaluation": null
  },
  "request": {
    "request_id": "request_X-09",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "rule_id": "demo_rule_id",
      "rule_version": 1,
      "event_id": "demo_event_id",
      "causal_root_id": "demo_causal_root_id",
      "mode": "EXECUTE"
    },
    "idempotency_key": "idem_X-09",
    "expected_version": 1
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "error_code": "RULE_RECURSION_BLOCKED",
    "transaction_write_set": [],
    "effect_count": 0,
    "audit": "redacted denial if audit available; no raw proof/answers",
    "recovery_and_ui": "STOPPED discards current plan; atomic reservation protects parallel branches; kill switch blocks unsent plans; own Telegram update inherits root or stops on ambiguous provenance",
    "kill_switch_state": "DISABLED; queued worker rechecks rule version/state before effect; interrupted evaluation releases/discards its incomplete plan"
  },
  "authorityInvariants": [
    {
      "serverContext": "actor/tenant/resource derived from authenticated routing",
      "selectorAuthority": "none",
      "versionGuard": "compare expected_version against owning aggregate when mutation; read projection uses current scope",
      "on_failure": "safe canonical authorization/state/CAS error before owning write"
    }
  ],
  "runtime_status": "NOT_RUN"
}
```

```json
{
  "vector_id": "X-09.concurrent",
  "prestate": {
    "rule": {
      "id": "demo_rule_id",
      "version": 1,
      "state": "PUBLISHED"
    },
    "causal_root": {
      "id": "demo_causal_root_id",
      "intent_limit": 2,
      "intents_reserved": 0,
      "path": []
    },
    "evaluation": null
  },
  "request": {
    "request_id": "request_X-09",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "rule_id": "demo_rule_id",
      "rule_version": 1,
      "event_id": "demo_event_id",
      "causal_root_id": "demo_causal_root_id",
      "mode": "EXECUTE"
    },
    "idempotency_key": "idem_X-09",
    "expected_version": 1
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "outcome": "BUDGET_EXCEEDED",
    "second_write_set": [],
    "recovery_and_ui": "STOPPED discards current plan; atomic reservation protects parallel branches; kill switch blocks unsent plans; own Telegram update inherits root or stops on ambiguous provenance",
    "kill_switch_state": "DISABLED; queued worker rechecks rule version/state before effect; interrupted evaluation releases/discards its incomplete plan"
  },
  "authorityInvariants": [
    {
      "serverContext": "actor/tenant/resource derived from authenticated routing",
      "selectorAuthority": "none",
      "versionGuard": "compare expected_version against owning aggregate when mutation; read projection uses current scope",
      "on_failure": "safe canonical authorization/state/CAS error before owning write"
    }
  ],
  "runtime_status": "NOT_RUN"
}
```


### Исправляющие конкретные ветви v2

```json
{
  "case_id": "R1-RESERVATION",
  "acceptance": [
    "A-73"
  ],
  "finding": [
    "D2-A05"
  ],
  "prestate": {
    "root_id": "root_A",
    "intent_limit": 8,
    "intents_committed": 5,
    "compute_limit": 100000,
    "compute_charged": 1000,
    "reservation": {
      "id": "res_A",
      "evaluation_id": "eval_A",
      "amount": 2,
      "state": "RESERVED",
      "lease_epoch": 3
    }
  },
  "positive": {
    "after_commit": {
      "reservation_state": "COMMITTED",
      "intents_committed": 7,
      "evaluation_state": "PLANNED",
      "plan_id": "plan_A",
      "outbox_plan_id": "plan_A"
    },
    "transaction": [
      "reserve identity/amount/lease fence",
      "evaluation dedup event/rule/version/mode",
      "plan and outbox correlation",
      "root budget CAS"
    ]
  },
  "negative": [
    {
      "mutation": "parallel reservation amount2 after committed7/limit8",
      "expected": "STOPPED no partial plan"
    },
    {
      "mutation": "NO_MATCH compute cost100 not charged",
      "expected": "invalid budget accounting"
    }
  ],
  "restart": {
    "crash_before_commit": "RESERVED without commit evidence released/reconciled once under lease fence",
    "crash_after_commit": "COMMITTED reservation not released; existing plan/outbox remains",
    "late_replay": "closed-root marker denies fresh budget"
  },
  "integration_delta": "S3/S4 select one pre-reservation/compute protocol and exact recovery keys; totals alone never identify ownership",
  "runtime": "NOT_RUN",
  "foundation_commit": "94f91d93dea8766845c2ff9eeab0e44c09b78508"
}
```

```json
{
  "case_id": "R1-ANTIFLOOD",
  "acceptance": [
    "A-74"
  ],
  "finding": [
    "D2-A06"
  ],
  "prestate": {
    "key": {
      "subject_id": "subject_A",
      "resource_id": "resource_A"
    },
    "window_seconds": 10,
    "threshold_exclusive": 5,
    "time_source": "chosen authoritative observation time"
  },
  "event_sequence": [
    {
      "message_id": "m1",
      "at": "2026-11-28T12:00:01Z",
      "count": 1,
      "match": false
    },
    {
      "message_id": "m2",
      "at": "2026-11-28T12:00:02Z",
      "count": 2,
      "match": false
    },
    {
      "message_id": "m3",
      "at": "2026-11-28T12:00:03Z",
      "count": 3,
      "match": false
    },
    {
      "message_id": "m4",
      "at": "2026-11-28T12:00:04Z",
      "count": 4,
      "match": false
    },
    {
      "message_id": "m5",
      "at": "2026-11-28T12:00:05Z",
      "count": 5,
      "match": false
    },
    {
      "message_id": "m6",
      "at": "2026-11-28T12:00:06Z",
      "count": 6,
      "match": true
    },
    {
      "message_id": "m6",
      "at": "2026-11-28T12:00:06Z",
      "duplicate": true,
      "count": 6,
      "match": false
    }
  ],
  "positive": {
    "typed_fact": "threshold exceeded for subject_A/resource_A",
    "notification_max": "one suppression key per subject/community/UTC day",
    "all_messages_same_text": "does not deduplicate distinct message IDs"
  },
  "negative": [
    {
      "mutation": "message m6 from subject_B",
      "expected": "other subject counter; no trigger for subject_A"
    },
    {
      "mutation": "old/out-of-order event",
      "expected": "chosen detector late-event policy applies without resetting dedup"
    }
  ],
  "restart": {
    "durable": "window message identities and suppression marker",
    "expected": "same repeated delivery cannot trigger another notification"
  },
  "integration_delta": "Exact inclusive/exclusive boundary and ordering policy must be chosen in S4; current times avoid boundary ambiguity",
  "runtime": "NOT_RUN",
  "foundation_commit": "94f91d93dea8766845c2ff9eeab0e44c09b78508"
}
```


### Интерпретация crash/replay для этого пути

Local publish связывает proof с receipt без artificial Operation. Preview не пишет durable outbox/action reservation. Crash после reserve до plan commit восстанавливается по reservation identity/lease, а не по одному aggregate total. Повтор rule/version в path блокирует ветвь; own Telegram update с новым ID не обходит root quota. Anti-flood история задаётся detector fact, не одинаковыми event.text predicates.


## X-10

Связанный исходный fixture — [многошаговый набор](../../../v1/examples/MULTISTEP_X_TRACES.json), scenario_id `X-10`.

### Начальные authoritative строки контрольного примера

```json
{
  "restriction": {
    "id": "restriction_demo",
    "subject_id": "owner_demo",
    "state": "IN_FORCE"
  },
  "ticket": null,
  "op_jit": {
    "state": "EXPIRED",
    "case_id": "case_other"
  },
  "audit_sink": {
    "available": true
  }
}
```


### Шаг 1 · CR-11.ticket.create.v1

Baseline JSON Pointer `/traces/9/steps/0`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-10_step_1",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "community_id": "demo_community_id",
      "kind": "HELP",
      "body": "demo_body"
    },
    "idempotency_key": "idem_X-10_1",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-11.ticket.create.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-10_step_1",
    "result": {
      "ticket_id": "demo_ticket_id",
      "version": 1,
      "state": "OPEN"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-11.ticket.create.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "ticket.self",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Ticket CAS + message/assignment + audit + idempotency"
}
```


### Шаг 2 · CR-11.ticket.assign.v1

Baseline JSON Pointer `/traces/9/steps/1`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-10_step_2",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "ticket_id": "demo_ticket_id",
      "assignee_id": "demo_assignee_id",
      "reason_code": "demo_reason_code"
    },
    "idempotency_key": "idem_X-10_2",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-11.ticket.assign.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-10_step_2",
    "result": {
      "ticket_id": "demo_ticket_id",
      "version": 2,
      "state": "ASSIGNED"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-11.ticket.assign.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "ticket.assign",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Ticket CAS + message/assignment + audit + idempotency"
}
```


### Шаг 3 · CR-11.ticket.start_review.v1

Baseline JSON Pointer `/traces/9/steps/2`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-10_step_3",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "ticket_id": "demo_ticket_id"
    },
    "idempotency_key": "idem_X-10_3",
    "expected_version": 2
  },
  "request_schema": "schemas/CR-11.ticket.start_review.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-10_step_3",
    "result": {
      "ticket_id": "demo_ticket_id",
      "version": 3,
      "state": "IN_REVIEW"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-11.ticket.start_review.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "ticket.review",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "ASSIGNED",
  "transaction_write_set": "Ticket CAS + audit + idempotency + event"
}
```


### Шаг 4 · CR-14.assurance.jit.request.v1

Baseline JSON Pointer `/traces/9/steps/3`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-10_step_4",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "case_id": "demo_case_id",
      "purpose": "demo_purpose",
      "resource_id": "demo_resource_id",
      "actions": [
        "diagnostics.read"
      ],
      "resource_ids": [
        "resource_demo"
      ]
    },
    "idempotency_key": "idem_X-10_4",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-14.assurance.jit.request.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-10_step_4",
    "result": {
      "reference_id": "demo_reference_id",
      "state": "PENDING",
      "expires_at": "2026-11-28T00:00:00Z",
      "version": 1
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-14.assurance.jit.request.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "operator.jit",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Challenge/proof/approval/JIT CAS + audit + idempotency"
}
```


### Шаг 5 · CR-10.diagnostics.read.v1

Baseline JSON Pointer `/traces/9/steps/4`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-10_step_5",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "operation_id": "demo_operation_id"
    }
  },
  "request_schema": "schemas/CR-10.diagnostics.read.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-10_step_5",
    "result": {
      "operation_id": "demo_operation_id",
      "state": "QUEUED",
      "attempt_count": 1,
      "last_checked_at": "2026-11-28T00:00:00Z",
      "safe_reason": "demo_safe_reason"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-10.diagnostics.read.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "diagnostics.read",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "authorized projection"
}
```


### Шаг 6 · CR-11.appeal.review.v1

Baseline JSON Pointer `/traces/9/steps/5`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-10_step_6",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "ticket_id": "demo_ticket_id",
      "decision": "UPHOLD",
      "reason_code": "demo_reason_code"
    },
    "expected_version": 1,
    "idempotency_key": "idem_X-10_6"
  },
  "request_schema": "schemas/CR-11.appeal.review.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-10_step_6",
    "result": {
      "ticket_id": "demo_ticket_id",
      "decision": "UPHOLD",
      "version": 2,
      "sanction_change_required": false
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-11.appeal.review.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "appeal.review",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "IN_REVIEW",
  "transaction_write_set": "expected_version CAS; semantic payload hash + actor/tenant/operation/idempotency scope; same key/different payload IDEMPOTENCY_CONFLICT; replay visibility rechecked; no direct Telegram effect; failed tx rolls back all local writes"
}
```


### Шаг 7 · CR-11.ticket.reply.v1

Baseline JSON Pointer `/traces/9/steps/6`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-10_step_7",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "ticket_id": "demo_ticket_id",
      "body": "demo_body"
    },
    "idempotency_key": "idem_X-10_7",
    "expected_version": 3
  },
  "request_schema": "schemas/CR-11.ticket.reply.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-10_step_7",
    "result": {
      "ticket_id": "demo_ticket_id",
      "message_id": "demo_message_id",
      "version": 4,
      "state": "OPEN"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-11.ticket.reply.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "ticket.reply",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Ticket CAS + message/assignment + audit + idempotency"
}
```


### Шаг 8 · CR-11.ticket.resolve.v1

Baseline JSON Pointer `/traces/9/steps/7`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-10_step_8",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "ticket_id": "demo_ticket_id",
      "participant_reason": "demo_participant_reason",
      "outcome": "ANSWERED"
    },
    "idempotency_key": "idem_X-10_8",
    "expected_version": 4
  },
  "request_schema": "schemas/CR-11.ticket.resolve.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-10_step_8",
    "result": {
      "ticket_id": "demo_ticket_id",
      "version": 5,
      "state": "RESOLVED",
      "operation_id": null
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-11.ticket.resolve.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "ticket.resolve",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "IN_REVIEW",
  "transaction_write_set": "Ticket decision CAS + moderation owner commit plan + intent + outbox + audit + idempotency atomic"
}
```


### Шаг 9 · CR-11.ticket.close.v1

Baseline JSON Pointer `/traces/9/steps/8`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-10_step_9",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "ticket_id": "demo_ticket_id"
    },
    "idempotency_key": "idem_X-10_9",
    "expected_version": 5
  },
  "request_schema": "schemas/CR-11.ticket.close.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-10_step_9",
    "result": {
      "ticket_id": "demo_ticket_id",
      "version": 6,
      "state": "CLOSED"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-11.ticket.close.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "ticket.close",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "RESOLVED",
  "transaction_write_set": "Ticket CAS + message/assignment + audit + idempotency"
}
```


### Шаг 10 · CR-14.assurance.jit.close.v1

Baseline JSON Pointer `/traces/9/steps/9`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-10_step_10",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "jit_id": "demo_jit_id"
    },
    "idempotency_key": "idem_X-10_10",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-14.assurance.jit.close.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-10_step_10",
    "result": {
      "reference_id": "demo_reference_id",
      "state": "CLOSED",
      "expires_at": "2026-11-28T00:00:00Z",
      "version": 2
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-14.assurance.jit.close.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "operator.jit",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Challenge/proof/approval/JIT CAS + audit + idempotency"
}
```


### Отказные и конкурентные контрольные записи

```json
{
  "vector_id": "X-10.positive",
  "prestate": {
    "restriction": {
      "id": "restriction_demo",
      "subject_id": "owner_demo",
      "state": "IN_FORCE"
    },
    "ticket": null,
    "op_jit": {
      "state": "EXPIRED",
      "case_id": "case_other"
    },
    "audit_sink": {
      "available": true
    }
  },
  "request": {
    "request_id": "request_X-10",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "community_id": "demo_community_id",
      "kind": "APPEAL",
      "body": "Synthetic appeal",
      "restriction_id": "restriction_demo"
    },
    "idempotency_key": "idem_X-10",
    "expected_version": 1
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "local_outcome": "COMMIT",
    "transaction_write_set": [
      {
        "table": "ticket",
        "key": "ticket_X10",
        "set": {
          "kind": "APPEAL",
          "state": "OPEN",
          "version": 1,
          "restriction_id": "restriction_demo"
        }
      },
      {
        "table": "ticket_message",
        "key": "message_X10",
        "set": {
          "ticket_id": "ticket_X10",
          "body": "Synthetic appeal"
        }
      }
    ],
    "atomic_includes": [
      "redacted audit record",
      "idempotency digest/result for mutation"
    ],
    "external_effect": "none in this local step",
    "recovery_and_ui": "Assigned reviewer sees scoped minimal evidence. OP diagnostic read separately denies JIT_REQUIRED or temporary failure on unavailable audit; closing case revokes JIT; appeal does not remove sanction"
  },
  "authorityInvariants": [
    {
      "serverContext": "actor/tenant/resource derived from authenticated routing",
      "selectorAuthority": "none",
      "versionGuard": "compare expected_version against owning aggregate when mutation; read projection uses current scope",
      "on_failure": "safe canonical authorization/state/CAS error before owning write"
    }
  ],
  "runtime_status": "NOT_RUN"
}
```

```json
{
  "vector_id": "X-10.negative",
  "prestate": {
    "restriction": {
      "id": "restriction_demo",
      "subject_id": "owner_demo",
      "state": "IN_FORCE"
    },
    "ticket": null,
    "op_jit": {
      "state": "EXPIRED",
      "case_id": "case_other"
    },
    "audit_sink": {
      "available": true
    }
  },
  "request": {
    "request_id": "request_X-10",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "community_id": "demo_community_id",
      "kind": "APPEAL",
      "body": "Synthetic appeal",
      "restriction_id": "restriction_demo"
    },
    "idempotency_key": "idem_X-10",
    "expected_version": 1
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "error_code": "NOT_FOUND",
    "transaction_write_set": [],
    "effect_count": 0,
    "audit": "redacted denial if audit available; no raw proof/answers",
    "recovery_and_ui": "Assigned reviewer sees scoped minimal evidence. OP diagnostic read separately denies JIT_REQUIRED or temporary failure on unavailable audit; closing case revokes JIT; appeal does not remove sanction"
  },
  "authorityInvariants": [
    {
      "serverContext": "actor/tenant/resource derived from authenticated routing",
      "selectorAuthority": "none",
      "versionGuard": "compare expected_version against owning aggregate when mutation; read projection uses current scope",
      "on_failure": "safe canonical authorization/state/CAS error before owning write"
    }
  ],
  "runtime_status": "NOT_RUN"
}
```

```json
{
  "vector_id": "X-10.concurrent",
  "prestate": {
    "restriction": {
      "id": "restriction_demo",
      "subject_id": "owner_demo",
      "state": "IN_FORCE"
    },
    "ticket": null,
    "op_jit": {
      "state": "EXPIRED",
      "case_id": "case_other"
    },
    "audit_sink": {
      "available": true
    }
  },
  "request": {
    "request_id": "request_X-10",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "community_id": "demo_community_id",
      "kind": "APPEAL",
      "body": "Synthetic appeal",
      "restriction_id": "restriction_demo"
    },
    "idempotency_key": "idem_X-10",
    "expected_version": 1
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "outcome": "IDEMPOTENT_RESULT",
    "second_write_set": "same original scoped record or latest read projection, no duplicate effect",
    "recovery_and_ui": "Assigned reviewer sees scoped minimal evidence. OP diagnostic read separately denies JIT_REQUIRED or temporary failure on unavailable audit; closing case revokes JIT; appeal does not remove sanction"
  },
  "authorityInvariants": [
    {
      "serverContext": "actor/tenant/resource derived from authenticated routing",
      "selectorAuthority": "none",
      "versionGuard": "compare expected_version against owning aggregate when mutation; read projection uses current scope",
      "on_failure": "safe canonical authorization/state/CAS error before owning write"
    }
  ],
  "runtime_status": "NOT_RUN"
}
```


### Исправляющие конкретные ветви v2

```json
{
  "case_id": "R1-OPS",
  "acceptance": [
    "A-78"
  ],
  "finding": [
    "D2-A10"
  ],
  "prestate": {
    "profile": "CE-R1-OPS-01",
    "backup": "daily00:00UTC",
    "RPO_hours": 24,
    "RTO_work_hours": 4,
    "support": "MonFri[07:00,15:00)UTC"
  },
  "calendar_controls": [
    {
      "at": "2026-11-30T06:59:59Z",
      "support_open": false
    },
    {
      "at": "2026-11-30T07:00:00Z",
      "support_open": true
    },
    {
      "at": "2026-11-30T14:59:59Z",
      "support_open": true
    },
    {
      "at": "2026-11-30T15:00:00Z",
      "support_open": false
    },
    {
      "at": "2026-11-29T12:00:00Z",
      "support_open": false
    }
  ],
  "positive": {
    "incident_at": "2026-11-30T14:00:00Z",
    "RTO_deadline": "2026-12-01T10:00:00Z",
    "work_hours_by_day": [
      1,
      3
    ]
  },
  "negative": [
    {
      "mutation": "assume hourlybackup/RPO1h current",
      "expected": "superseded; daily snapshot loss14h within chosen24h"
    },
    {
      "mutation": "no assigned operator while schedule open",
      "expected": "availability reports absent operator separately, no false SLA"
    }
  ],
  "integration_delta": "chosen profile accepted foundation94f91; no actual operator/person or measured recovery invented",
  "runtime": "NOT_RUN",
  "foundation_commit": "94f91d93dea8766845c2ff9eeab0e44c09b78508"
}
```


### Интерпретация crash/replay для этого пути

Case-bound JIT на ticket A не даёт diagnostics ticket B. Crash после ticket reply commit до ответа возвращает то же сообщение при current visibility. Audit failure или expired JIT до чувствительного чтения закрывает доступ. Appeal decision не снимает sanction без отдельного authorized effect и observation. Closed case инвалидирует case-bound privileged повтор.


## X-11

Связанный исходный fixture — [многошаговый набор](../../../v1/examples/MULTISTEP_X_TRACES.json), scenario_id `X-11`.

### Начальные authoritative строки контрольного примера

```json
{
  "restore": {
    "id": "restore_demo",
    "state": "ISOLATED"
  },
  "snapshot": {
    "privacy_watermark": 1,
    "grant_epoch": 1,
    "binding_epoch": 1,
    "rule_epoch": 1
  },
  "authoritative_ledger": {
    "available": true,
    "privacy_watermark": 7,
    "grant_epoch": 9,
    "binding_epoch": 4,
    "rule_epoch": 5
  }
}
```


### Шаг 1 · CR-15.profile.delete.v1

Baseline JSON Pointer `/traces/10/steps/0`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-11_step_1",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "confirmation": "DELETE_PROFILE"
    },
    "idempotency_key": "idem_X-11_1",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-15.profile.delete.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-11_step_1",
    "result": {
      "profile_id": "demo_profile_id",
      "version": 2,
      "state": "DELETION_PENDING",
      "fields": {},
      "profile_state": "DISABLED",
      "operation_id": "demo_operation_id",
      "privacy_epoch": 2
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-15.profile.delete.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "profile.self",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Profile CAS + projection watermark + audit + idempotency"
}
```


### Шаг 2 · CR-08.grant.revoke.v1

Baseline JSON Pointer `/traces/10/steps/1`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-11_step_2",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "grant_id": "demo_grant_id",
      "resource_id": "demo_resource_id",
      "subject_selector": "demo_subject_selector",
      "reason": "demo_reason"
    },
    "idempotency_key": "idem_X-11_2",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-08.grant.revoke.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-11_step_2",
    "result": {
      "grant_id": "demo_grant_id",
      "version": 2,
      "state": "REVOKED",
      "operation_id": "demo_operation_id"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-08.grant.revoke.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "access.manage",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Grant CAS + version watermark + audit + outbox + idempotency"
}
```


### Шаг 3 · CR-01.binding.rotate.v1

Baseline JSON Pointer `/traces/10/steps/2`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-11_step_3",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "binding_id": "demo_binding_id",
      "secret_receipt_id": "demo_secret_receipt_id"
    },
    "idempotency_key": "idem_X-11_3",
    "expected_version": 1,
    "security_references": {
      "proof_id": "proof_X-11_3"
    }
  },
  "request_schema": "schemas/CR-01.binding.rotate.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-11_step_3",
    "result": {
      "binding_id": "demo_binding_id",
      "version": 2,
      "state": "ACTIVE",
      "operation_id": "demo_operation_id"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-01.binding.rotate.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "binding.manage",
    "assurance": "STEP_UP_AND_APPLICABLE_APPROVAL",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Binding CAS + epoch + audit + outbox + idempotency"
}
```


### Шаг 4 · CR-09.rule.disable.v1

Baseline JSON Pointer `/traces/10/steps/3`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-11_step_4",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "rule_id": "demo_rule_id",
      "rule_version": 1
    },
    "idempotency_key": "idem_X-11_4",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-09.rule.disable.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-11_step_4",
    "result": {
      "rule_id": "demo_rule_id",
      "version": 2,
      "state": "DISABLED",
      "evaluation": "NOT_EVALUATED"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-09.rule.disable.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "rule.disable",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Rule version CAS + audit + idempotency"
}
```


### Шаг 5 · INTERNAL.restoreReconcile.v1

Baseline JSON Pointer `/traces/10/steps/4`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "restore_id": "restore_demo",
    "authoritative_watermarks": {
      "privacy": 7,
      "grant": 9,
      "binding": 4,
      "rule": 5
    }
  }
}
```


### Шаг 6 · CR-10.operation.read.v1

Baseline JSON Pointer `/traces/10/steps/5`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-11_step_6",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "operation_id": "demo_operation_id"
    }
  },
  "request_schema": "schemas/CR-10.operation.read.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-11_step_6",
    "result": {
      "operation_id": "demo_operation_id",
      "state": "QUEUED",
      "reason_code": "demo_reason_code",
      "observed_at": "2026-11-28T00:00:00Z"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-10.operation.read.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "operation.self",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "read current outcome"
}
```


### Отказные и конкурентные контрольные записи

```json
{
  "vector_id": "X-11.positive",
  "prestate": {
    "restore": {
      "id": "restore_demo",
      "state": "ISOLATED"
    },
    "snapshot": {
      "privacy_watermark": 1,
      "grant_epoch": 1,
      "binding_epoch": 1,
      "rule_epoch": 1
    },
    "authoritative_ledger": {
      "available": true,
      "privacy_watermark": 7,
      "grant_epoch": 9,
      "binding_epoch": 4,
      "rule_epoch": 5
    }
  },
  "request": {
    "procedure_id": "INTERNAL.restoreReconcile.v1",
    "restore_id": "restore_demo",
    "target_watermarks": {
      "privacy": 7,
      "grant": 9,
      "binding": 4,
      "rule": 5
    }
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "local_outcome": "COMMIT",
    "transaction_write_set": [
      {
        "table": "restore_checkpoint",
        "key": "restore_demo",
        "set": {
          "privacy_watermark": 7,
          "grant_epoch": 9,
          "binding_epoch": 4,
          "rule_epoch": 5,
          "state": "RECONCILED"
        }
      },
      {
        "table": "read_projection",
        "key": "deleted_profile",
        "set": {
          "state": "SUPPRESSED"
        }
      },
      {
        "table": "outbox",
        "key": "stale_job",
        "set": {
          "state": "CANCELLED"
        }
      }
    ],
    "atomic_includes": [
      "redacted audit record",
      "idempotency digest/result for mutation"
    ],
    "external_effect": "none in this local step",
    "recovery_and_ui": "Do not open readers/workers before latest authoritative watermarks applied; tombstones never relink deleted identity; ambiguous earlier effects preserve UNKNOWN"
  },
  "runtime_status": "NOT_RUN"
}
```

```json
{
  "vector_id": "X-11.negative",
  "prestate": {
    "restore": {
      "id": "restore_demo",
      "state": "ISOLATED"
    },
    "snapshot": {
      "privacy_watermark": 1,
      "grant_epoch": 1,
      "binding_epoch": 1,
      "rule_epoch": 1
    },
    "authoritative_ledger": {
      "available": true,
      "privacy_watermark": 7,
      "grant_epoch": 9,
      "binding_epoch": 4,
      "rule_epoch": 5
    }
  },
  "request": {
    "procedure_id": "INTERNAL.restoreReconcile.v1",
    "restore_id": "restore_demo",
    "target_watermarks": {
      "privacy": 7,
      "grant": 9,
      "binding": 4,
      "rule": 5
    }
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "error_code": "TEMPORARILY_UNAVAILABLE",
    "transaction_write_set": [],
    "effect_count": 0,
    "audit": "redacted denial if audit available; no raw proof/answers",
    "recovery_and_ui": "Do not open readers/workers before latest authoritative watermarks applied; tombstones never relink deleted identity; ambiguous earlier effects preserve UNKNOWN"
  },
  "runtime_status": "NOT_RUN"
}
```

```json
{
  "vector_id": "X-11.concurrent",
  "prestate": {
    "restore": {
      "id": "restore_demo",
      "state": "ISOLATED"
    },
    "snapshot": {
      "privacy_watermark": 1,
      "grant_epoch": 1,
      "binding_epoch": 1,
      "rule_epoch": 1
    },
    "authoritative_ledger": {
      "available": true,
      "privacy_watermark": 7,
      "grant_epoch": 9,
      "binding_epoch": 4,
      "rule_epoch": 5
    }
  },
  "request": {
    "procedure_id": "INTERNAL.restoreReconcile.v1",
    "restore_id": "restore_demo",
    "target_watermarks": {
      "privacy": 7,
      "grant": 9,
      "binding": 4,
      "rule": 5
    }
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "outcome": "REPEAT_RECONCILIATION_BARRIER",
    "second_write_set": "same original scoped record or latest read projection, no duplicate effect",
    "recovery_and_ui": "Do not open readers/workers before latest authoritative watermarks applied; tombstones never relink deleted identity; ambiguous earlier effects preserve UNKNOWN"
  },
  "runtime_status": "NOT_RUN"
}
```


### Исправляющие конкретные ветви v2

```json
{
  "case_id": "R1-PRIVACY",
  "acceptance": [
    "A-72"
  ],
  "finding": [
    "D2-A04"
  ],
  "prestate": {
    "global_scope": {
      "kind": "GLOBAL_OWNER",
      "owner_ref": "identity_A"
    },
    "tenant_scope": {
      "kind": "TENANT",
      "tenant_id": "tenant_A"
    },
    "watermark_revision": 8,
    "target_revision": 9,
    "sealed_consumers": [
      {
        "subsystem": "SOURCE",
        "store_id": "source_A",
        "generation": 3
      },
      {
        "subsystem": "CACHE",
        "store_id": "cache_A",
        "generation": 4
      },
      {
        "subsystem": "RESTORE",
        "store_id": "restore_A",
        "generation": 7
      }
    ]
  },
  "positive": {
    "scope": {
      "kind": "GLOBAL_OWNER",
      "owner_ref": "identity_A"
    },
    "acknowledgments": [
      {
        "subsystem": "SOURCE",
        "store_id": "source_A",
        "generation": 3,
        "watermark_revision": 8,
        "applied_revision": 9
      },
      {
        "subsystem": "CACHE",
        "store_id": "cache_A",
        "generation": 4,
        "watermark_revision": 8,
        "applied_revision": 9
      },
      {
        "subsystem": "RESTORE",
        "store_id": "restore_A",
        "generation": 7,
        "watermark_revision": 8,
        "applied_revision": 9
      }
    ],
    "expected": "exact sealed quorum; visibility can open only permitted current projection"
  },
  "negative": [
    {
      "mutation": "ACK scope=TENANT tenant_A for GLOBAL_OWNER watermark",
      "expected": "DENY scope mismatch; incomplete"
    },
    {
      "mutation": "RESTORE generation6 instead of7",
      "expected": "STALE; no completion"
    },
    {
      "mutation": "three SOURCE copies replacing missing CACHE/RESTORE",
      "expected": "no quorum despite equal count"
    }
  ],
  "restart": {
    "durable": "sealed scope/consumer generations/revisions plus perstore ACK keys",
    "expected": "new restore generation invalidates old generation ACK before reopening reads"
  },
  "integration_delta": "Actual v2 Scope schema, SQL uniqueness and RESTORE enum must encode same chosen foundation",
  "runtime": "NOT_RUN",
  "foundation_commit": "94f91d93dea8766845c2ff9eeab0e44c09b78508"
}
```

```json
{
  "case_id": "R1-CONSUMER",
  "acceptance": [
    "A-73"
  ],
  "finding": [
    "D2-A05"
  ],
  "prestate": {
    "event_id": "event_A",
    "consumers": [
      "projection_A",
      "runner_A"
    ],
    "applications": [
      {
        "consumer_id": "projection_A",
        "event_id": "event_A",
        "state": "APPLIED",
        "version": 1
      }
    ]
  },
  "positive": {
    "after_restart": [
      {
        "consumer_id": "projection_A",
        "event_id": "event_A",
        "state": "APPLIED",
        "version": 1
      },
      {
        "consumer_id": "runner_A",
        "event_id": "event_A",
        "state": "APPLIED",
        "version": 1
      }
    ],
    "writes": "runner_A only; projection duplicate skipped"
  },
  "negative": [
    {
      "mutation": "inbox APPLIED with no consumer identity",
      "expected": "insufficient evidence; cannot infer both consumers committed"
    }
  ],
  "concurrent": {
    "interleaving": "same event delivered twice to runner_A",
    "expected": "unique consumer/event commit; one domain effect/outbox"
  },
  "restart": {
    "crash": "projection commits before runner starts",
    "expected": "projection remains applied; runner pending independently"
  },
  "integration_delta": "S3 exact applied-marker PK and atomic domain/write/outbox boundary required",
  "runtime": "NOT_RUN",
  "foundation_commit": "94f91d93dea8766845c2ff9eeab0e44c09b78508"
}
```

```json
{
  "case_id": "R1-RESERVATION",
  "acceptance": [
    "A-73"
  ],
  "finding": [
    "D2-A05"
  ],
  "prestate": {
    "root_id": "root_A",
    "intent_limit": 8,
    "intents_committed": 5,
    "compute_limit": 100000,
    "compute_charged": 1000,
    "reservation": {
      "id": "res_A",
      "evaluation_id": "eval_A",
      "amount": 2,
      "state": "RESERVED",
      "lease_epoch": 3
    }
  },
  "positive": {
    "after_commit": {
      "reservation_state": "COMMITTED",
      "intents_committed": 7,
      "evaluation_state": "PLANNED",
      "plan_id": "plan_A",
      "outbox_plan_id": "plan_A"
    },
    "transaction": [
      "reserve identity/amount/lease fence",
      "evaluation dedup event/rule/version/mode",
      "plan and outbox correlation",
      "root budget CAS"
    ]
  },
  "negative": [
    {
      "mutation": "parallel reservation amount2 after committed7/limit8",
      "expected": "STOPPED no partial plan"
    },
    {
      "mutation": "NO_MATCH compute cost100 not charged",
      "expected": "invalid budget accounting"
    }
  ],
  "restart": {
    "crash_before_commit": "RESERVED without commit evidence released/reconciled once under lease fence",
    "crash_after_commit": "COMMITTED reservation not released; existing plan/outbox remains",
    "late_replay": "closed-root marker denies fresh budget"
  },
  "integration_delta": "S3/S4 select one pre-reservation/compute protocol and exact recovery keys; totals alone never identify ownership",
  "runtime": "NOT_RUN",
  "foundation_commit": "94f91d93dea8766845c2ff9eeab0e44c09b78508"
}
```


### Интерпретация crash/replay для этого пути

Restore начинается из backup до delete/revoke/rotation/disable. Новое store generation не принимает старые ACK. Только sealed exact scope/revision/consumer-generation quorum позволяет открыть reads/jobs. Partial consumer commit не повторяется для уже применившего consumer. Возможная старая отправка восстанавливается как UNKNOWN, а не как гарантированно неотправленная задача.


## X-12

Связанный исходный fixture — [многошаговый набор](../../../v1/examples/MULTISTEP_X_TRACES.json), scenario_id `X-12`.

### Начальные authoritative строки контрольного примера

```json
{
  "entitlement": {
    "version": 3,
    "plan": "FREE",
    "rule_limit": 1,
    "active_rule_count": 2
  },
  "preferences": {
    "locale": "en",
    "presentation": "ADVANCED",
    "version": 1
  },
  "data": {
    "complex_rule_version": 5
  },
  "session": {
    "state": "ACTIVE"
  }
}
```


### Шаг 1 · CR-03.entitlements.read.v1

Baseline JSON Pointer `/traces/11/steps/0`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-12_step_1",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {}
  },
  "request_schema": "schemas/CR-03.entitlements.read.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-12_step_1",
    "result": {
      "plan": "FREE",
      "version": 1,
      "usage": []
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-03.entitlements.read.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "entitlements.read",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "read committed quota snapshot"
}
```


### Шаг 2 · CR-02.preferences.read.v1

Baseline JSON Pointer `/traces/11/steps/1`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-12_step_2",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {}
  },
  "request_schema": "schemas/CR-02.preferences.read.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-12_step_2",
    "result": {
      "locale": "ru",
      "reduced_motion": false,
      "version": 1
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-02.preferences.read.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "preferences.self",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "read snapshot"
}
```


### Шаг 3 · CR-02.preferences.update.v1

Baseline JSON Pointer `/traces/11/steps/2`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-12_step_3",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "locale": "ru",
      "reduced_motion": false
    },
    "idempotency_key": "idem_X-12_3",
    "expected_version": 1
  },
  "request_schema": "schemas/CR-02.preferences.update.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-12_step_3",
    "result": {
      "locale": "ru",
      "reduced_motion": false,
      "version": 2
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-02.preferences.update.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "preferences.self",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Preference CAS + audit + idempotency"
}
```


### Шаг 4 · CR-09.rule.preview.v1

Baseline JSON Pointer `/traces/11/steps/3`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-12_step_4",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "rule_id": "demo_rule_id",
      "rule_version": 1,
      "sample_event_ids": []
    }
  },
  "request_schema": "schemas/CR-09.rule.preview.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-12_step_4",
    "result": {
      "rule_id": "demo_rule_id",
      "version": 1,
      "state": "DRAFT",
      "evaluation": "NOT_EVALUATED"
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-09.rule.preview.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "rule.preview",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "Preview read only"
}
```


### Шаг 5 · CR-03.home.read.v1

Baseline JSON Pointer `/traces/11/steps/4`; request `/request`, expected reply `/expected_response` относительно этой записи. Это контрольный fixture, а не доказанный переход от предыдущей строки.

```json
{
  "request": {
    "request_id": "X-12_step_5",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "community_id": "demo_community_id"
    }
  },
  "request_schema": "schemas/CR-03.home.read.v1.schema.json#/$defs/request",
  "expected_response": {
    "request_id": "X-12_step_5",
    "result": {
      "community_id": "demo_community_id",
      "name": "demo_name",
      "description": "demo_description",
      "rules_version": 1,
      "onboarding": {
        "state": "NOT_STARTED",
        "submission_id": null
      },
      "grant": {
        "state": "NONE",
        "version": null
      },
      "observation": "PRESENT",
      "observed_at": "2026-11-28T00:00:00Z",
      "actions": []
    },
    "correlation_id": "demo_correlation_id"
  },
  "result_schema": "schemas/CR-03.home.read.v1.schema.json#/$defs/result",
  "auth": {
    "capability": "home.read",
    "assurance": "SESSION",
    "context": "authoritative actor/session/tenant/resource/audience/epoch derived by dispatcher; proof+approval/JIT freshly verified as applicable"
  },
  "preconditions": "CURRENT",
  "transaction_write_set": "consistent read model"
}
```


### Отказные и конкурентные контрольные записи

```json
{
  "vector_id": "X-12.positive",
  "prestate": {
    "entitlement": {
      "version": 3,
      "plan": "FREE",
      "rule_limit": 1,
      "active_rule_count": 2
    },
    "preferences": {
      "locale": "en",
      "presentation": "ADVANCED",
      "version": 1
    },
    "data": {
      "complex_rule_version": 5
    },
    "session": {
      "state": "ACTIVE"
    }
  },
  "request": {
    "request_id": "request_X-12",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "community_id": "demo_community_id"
    }
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "local_outcome": "READ_CURRENT",
    "transaction_write_set": [],
    "atomic_includes": [
      "redacted audit record",
      "idempotency digest/result for mutation"
    ],
    "external_effect": "none in this local step",
    "recovery_and_ui": "Read latest entitlements, retain saved data. New excess action denied ENTITLEMENT_LIMIT separately; locale labels do not change rights, SIMPLE shows complex rule summary unchanged"
  },
  "authorityInvariants": [
    {
      "serverContext": "actor/tenant/resource derived from authenticated routing",
      "selectorAuthority": "none",
      "versionGuard": "compare expected_version against owning aggregate when mutation; read projection uses current scope",
      "on_failure": "safe canonical authorization/state/CAS error before owning write"
    }
  ],
  "runtime_status": "NOT_RUN"
}
```

```json
{
  "vector_id": "X-12.negative",
  "prestate": {
    "entitlement": {
      "version": 3,
      "plan": "FREE",
      "rule_limit": 1,
      "active_rule_count": 2
    },
    "preferences": {
      "locale": "en",
      "presentation": "ADVANCED",
      "version": 1
    },
    "data": {
      "complex_rule_version": 5
    },
    "session": {
      "state": "ACTIVE"
    }
  },
  "request": {
    "request_id": "request_X-12",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "community_id": "demo_community_id"
    }
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "error_code": "UNAUTHENTICATED",
    "transaction_write_set": [],
    "effect_count": 0,
    "audit": "redacted denial if audit available; no raw proof/answers",
    "recovery_and_ui": "Read latest entitlements, retain saved data. New excess action denied ENTITLEMENT_LIMIT separately; locale labels do not change rights, SIMPLE shows complex rule summary unchanged"
  },
  "authorityInvariants": [
    {
      "serverContext": "actor/tenant/resource derived from authenticated routing",
      "selectorAuthority": "none",
      "versionGuard": "compare expected_version against owning aggregate when mutation; read projection uses current scope",
      "on_failure": "safe canonical authorization/state/CAS error before owning write"
    }
  ],
  "runtime_status": "NOT_RUN"
}
```

```json
{
  "vector_id": "X-12.concurrent",
  "prestate": {
    "entitlement": {
      "version": 3,
      "plan": "FREE",
      "rule_limit": 1,
      "active_rule_count": 2
    },
    "preferences": {
      "locale": "en",
      "presentation": "ADVANCED",
      "version": 1
    },
    "data": {
      "complex_rule_version": 5
    },
    "session": {
      "state": "ACTIVE"
    }
  },
  "request": {
    "request_id": "request_X-12",
    "scope": {
      "tenant_id": "demo_tenant_id"
    },
    "input": {
      "community_id": "demo_community_id"
    }
  },
  "trusted_actor": {
    "subject_id": "owner_demo",
    "tenant_id": "demo_tenant_id",
    "session_epoch": 1,
    "resource_id": "demo_resource_id"
  },
  "expected": {
    "outcome": "READ_CURRENT_PROJECTION",
    "second_write_set": "same original scoped record or latest read projection, no duplicate effect",
    "recovery_and_ui": "Read latest entitlements, retain saved data. New excess action denied ENTITLEMENT_LIMIT separately; locale labels do not change rights, SIMPLE shows complex rule summary unchanged"
  },
  "authorityInvariants": [
    {
      "serverContext": "actor/tenant/resource derived from authenticated routing",
      "selectorAuthority": "none",
      "versionGuard": "compare expected_version against owning aggregate when mutation; read projection uses current scope",
      "on_failure": "safe canonical authorization/state/CAS error before owning write"
    }
  ],
  "runtime_status": "NOT_RUN"
}
```


### Исправляющие конкретные ветви v2

```json
{
  "case_id": "R1-MIGRATION",
  "acceptance": [
    "A-76"
  ],
  "finding": [
    "D2-A08"
  ],
  "prestate": {
    "campaign_id": "migration_A",
    "state": "DRAFT",
    "version": 1,
    "cohort_snapshot_id": "cohort_A",
    "observed_count": 3,
    "coverage": "OBSERVED_SUBSET",
    "cursor": 0
  },
  "positive": {
    "transitions": [
      {
        "action": "start",
        "from": "DRAFT",
        "to": "RUNNING",
        "version": 2
      },
      {
        "action": "pause",
        "from": "RUNNING",
        "to": "PAUSED",
        "version": 3,
        "cursor": 2
      },
      {
        "action": "resume",
        "from": "PAUSED",
        "to": "RUNNING",
        "version": 4,
        "cursor": 2
      },
      {
        "action": "finish",
        "from": "RUNNING",
        "to": "FINISHED",
        "version": 5,
        "cursor": 3
      }
    ]
  },
  "negative": [
    {
      "mutation": "resume version2 while campaign version3",
      "expected": "VERSION_CONFLICT; cursor remains2"
    },
    {
      "mutation": "coverage=ALL_TELEGRAM_MEMBERS without evidence",
      "expected": "unsupported claim"
    }
  ],
  "restart": {
    "durable": "campaign PAUSEDv3 cohort_A cursor2 job receipts",
    "expected": "resume same snapshot at cursor2; previously submitted external Operations keep independent UNKNOWN"
  },
  "integration_delta": "final action/state vocabulary must bind actual S3 campaign enum; fixture state FINISHED is explicit expected direction until source sync",
  "runtime": "NOT_RUN",
  "foundation_commit": "94f91d93dea8766845c2ff9eeab0e44c09b78508"
}
```

```json
{
  "case_id": "R1-OPS",
  "acceptance": [
    "A-78"
  ],
  "finding": [
    "D2-A10"
  ],
  "prestate": {
    "profile": "CE-R1-OPS-01",
    "backup": "daily00:00UTC",
    "RPO_hours": 24,
    "RTO_work_hours": 4,
    "support": "MonFri[07:00,15:00)UTC"
  },
  "calendar_controls": [
    {
      "at": "2026-11-30T06:59:59Z",
      "support_open": false
    },
    {
      "at": "2026-11-30T07:00:00Z",
      "support_open": true
    },
    {
      "at": "2026-11-30T14:59:59Z",
      "support_open": true
    },
    {
      "at": "2026-11-30T15:00:00Z",
      "support_open": false
    },
    {
      "at": "2026-11-29T12:00:00Z",
      "support_open": false
    }
  ],
  "positive": {
    "incident_at": "2026-11-30T14:00:00Z",
    "RTO_deadline": "2026-12-01T10:00:00Z",
    "work_hours_by_day": [
      1,
      3
    ]
  },
  "negative": [
    {
      "mutation": "assume hourlybackup/RPO1h current",
      "expected": "superseded; daily snapshot loss14h within chosen24h"
    },
    {
      "mutation": "no assigned operator while schedule open",
      "expected": "availability reports absent operator separately, no false SLA"
    }
  ],
  "integration_delta": "chosen profile accepted foundation94f91; no actual operator/person or measured recovery invented",
  "runtime": "NOT_RUN",
  "foundation_commit": "94f91d93dea8766845c2ff9eeab0e44c09b78508"
}
```


### Интерпретация crash/replay для этого пути

Locale update сохраняет stable choice/field IDs и grants. Переход SIMPLE не теряет advanced fields. Entitlement downgrade сохраняет readable data, но gate новой mutation проверяет актуальную quota/plan version. Повтор старого результата после grant revoke не возвращает скрытую проекцию. Изменение schedule следует единой OPS revision.


## Итог предметного разбора

Приведены12 конкретных initial snapshots,86 контрольных request/result шагов и36 semantic positive/negative/concurrent records. Это полное воспроизведение исходных X-контролей с анализом failure points; оно не превращает known-defect v1 в закрытый v2. Остаточные зависимости: actual permit/enrollment/proof/ACK/consumer/evaluation/default/migration schema и writers; canonical bind параметров между шагами; полный build/config/start/health/rollback S4. Эти зависимости связаны с A-69…78 и finding ledger. При получении v2 артефактов exact fixtures rebind выполняет редактор examples, а рецензент сверяет непрерывность результатов. Product execution NOT_RUN.


## Current graph first independent continuity review · in progress

The separate `examples/CURRENT_X_BRANCH_GRAPH.json` was inspected while its author explicitly reported active edits. This is a defect ledger for that first graph, not a final graph verdict and not a schema/runtime acceptance result. The historical baseline above remains unchanged. Exact source authority is S3 07595d0 and S4 65ccb76. Findings were sent directly to the examples author for correction; resolution requires stable-byte reread.

| JSON pointer | Concrete first-review finding |
| --- | --- |
| /scenarios/0/branches/1/nodes/3/after/binding_epoch | Rotation retained epoch1 while next read returned epoch2; persisted after snapshot must carry the rotated epoch. |
| /scenarios/0/branches/0/nodes/0/expected_response/result/state | Wire ACTIVE alongside stored BOOTSTRAP needs explicit canonical projection explanation or current-source gap; never silently upgrades authority. |
| /scenarios/0/branches/0/nodes/2/expected_response/result/expires_at | Blanket20:15 expiry from20:01 exceeds permit300s. Challenge300/proof120 must also be separately checked; finite server-returned times cannot invent longer normative TTL. |
| /scenarios/6/branches/0/nodes/6/request/input | analytics from==to has empty interval; use ordered bounds with meaningful expected coverage. |
| /scenarios/7/branches/0/nodes/3 | Published display_name Demo requires a preceding saved field or exact seeded authoritative profile prestate; publish does not manufacture the value. |
| /scenarios/9/branches/2/nodes/1/request/input/jit_id | Decide selector differed from request node0 returned reference_id; close must use the same actual grant identity. |
| /scenarios/10/branches/0/nodes | Distinct profile deletion, grant revoke and binding rotate returned one shared OperationID; use one durable identity per independent effect intent. |
| /scenarios/11/branches/0/nodes/1 | COMMIT schedule differed from preceding signed PREVIEW; result still PREVIEW and supplied no committed migration ID. |
| /scenarios/11/branches/0/nodes/3 | Read v1 PAUSED followed ACTIVATE v2 RUNNING without an intervening writer. |
| /scenarios/11/branches/0/nodes/5 | ACTIVATE from PAUSED is not the canonical resume path. Resume needs its own current preview/proof and clears enforcement authorization. |
| /scenarios/11/branches/0/nodes/6 | Finish returned version2 after activation already returned version2; retain monotonically advancing CAS history. |
| /scenarios/11/branches/1/nodes/1 | Read v1 PAUSED followed independent cancel v2 CANCELLED; terminal state cannot revert in an ordinary read. |

Separate independent expire/revoke and unsent-cancel/UNKNOWN-reconcile branches are now structurally explicit. Bootstrap-to-owner and protection production remain explicit GAP nodes rather than fabricated successful continuations. Exact preview TTL/signature envelope remains a current-source question, so concrete sample valid_until must be labeled synthetic server output rather than normative TTL selection.


Protected-positive review extension (same actively edited first graph): `/scenarios/1/branches/0/nodes/4` selected input.proof_id `X02_team_and_owner_step_up_proof` but security_references.proof_id `X02_team_and_owner_step5_proof`; input.approval_id and security approval_ids also differed, and trusted_security_prestate contained only the latter proof, no concrete approval. Its scope.action_id was literal `x`, expiry20:15 exceeded issued20:01:15 plus120s. These are semantic admission defects even when optional schema selectors validate. The author was asked to bind actual request selectors to exact actor/action/audience/scope/intent/expectedversion/epochs, provide fresh distinct proof per protected intent, concrete independent approvals/JIT where required, and enforce one proof consumption per semantic mutation. No success expectation is accepted solely on schema shape or prose “authenticated fixture”.


## Stable current graph resolution review

Re-read exact stable graph SHA256 `8b8dd028d0536fdb69d9eb65765caead620ca76d812f87d6f80ec3b5bddc101d`, 1148178 bytes, source-pinned S3 07595d0 and S4 4d1c1d2. `CURRENT_X_CONTINUITY_REVIEW.json` records independently checked finite predicates, counts and limitations: 98 public-command nodes, 5 explicit GAP nodes, 1 expected-error node, 17 unique protected proof IDs. Listed before/after identity/version/state/epoch joins, protected selector/prestate existence, proof command/scope/version/actor/audience/epoch/freshness, independent approval intent, exact receipt binding/time, external operation identity and BOUND XOR have zero observed mismatches. This statement applies only to those listed predicates on these exact bytes; it is not full semantic certification, signature verification or runtime acceptance.

The first-review defects above are corrected on these bytes: independent lifecycle alternatives stay separate; rotation epoch and distinct Operations continue consistently; profile field update precedes publication; analytics interval is ordered; proof/approval references now select exact concrete fresh rows; proof is consumed once per intent; receipts bind actual command/intent/digest/aggregate/version/time. X12 preserves the fourteen-calendar-day schedule, reads fresh ACTIVATE preview for DRAFTv1 and distinct RESUME preview for PAUSEDv3, then advances RUNNINGv4. It stops at an explicit member-checkpoint GAP. Finish is an independent pre-existing terminal-cohort snapshot with pending0, completed1, rather than a fabricated continuation through missing jobs. Sample preview valid_until remains a synthetic server response, not an invented normative TTL.

Five source-dependent gaps remain plainly visible: bootstrap-to-standard owner activation, protection public producer path, exact restore sealed-store quorum, correction projection/job/cache/restore completion, and migration member/checkpoint completion. The external Operation schema lacking mutation_receipt_id requested by S4 is an explicit cross-layer finding, not silently solved by fixture data. Documentary shape checks and these finite continuity checks do not establish complete X01…12 implementation or independent PASS. Runtime remains NOT_RUN and implementation level NONE.


### New source cut after the stable 98-node review

S3 766a681 and S4 55465ba add concrete FIRST_OWNER activation and reachable raw WebAuthn ceremony. The preceding 98-public-node/17-proof finite verdict applies only to graph hash8b8dd028 and its older 07595d0/4d1c1d2 sources. It does not automatically cover newly authored X01 ceremony/activation nodes. They require a new exact-byte review when the examples author publishes them. Chief b3f1d53 AUTH-02 additionally requires an invited zero-factor X02 path; current S3 lacks INVITED_FIRST_FACTOR permit/branch/store/producer. Existing-factor X02 fixtures remain conditional independent contexts and cannot stand in for zero-factor Admin/owner-transfer acceptance. Missing canonical DTO is a GAP, not a guessed invitation-backed permit request.


### Affected new X01/X02 graph first-review ledger · 7ac/554 active edit

The author is updating graph source to S3 7acb11f/S4 55465ba; no stable-byte verdict yet. Concrete findings sent directly: X01 permit20:06:09 versus enrollment20:06:12 raised a REVIEW_QUESTION under S4 §12 “Every child expiry is capped by upstream receipt/admission expiry”; chief alone does not require enrollment expiry≤already-consumed permit, and S3 defines enrollment expiry from challenge with no exact cap formula. Clarify independent300s lifecycle versus upstream cap before treating this as a defect; evaluate generic action/target/digest did not bind the later FIRST_OWNER intent. New X02 invite source used issuer_grant_id=x and capabilities=[]; transfer source used source_owner_id/approval_id=x and generic intent despite concrete initiating proof/approval. Source issuer and addressed recipient reused one session ID despite different actors. These shape-seeded values must be replaced with exact source authority/approval/recipient-session provenance, plus current source revoke/version/epoch and no-early-role checks. A clean schema result alone does not resolve them. The separate guided BYOB custody GAP is explicit and conditional existing-receipt fixtures do not prove token intake reachability.

Expiry authority clarification: S3 TX-R1-01 rejects an expired permit at enrollment START; completion validates enrollment/challenge and current applicable source/revocation. Consumed one-use admission is not automatically a renewable permission. Therefore the three-second date comparison is not a standalone defect or proof of denied completion. S4 explicit child-cap wording needs exact scope/formula reconciliation; no stronger primary requirement is invented here.


## Final affected review for the current publication cut · CHANGES_REQUIRED

Final frozen graph SHA256 `b103a1a397be48c33dbcd4589aed7a417078956d4cf0d4cf894da7409fd64838`, 1573428 bytes, exact mixed sources S3 7acb11f and S4 6d2d6ad. This supersedes the pending first-review observations only for corrected affected nodes; the earlier98-node verdict remains historical to its own hash. CURRENT_X_AUTH_REVIEW_7acb11f.json records41 finite affected predicates with0 observed mismatches. No unchanged whole-package recertification is implied.

X01 now binds returned browser options to decoded synthetic clientData challenge/origin, evaluate target/version/digest to the proof returned by establish and consumed by FIRST_OWNER activation. Atomic postrows bind the verified nominee to Tenant owner, ACTIVE grantv1, tenantv2, promoted STANDARD/TENANT sessionv2/epoch2 and matching commit times; subsequent authorized tenant read uses epoch2. Conditional existing-custody-receipt component remains separate from the guided intake GAP. S4 now defines the secure private intake/storage/port contract, while exact S3 Registry/descriptor/record/write-port integration remains pending.

Both X02 zero-factor sources now have concrete issuer/parent/delegation/approval provenance, separate recipient session, actual INVITED_FIRST_FACTOR permit selectors, immutable exclusive enrollment source, browser ceremony, fresh proof and separately guarded acceptance. No tenant role is granted at permit/enrollment/factor steps. Wrong audience/tenant/recipient, missing approval, stale issuer epoch, expired/revoked parent or permit, consume race, restart and revoke before/after legitimate factor creation have explicit documentary expected controls. The source permit approval-expiry cap mismatch remains visible; these positive fixtures choose approvals lasting beyond permit, without declaring the normative shorter-approval gap resolved.

X09 zero-budget witness uses EXECUTE, selected rootdepth4/intents8/events32, zero action/event reservations and ten existing10000 compute holds exhausting root100000. Expected new STOPPED has cost0, no new reservation/CPU/charge/plan/outbox. The proposed reservation-free EvaluationCommit is explicitly schema-invalid and marks missing public terminal mapping; no fictitious reservation is allocated. A separate GAP preserves literal precharge measured/min assignment inconsistency.

This completes the independent documentary review of the current cut with CHANGES_REQUIRED. Artifact activation interface, guided custody registration, invited approval-expiry cap, E1 terminal mapping/precharge and other explicitly retained source gaps prevent overall READY. All runtime/live remains NOT_RUN, implementation level NONE, independent PASS absent. Subsequent upstream fixes require a separate targeted source cut; this review does not wait for them or retroactively certify them.
