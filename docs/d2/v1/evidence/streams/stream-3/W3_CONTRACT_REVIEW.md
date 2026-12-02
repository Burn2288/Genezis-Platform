# W3 · Contract/UX сверка Stream 3

Предметы — UX `4854aac8928db27c28f319b52611407a65bb47fd`, candidate `9dc96ccdf3ce7e74eb894c0a18357edf6d889461`, исходный S3 `f771fb40b98c79b986659e4ef2fff26c29bc6081`. Проверены все 49 строк UX_ACTIONS.csv. Canonical DTO — schemas/ и COMMAND_CATALOG.json; aliases только документальные, сервер не диспетчеризует второе имя.

| Finding / priority | Ответ и точная правка |
| --- | --- |
| W3-S3-C01 / P1 | Resolved. Home вход теперь community_id, результат явно содержит rules_version/onboarding/grant/observation/observed_at/actions. Без проверенного контекста персональные поля не раскрываются. |
| W3-S3-C02 / P1 | Resolved. Project create получает name и возвращает созданный объект. Он не принимает project_id/custody_ref и не выдаёт права бота. Stage использует bot_id/secret_receipt_id/resource_id. Activate/rotate/transfer/disconnect имеют отдельные требования. Добавлен CR-01.binding.read.v1 для прав/guard readiness. |
| W3-S3-C03 / P1 | Resolved. Добавлены 7 Support операций, ticket.read возвращает карточку, сообщения отдельной страницей. Исправлены create/assign/reply/close/reopen/list. Resolve согласует локальные версии меры и решения, внешний outcome отдельный. |
| W3-S3-C04 / P2 | Resolved. Введено 11 разрешимых aliases вместо дублирования операций. Ни один alias не даёт расширенных прав. Таблица ниже перечисляет канонический request/result. |
| W3-S3-C05 / P1 | Resolved. source.submit явно требует rules_version и accepted_rules=true; draft.save допускает отсутствие ответа для очистки выбора, сохраняет accepted_rules. Generic UX answers не authority и не открытая map. |
| W3-S3-C06 / P2 | Resolved. P-R1-02 handle ASCII 3–24 с буквой в начале; OTHER note ≤120 scalars. Unpaired surrogate отклоняется до схемы. Конкретные значения PROPOSED, source candidate закреплён выше. |
| W3-S3-C07 / P1 | Resolved. Stepup evaluate/establish возвращают proof_status/approval_status/next_action. Evaluate принимает action_id,target_id,intent_hash; establish challenge_id,factor_receipt_id. Client intent/challenge не выдаёт proof самостоятельно. |

## Полная адресная карта

В таблице перечислены поля input и result. request_id/scope и mutation idempotency_key/expected_version находятся в общем конверте. communityRef→community_id, body остаётся body, expectedVersion→expected_version. Произвольные поля из широких UX-строк отклоняются additionalProperties=false. Required/optional/nullable следует читать по точной схеме, а не по объединённой строке UX.

| UX operation | Canonical child | Canonical input fields | Canonical result fields |
| --- | --- | --- | --- |
| CR-03.home.read.v1 | CR-03.home.read.v1 | community_id | community_id, name, description, rules_version, onboarding, grant, observation, observed_at, actions |
| CR-01.project.create.v1 | CR-01.project.create.v1 | name | id, version, state |
| CR-01.binding.stage.v1 | CR-01.binding.stage.v1 | bot_id, secret_receipt_id, resource_id | binding_id, version, state, operation_id |
| CR-01.binding.activate.v1 | CR-01.binding.activate.v1 | binding_id, verification_id | binding_id, version, state, operation_id |
| CR-01.binding.rotate.v1 | CR-01.binding.rotate.v1 | binding_id, secret_receipt_id | binding_id, version, state, operation_id |
| CR-01.binding.transfer.v1 | CR-01.binding.transfer.v1 | binding_id, target_tenant_id | binding_id, version, state, operation_id |
| CR-01.binding.disconnect.v1 | CR-01.binding.disconnect.v1 | binding_id | binding_id, version, state, operation_id |
| CR-12.invite.create.v1 | CR-12.capability.invite.v1 | recipient_selector, capability, resource_id | id, version, state |
| CR-12.invite.accept.v1 | CR-12.capability.accept.v1 | invitation_id | id, version, state |
| CR-12.grant.revoke.v1 | CR-12.capability.revoke.v1 | capability_grant_id, reason | id, version, state |
| CR-07.request.decide.v1 | CR-07.request.decide.v1 | request_id, decision, reason | request_id, version, decision, operation_id |
| CR-06.access.request.v1 | CR-06.access.request.v1 | resource_id, kind | id, version, state |
| CR-08.access.revoke.v1 | CR-08.grant.revoke.v1 | grant_id, resource_id, subject_selector, reason | grant_id, version, state, operation_id |
| CR-09.policy.preview.v1 | CR-09.rule.preview.v1 | rule_id, rule_version, sample_event_ids | rule_id, version, state, evaluation |
| CR-09.policy.publish.v1 | CR-09.rule.publish.v1 | rule_id, rule_version | rule_id, version, state, evaluation |
| CR-09.policy.rollback.v1 | CR-09.rule.rollback.v1 | rule_id, rule_version | rule_id, version, state, evaluation |
| CR-18.rule.evaluate.v1 | CR-18.rule.evaluate.v1 | rule_id, rule_version, event_id, causal_root_id, mode | evaluation_id, state, planned_action_count, reason |
| CR-15.profile.create.v1 | CR-15.profile.create.v1 |  | profile_id, version, state, fields |
| CR-15.profile.read.v1 | CR-15.profile.read.v1 |  | profile_id, version, state, fields |
| CR-15.profile.update.v1 | CR-15.profile.update.v1 | fields | profile_id, version, state, fields |
| CR-15.profile.publish.v1 | CR-15.profile.publish.v1 | fields, audience | profile_id, version, state, fields |
| CR-15.profile.unpublish.v1 | CR-15.profile.unpublish.v1 |  | profile_id, version, state, fields |
| CR-15.profile.delete.v1 | CR-15.profile.delete.v1 |  | profile_id, version, state, fields |
| CR-16.handle.availability.v1 | CR-16.handle.availability.v1 | handle | availability, reservation_generation |
| CR-16.handle.claim.v1 | CR-16.handle.claim.v1 | handle | availability, reservation_generation |
| CR-16.handle.release.v1 | CR-16.handle.release.v1 | handle, generation | availability, reservation_generation |
| CR-14.stepup.evaluate.v1 | CR-14.assurance.evaluate.v1 | action_id, target_id, intent_hash | reference_id, state, expires_at, proof_status, approval_status, next_action |
| CR-14.stepup.establish.v1 | CR-14.assurance.establish.v1 | challenge_id, factor_receipt_id | reference_id, state, expires_at, proof_status, approval_status, next_action |
| CR-10.operation.read.v1 | CR-10.operation.read.v1 | operation_id | operation_id, state, reason_code, observed_at |
| CR-04.onboarding.start.v1 | CR-04.onboarding.start.v1 | community_id | submission_id, form_version, version, state, next_action |
| CR-04.onboarding.resume.v1 | CR-04.onboarding.resume.v1 | community_id | submission_id, form_version, version, state, next_action |
| CR-05.source.submit.v1 | CR-05.source.submit.v1 | submission_id, form_version, answer, rules_version, accepted_rules | submission_id, version, state |
| CR-13.submission.correct.v1 | CR-13.submission.correct.v1 | submission_id, answer | submission_id, version, state |
| CR-13.submission.delete.v1 | CR-13.submission.delete.v1 | submission_id | submission_id, version, state |
| CR-11.ticket.create.v1 | CR-11.ticket.create.v1 | community_id, kind, body, restriction_id, topic_resource_id | ticket_id, version, state |
| CR-11.ticket.reply.v1 | CR-11.ticket.reply.v1 | ticket_id, body | ticket_id, message_id, version, state |
| CR-11.ticket.assign.v1 | CR-11.ticket.assign.v1 | ticket_id, assignee_id, reason_code | ticket_id, version, state |
| CR-11.ticket.close.v1 | CR-11.ticket.close.v1 | ticket_id | ticket_id, version, state |
| CR-11.ticket.reopen.v1 | CR-11.ticket.reopen.v1 | ticket_id, body | ticket_id, version, state |
| CR-04.onboarding.save_draft.v1 | CR-04.onboarding.draft.save.v1 | submission_id, form_version, answer, accepted_rules | submission_id, version, state |
| CR-11.ticket.escalate.v1 | CR-11.ticket.escalate.v1 | ticket_id, target_queue_id, reason_code | ticket_id, version, state |
| CR-11.ticket.get.v1 | CR-11.ticket.read.v1 | ticket_id | ticket_id, display_ref, version, kind, state, created_at, updated_at, allowed_actions, participant_outcome, operation_id |
| CR-11.ticket.get_availability.v1 | CR-11.ticket.get_availability.v1 | community_id | policy_version, time_zone, window_state, next_window_start |
| CR-11.ticket.link_diagnostic.v1 | CR-11.ticket.link_diagnostic.v1 | ticket_id, operation_id | ticket_id, version, link_id |
| CR-11.ticket.list.v1 | CR-11.ticket.list.v1 | view, community_id, state_filter, kind, assignee_id, page | items, next_cursor |
| CR-11.ticket.list_assignees.v1 | CR-11.ticket.list_assignees.v1 | ticket_id, page | items, next_cursor |
| CR-11.ticket.list_messages.v1 | CR-11.ticket.list_messages.v1 | ticket_id, page | items, next_cursor |
| CR-11.ticket.resolve.v1 | CR-11.ticket.resolve.v1 | ticket_id, participant_reason, outcome, restriction_id, restriction_version, moderation_intent_id | ticket_id, version, state, operation_id |
| CR-11.ticket.start_review.v1 | CR-11.ticket.start_review.v1 | ticket_id | ticket_id, version, state |

## Редакционный ответ UX-владельцу

Все широкие объединённые request_fields/result_fields в UX_ACTIONS необходимо заменить точной строкой выше. В частности Profile create/read/unpublish/delete не принимают client profile_id или fields/audience; server owner берётся из сессии. Publish требует fields/audience; update только fields. Handle использует handle, release дополнительно generation, normalize version задаёт серверная схема v1. Revoke access требует конкретный grant_id/resource_id/subject_selector/reason. Rule operations используют rule_id/rule_version, evaluator дополнительно event_id/causal_root_id/mode и доступен только доверенному системному ingress. UI preview использует CR-09.rule.preview.v1.

UI binding readiness читает CR-01.binding.read.v1 после успешной мутации, не ожидает одинаковый rights payload от create/rotate/transfer. source submit использует answer{choice_id,other_text?}, frozen form/rules versions и accepted_rules. Строгое transport поле ожидаемой версии одно в конверте.

Состояния Support IN_REVIEW/RESOLVED и новые events/поля переданы владельцам state/data для синхронизации. Подтверждение UX-редактора ожидается, это переданная точная редакция. Product owner не принимал PROPOSED числа. Runtime semantic vectors NOT_RUN. Дочерних задач этого редакционного прохода нет.
