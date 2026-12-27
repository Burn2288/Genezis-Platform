"""Run from apps/mini-app against dist. All requests stay in Chromium fixtures.

R41_S4=1 R4_WIDTH=390 R4_OUT=/tmp/r41-s4 python e2e/r4_s4.py
"""
import os
from datetime import datetime, timezone
from pathlib import Path
from time import time
from shutil import which
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright

OUT = Path(os.environ.get("R4_OUT", "/tmp/r4-s4"))
OUT.mkdir(parents=True, exist_ok=True)
FOCUSED = os.environ.get("R41_S4") == "1"
WIDTH = int(os.environ.get("R4_WIDTH", "390"))
BASE = "https://local.invalid/app/"
tenant, club = "ft-project-book", "book"
now = "2026-01-02T12:00:00Z"
actor = "staff"
scope = dict(tenant_id=tenant, community_id=club)
ticket = dict(**scope, ticket_id="question", subject_title="Доступ к встречам", kind="GENERAL",
              body="Как присоединиться к следующей встрече клуба?", state="ASSIGNED", version=1,
              messages=[], author_subject_id="Читатель", assignee_id=actor, created_at=now,
              updated_at=now, can_reply=True, can_note=True, can_close=True)
row = dict(**scope, request_id="join", resource_id="hall", subject_id="reader", applicant_label="Читатель",
           kind="JOIN", version=1, created_at=now, updated_at=now, telegram_observation="UNKNOWN",
           state="PENDING", allowed_actions=["CR-07.request.decide.v1"], onboarding_state="SUBMITTED",
           source_summary="От друзей", history=[])
mine = dict(ticket, ticket_id="mine", author_subject_id=actor, subject_title="Расписание встреч", state="OPEN")
appeal = dict(ticket, ticket_id="appeal", subject_title="Проверка ограничения", kind="APPEAL",
              can_review=True, can_reply=False, can_note=False, can_close=False, restriction_id="limit",
              review_basis=dict(restriction_id="limit", kind="Ограничение", resource_id="Встречи", reason_code="Повтор"))
ticket.update(escalation_target="ESCALATED", diagnostic_operations=["check"],
              linked_diagnostics=[dict(operation_id="check", visibility="OP_REDACTED")])
choices = [dict(choice_id="friend", label="От друзей", kind="KNOWN"),
           dict(choice_id="other", label="Другое", kind="OTHER")]
hours_calls = []
drafts = []
interests = []
requests = []
answer = dict(state="SUBMITTED", submission_id="submission", version=2, form_id="form", form_version=1,
              rules_version=1, answer=dict(choice_id="friend", other_text=None),
              source_controls=dict(version=2, choices=choices, history=[], can_correct=True, can_delete=True),
              join_status=dict(state="PENDING", reason=None, operation=None, observation="UNKNOWN"))
texts = dict(ru=["Книжный клуб", "Добро пожаловать", "Как вы нас нашли?", "Уважайте друг друга."],
             en=["Book club", "Welcome", "How did you find us?", "Be kind."])


def serve(route):
    req = route.request
    path = urlparse(req.url).path
    if not req.url.startswith("https://local.invalid/"):
        return route.abort()
    if path.startswith("/app/assets/"):
        return route.fulfill(path="dist/" + path[5:])
    if path.startswith("/app/vendor"):
        return route.fulfill(body="", content_type="application/javascript")
    if path.startswith("/app/"):
        return route.fulfill(path="dist/index.html")
    if path == "/v2/runtime":
        return route.fulfill(json=dict(environment="pilot", ft_operator_profile=True,
                                       capabilities=dict(synthetic_personas=False)))
    q = req.post_data_json or {}
    data = q.get("input", {})

    def ok(**result):
        return route.fulfill(json=dict(request_id=q.get("request_id", "fixture"), result=result, correlation_id="fixture"))

    project = dict(project_id=tenant, community_id=club, name="Читатели", state="ACTIVE", version=1)
    if "session.read" in path:
        return ok(subject_id=actor, session_id="session", role="member", purpose="STANDARD",
                  version=1, capability_version=1)
    if "FT.platform.admin" in path:
        return ok(subject_id=actor, global_owner=False, rights=[], spaces=[dict(kind="personal")])
    if "FT.projects" in path and q.get("op") == "known_participants":
        return ok(**scope, observations=[], membership_checks=[dict(request_id="join", version=row["version"],
                  checked=dict(status="PRESENT", checked_at=int(time())))])
    if "FT.projects" in path and role == "MEMBER":
        return ok(version=0, selected_project_id=None, projects=[])
    if "FT.projects" in path and q.get("op") == "list":
        return ok(version=1, selected_project_id=tenant, projects=[dict(
            **project, description="Читаем вместе", step="resource", resource_id=None, binding_id=None,
            links_stale=False, connection_assurance="DEVICE_ED25519_V1", authority_version=1, project_session_linked=True)])
    if "home.context" in path:
        return ok(subject_id=actor, active_project_id=tenant, active_community_id=club,
                  projects=[dict(**project, presentation_role=role, default_locale="ru")])
    if "home.read" in path:
        rights = ["space.list", "access.self", "portal.support.self", "portal.support.read"]
        if role == "MEMBER" and scenario == application:
            rights = []
        if role == "OWNER":
            rights += ["entry.manage", "moderation.read", "moderation.restrict", "access.read", "request.decide", "CR-04.form.versions.list.v1", "CR-04.form.publish.v1",
                       "portal.support.team", "portal.read"]
        return ok(community_id=club, name="Читатели", description="Читаем вместе", publication_state="PUBLISHED",
                  rules_version=1, rules=dict(form_id="form", rules_text="\n\n".join(texts["ru"]),
                  rules_version=1, locale="ru", locale_fallback=False), actions=["RESUME"], onboarding=answer,
                  grant=dict(state="GRANTED" if scenario == invitation else "NONE"), observation="UNKNOWN",
                  own_restrictions=dict(tenant_id=tenant, community_id=club, subject_id=actor, checked_at=int(time()),
                    items=[dict(resource="Встречи", until=None, join_blocked=False, messages_blocked=True, media_blocked=False)]),
                  permitted_actions=[dict(command_id=k, resource_id=None) for k in rights])
    if "resource.read" in path:
        group = dict(resource_id="hall", community_id=club, name="Встречи", kind="GROUP",
                     resource_type="GROUP", role="PRIMARY", state="VERIFIED", provider_chat_id=None,
                     can_invite_users=True, is_administrator=True, evidence_id="fixture", reason_code=None,
                     observed_at=None, guard_capability="UNKNOWN", guard_assignment="UNASSIGNED", version=3)
        return ok(**group) if data else ok(items=[group], next_cursor=None)
    if "entry.projection" in path:
        ids = dict(**scope, resource_id="hall")
        return ok(view="ADMIN", resource=dict(**ids, resource_kind="SUPERGROUP", linked_discussion_resource_id=None,
                  can_invite_users=True, can_restrict_members=False, bot_is_admin=True, guard_capable="UNKNOWN",
                  guard_assigned="FALSE", guard_bot_id=None, guard_last_verified_at=None, degraded=False),
                  metadata=dict(**ids, as_of=now, external_effects_enabled=False),
                  policy=None if scenario == entry else dict(community_id=club, state="PUBLISHED",
                  policy_revision=2, mode="STRICT"), permitted_actions=["entry.manage"],
                  telegram_observation=dict(member_presence="UNKNOWN", channel_read_observed=False,
                  discussion_member_observed="UNKNOWN", observed_at=None), recent_episodes=[], guard_query=None,
                  local_decision=None, restrictions=[], operations=[], reminders=dict(items=[], active_reminders=[],
                  suppression_gate=dict(suppressed_now=False)))
    if "onboarding.resume" in path:
        return ok(**answer)
    if "form.read" in path:
        return ok(form_id="form", version=1, rules_text="\n\n".join(texts["ru"]), choices=choices)
    if "CR-13.submission." in path:
        deleting = "delete" in path
        assert q["expected_version"] == answer["version"] and data["submission_id"] == "submission"
        version = answer["version"] + 1
        controls = answer["source_controls"]
        controls.update(version=version, can_correct=not deleting, can_delete=not deleting)
        controls["history"].insert(0, dict(action="DELETE" if deleting else "CORRECT", version=version, at=now))
        answer.update(answer=data.get("answer"), version=version)
        if deleting:
            answer.update(state="DELETION_PENDING", deletion_state="DELETION_PENDING")
        return ok(submission_id="submission", correction_id="fixture", version=version,
                  state="DELETION_PENDING" if deleting else "CORRECTED")
    if "FT.connection" in path:
        if q["op"] == "confirm":
            return ok(challenge_id="challenge", enrolling=True, expires_at=4070908800)
        return ok(proof_id="fixture", expires_at=4070908800)
    if "onboarding.projection" in path and scenario == archive:
        return ok(view="EDITOR", editor=dict(community_id=club, community_version=2,
                  active_form_id="form", active_draft_version=None, current_published_version=2, current_rules_version=2,
                  capabilities=dict(can_draft=True, can_preview=True, can_list_versions=True, can_publish=True)))
    if "onboarding.projection" in path:
        if data["view"] == "SELF":
            return ok(view="SELF", self=answer)
        return ok(view="EDITOR", editor=dict(community_id=club, community_version=1,
                  active_form_id="form" if drafts else None, active_draft_version=1 if drafts else None,
                  current_published_version=None, current_rules_version=None,
                  applications=dict(items=[dict(id="submission", submitted_at=now,
                  own=False, form_version=1)], card=None), capabilities=dict(can_draft=True, can_preview=True,
                  can_list_versions=True, can_publish=True)))
    if "form.draft.save" in path:
        assert len(data["choices"]) == 4 and data["choices"][2]["label_i18n"]["ru"] == "От друзей"
        drafts.append(data)
        return ok(form_id="form", version=1, write_mode="CREATE", state="DRAFT")
    if "form.versions.list" in path and scenario == archive:
        return ok(form_id="form", next_after_version=None,
                  versions=[dict(version=2, state="PUBLISHED", published_at=now),
                            dict(version=1, state="RETIRED", published_at=now)])
    if "form.versions.list" in path:
        return ok(form_id="form", next_after_version=None, versions=[dict(version=1, state="DRAFT", published_at=None)])
    if "form.preview" in path and scenario == archive:
        return ok(form_id="form", version=data["form_version"], locale="ru", locale_fallback=False,
                  choices=choices, rules_i18n={k:"\n\n".join(v) for k,v in texts.items()},
                  rules_text="\n\n".join(texts["ru"]))
    if "form.preview" in path:
        return ok(form_id="form", version=1, locale="ru", locale_fallback=False,
                  **{k: drafts[-1][k] for k in ("choices", "rules_i18n", "rules_text")})
    if "access.projection" in path:
        return ok(tenant_id=tenant, resource_id=data.get("resource_id"), view=data["view"],
                  state_filter=data.get("state_filter", "ALL"), items=[row], selected=row,
                  permitted_actions=["request.decide"], metadata=dict(observed_at=now))
    if "request.decide" in path:
        assert data["request_id"] == "join" and q["expected_version"] == 1 and row["version"] == 1
        row.update(version=2, state="DECLINED", allowed_actions=[])
        return ok(request_id="join", version=2, decision=data["decision"], operation_id="decision")
    if "ticket.get_availability" in path:
        hours_calls.append(True)
        if len(hours_calls) == 1:
            return route.fulfill(status=503, json={})
        return ok(community_id=club, available_now=False, schedule_label="Пн–Пт 09:00–18:00",
                  days=31, start="09:00", end="18:00", timezone="UTC+03:00",
                  response_sla_minutes=60, non_urgent_notice="", window_state="CLOSED")
    if "ticket.close" in path:
        assert data["ticket_id"] == ticket["ticket_id"]
        ticket.update(version=ticket["version"]+1, state="CLOSED", resolution_note=data["resolution_note"],
                      can_close=False, can_reply=False, can_note=False, escalation_target=None)
        return ok(ticket=ticket, state_version=3)
    if "portal.projection" in path and data.get("community_id") == club:
        return ok(**scope, project_queue_available=True, permitted_actions=["portal.support.self","portal.support.read","portal.support.team","portal.support.schedule"],
                  subject_id=actor, diagnostic_refs=[], redacted_diagnostics=[], state_version=1,
                  tickets=[mine], appealable_restrictions=[dict(**scope, subject_id=actor,
                  status="ACTIVE", restriction_id="own", created_at=now, resource_id="Встречи", kind="Сообщения")], op_cases=[], jit_grants=[])
    if "ticket.reply" in path:
        assert data["visibility"] == "PUBLIC" and data["ticket_id"] == ticket["ticket_id"]
        assert data["body"].startswith("Выберите встречу")
        ticket["version"] += 1
        ticket["messages"].append(dict(message_id="m", body=data["body"], author_subject_id=actor,
                                       visibility=data["visibility"], created_at=now))
        return ok(ticket=ticket, message_id="m", state_version=2)
    if "moderation.effective.read" in path:
        assert data["subject_id"] == "reader" and data["resource_id"] == q["scope"]["resource_id"]
        return ok(**data, effective_state="RESTRICTED" if data["resource_id"] == "hall" else "UNRESTRICTED")
    if "spaces.projection" in path:
        item = dict(tenant_id=tenant, community_id=club, resource_id="hall", name="Встречи", description="Обсуждаем книгу месяца",
                    kind="PRIVATE_CHAT", acl_scope="RESOURCE", navigation_only=False, interest_tags=[],
                    starter_included=False, starter_default=False, matched_interests=[], recommended=False,
                    grant_state="PENDING" if requests else "NONE", external_state="UNKNOWN",
                    effective_grant_state=None, effective_grant_id=None, observation_state="UNKNOWN",
                    eligible_for_request=not requests)
        if scenario == invitation:
            item.update(grant_state="GRANTED", effective_grant_state="GRANTED", effective_grant_id="g",
                        observation_state="PRESENT", eligible_for_request=False, acl_scope="TELEGRAM_PRIVATE")
            grant = dict(tenant_id=tenant, community_id=club, grant_id="g", subject_id=actor,
                         resource_id="hall", state="GRANTED")
            return ok(tenant_id=tenant, community_id=club, target_subject_id=actor, spaces=[item],
                      grants=[grant], has_blocking_sanction=False, permitted_actions=["space.list"])
        if scenario == admin_spaces:
            item.update(kind="APP_SECTION", acl_scope="APP_ACL")
            return ok(**scope, community_version=2, target_subject_id=actor, spaces=[item], policies=[],
                      selected_interests=[], pending_access_requests=[], available_interest_tags=[], grants=[],
                      has_blocking_sanction=False, member_interests=dict(version=0), starter_policy=None,
                      active_assignments=[dict(grant_id="g", subject_id="reader", resource_id="hall", version=1)],
                      additional_reviews=[], permitted_actions=["space.list","grant.read","access.manage",
                      "community.initial_spaces.publish"])
        other = dict(item, resource_id="hall2", name="Библиотека", description="Книги клуба",
                     grant_state="GRANTED", eligible_for_request=False, observation_state="PRESENT")
        target = data.get("subject_id", actor)
        observed = datetime.now(timezone.utc).isoformat(timespec="seconds")
        if scenario == participants:
            item.update(grant_state="GRANTED", eligible_for_request=False, observation_state="ABSENT")
            spaces_for_subject = [item]
            granted = item
        else:
            spaces_for_subject = [item, other]
            granted = other
        granted.update(effective_grant_id="g", effective_grant_state="GRANTED", acl_scope="TELEGRAM_PRIVATE")
        grant = dict(tenant_id=tenant, community_id=club, resource_id=granted["resource_id"], grant_id="g",
                     subject_id=target, state="GRANTED", observation_state=granted["observation_state"], observed_at=observed)
        return ok(tenant_id=tenant, community_id=club, target_subject_id=target,
                  starter_policy=None, policies=[], selected_interests=interests,
                  member_interests=dict(version=len(interests), interest_tags=interests),
                  available_interest_tags=["guides", "discussion"], spaces=spaces_for_subject, grants=[grant],
                  pending_access_requests=requests, pinned_starter=None, pinned_admission=None,
                  has_blocking_sanction=False, onboarding_submission=None,
                  permitted_actions=["space.list","access.self","spaces.interest.save"])
    if "spaces.interest" in path:
        assert data["interest_tags"] == ["guides"] and q["expected_version"] == 0
        interests[:] = data["interest_tags"]
        return ok(tenant_id=tenant, community_id=club, subject_id=actor, version=1, interest_tags=interests,
                  recommended_space_ids=[], recommended_topics=[], commit_receipt_id="fixture")
    if "access.request" in path:
        assert data == dict(resource_id="hall", kind="ADDITIONAL")
        requests.append(dict(**data, request_id="request", state="PENDING", version=1))
        return ok(id="request", version=1, state="PENDING")
    if "ticket.list" in path:
        return ok(**scope, view="QUEUE", tickets=[ticket, appeal], assignees=[actor, "Дежурный"])
    if "list" in path:
        return ok(items=[], next_cursor=None)
    return route.fulfill(status=403, json={})


def focus_last_line(field):
    # Check the real editable surface at the caret, not the stitched full-page PNG.
    field.focus()
    field.press("Control+End")
    field.evaluate("""el => {
        el.scrollTop = el.scrollHeight;
        el.scrollIntoView({block:'center', behavior:'instant'});
    }""")
    expect(field).to_be_focused()
    page.wait_for_function("""el => {
        const r = el.getBoundingClientRect();
        const last = r.bottom - parseFloat(getComputedStyle(el).paddingBottom) - 5;
        return el.scrollHeight - el.clientHeight - el.scrollTop <= 1 &&
            document.elementFromPoint(r.x + r.width / 2, last) === el;
    }""", arg=field.element_handle(), timeout=3000)


def shot(n):
    page.evaluate("document.fonts.ready")
    page.evaluate("() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)))")
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth"), n
    name = f"{n:03d}" if isinstance(n, int) else n
    for full in (False, True):
        page.screenshot(path=OUT / f"{name}{'-full' if full else ''}.png", full_page=full, animations="disabled")
    print(n, flush=True)


def button(name):
    return page.get_by_role("button", name=name, exact=True)


def forms():
    page.goto(BASE + "forms")
    button("Создать анкету").wait_for()
    shot(161)
    button("Создать анкету").click()
    expect(test("form-editor-heading-ru")).to_be_visible()
    shot(162)
    for language in ("ru", "en"):
        button("Русский" if language == "ru" else "English").click()
        for field, value in zip(("heading","intro","question","rules"), texts[language]):
            test(f"form-editor-{field}-{language}").fill(value)
    test("form-editor-question-en").focus()
    shot(149)
    button("Ответы").click()
    test("form-editor-add-choice").click()
    test("choice-edit-3").click()
    test("form-editor-choice-ru-3").fill("От друзей")
    expect(test("choice-edit-3")).to_contain_text("EN")
    test("form-editor-choice-en-3").fill("Friends")
    test("form-editor-choice-up-3").click()
    expect(test("form-editor-choice-ru-2")).to_have_value("От друзей")
    shot("163-edit")
    button("Готово").click()
    test("choice-edit-0").evaluate("e=>e.scrollIntoView({block:'center'})")
    shot(163)
    button("Просмотр · Русский").click()
    trial = test("s4-trial")
    trial.locator("[type=radio]").first.check()
    trial.locator("[type=checkbox]").check()
    trial.scroll_into_view_if_needed()
    shot(164)
    button("Просмотр · Русский").click()
    test("form-editor-save-btn").click()
    expect(test("form-editor-save-success")).to_be_visible()
    button("Версии и публикация").click()
    expect(test("form-preview-btn-v1")).to_be_visible()
    shot(167)
    test("form-preview-btn-v1").click()
    expect(test("form-preview-dialog")).to_contain_text("Книжный клуб")
    shot(165)
    page.keyboard.press("Escape")
    test("form-publish-stepup-start-btn").click()
    button("Привязать устройство и подтвердить").wait_for()
    shot(168)
    button("Привязать устройство и подтвердить").click()
    expect(test("form-publish-confirm-btn")).to_be_enabled()
    button("Анкета").click()
    button("Русский").click()
    test("form-editor-heading-ru").fill("Читатели")
    test("form-config-refresh-btn").click()
    test("form-discard").wait_for()
    shot(166)
    button("Продолжить редактирование").click()


def archive():
    page.goto(BASE + "forms")
    button("Версии и публикация").click()
    page.get_by_label("Только архивные версии").check()
    expect(test("form-version-state-v1")).to_contain_text("В архиве")
    shot(169)


def queue():
    page.goto(BASE + "queue")
    expect(test("queue-item-join")).to_be_visible()
    shot(175)
    page.locator("summary").filter(has_text="Фильтры").first.click()
    button("Ручное рассмотрение").click()
    test("queue-item-join").wait_for()
    shot(176)
    test("queue-open-join").click()
    expect(test("queue-detail-card")).to_be_visible()
    shot(177)
    test("queue-approve-open").click()
    expect(test("queue-approve-dialog")).to_be_visible()
    shot(178)
    page.keyboard.press("Escape")
    test("queue-decline-open").click()
    test("queue-decline-reason").fill("Уточните ответ в анкете")
    shot(179)
    test("queue-decline-confirm").click()
    expect(test("queue-decline-dialog")).to_have_count(0)
    page.locator("[data-r4-back]:visible").last.click()
    expect(test("queue-item-join")).to_have_count(0)
    test("queue-reset-filters-btn").click()
    expect(test("queue-item-join")).to_be_visible()
    assert row["version"] == 2


def support():
    page.goto(BASE + "support")
    test("ticket-row-mine").wait_for()
    expect(page.get_by_label("Ваш ответ", exact=True)).not_to_be_visible()
    shot("195-list")
    test("ticket-row-mine").click()
    personal = page.locator('[data-r4-level="personal-ticket"]')
    expect(personal).to_be_visible()
    expect(test("ticket-row-mine")).not_to_be_visible()
    for action in ("Новое обращение", "Обжаловать ограничение"):
        expect(button(action)).not_to_be_visible()
    reply = personal.locator("textarea")
    reply.fill("Спасибо за расписание.\nПодскажите, когда откроется запись?")
    focus_last_line(reply)
    shot(195)
    button("К списку обращений").click()
    test("ticket-row-mine").click()
    expect(reply).to_have_value("Спасибо за расписание.\nПодскажите, когда откроется запись?")
    button("К списку обращений").click()
    if FOCUSED:
        button("Очередь проекта").click()
        panel = test("project-queue")
        panel.locator("summary").filter(has_text="Доступ к встречам").click()
        public = panel.get_by_label("Ответ автору")
        note = panel.get_by_label("Внутренняя заметка")
        message = "Откройте раздел «Пространства».\nВыберите «Встречи».\nНажмите «Запросить доступ».\nПосле одобрения обновите страницу.\nЕсли вопрос останется, напишите нам."
        public.fill(message)
        focus_last_line(public)
        expect(panel.locator('[data-audience="author"]')).to_contain_text("Читатель")
        shot(202)
        button("Заметка").click()
        expect(public).to_have_count(0)
        note.fill("Проверить доступ к встречам.\nУточнить расписание.\nПроверить роль.\nСвязаться с организатором.\nЗаписать результат.")
        focus_last_line(note)
        expect(panel.locator('[data-audience="team"]')).to_contain_text("Только для команды")
        shot("202-note")
        button("Ответ").click()
        expect(public).to_have_value(message)
        expect(note).to_have_count(0)
        return
    button("Новое обращение").click()
    page.get_by_label("Тема", exact=True).fill("Читательский клуб")
    page.locator("textarea[rows='4']:visible").fill("Когда состоится следующий эфир?")
    shot(196)
    page.get_by_label("Что случилось?").select_option("COMPLAINT")
    page.get_by_label("Тема", exact=True).fill("Жалоба на спам")
    page.locator("textarea[rows='4']:visible").fill("В обсуждении появилась реклама.")
    shot(197)
    page.get_by_label("Что случилось?").select_option("APPEAL")
    page.get_by_label("Ваше ограничение").select_option("own")
    page.get_by_label("Тема", exact=True).fill("Проверка ограничения")
    page.locator("textarea[rows='4']:visible").fill("Прошу проверить ограничение на отправку сообщений.")
    shot(198)
    button("График").click()
    test("support-schedule-open").click()
    page.get_by_text("Не удалось получить график", exact=False).wait_for()
    shot(206)
    test("support-schedule-open").click()
    page.locator('select[name="zone"]').select_option("UTC+03:00")
    shot(207)
    button("Очередь проекта").click()
    panel = test("project-queue")
    item = panel.locator("summary").filter(has_text="Доступ к встречам")
    item.wait_for()
    shot(199)
    item.click()
    field = panel.get_by_label("Ответ автору")
    field.fill("Выберите встречу в разделе «Пространства».")
    shot(202)
    button("Заметка").click()
    panel.get_by_label("Внутренняя заметка").fill("Проверить доступ")
    shot("202-note")
    panel.get_by_role("button", name="Закрыть", exact=True).click()
    expect(panel.locator('[name="outcome"]')).to_be_visible()
    expect(field).to_have_count(0)
    shot("204-confirm")
    button("Ответ").click()
    expect(field).to_have_value("Выберите встречу в разделе «Пространства».")
    button("Ответить автору").click()
    expect(panel).to_contain_text("Ответ сохранён")
    button("Заметка").click()
    expect(panel.get_by_label("Внутренняя заметка")).to_have_value("Проверить доступ")
    active = panel.locator("details[open]").filter(has_text="Доступ к встречам")
    active.get_by_text("Ответственный сотрудник", exact=True).click()
    active.get_by_label("Выберите сотрудника").select_option("Дежурный")
    shot(200)
    active.get_by_text("Ответственный сотрудник", exact=True).click()
    active.get_by_text("Диагностика обращения", exact=True).click()
    active.get_by_text("Связанная операция", exact=False).scroll_into_view_if_needed()
    shot(201)
    active.get_by_text("Диагностика обращения", exact=True).click()
    active.get_by_text("Передать на вторую линию", exact=True).click()
    active.get_by_label("Очередь проекта для передачи").select_option("ESCALATED")
    active.get_by_label("Причина передачи").select_option("COMPLEX_PERMISSION_CHECK")
    shot(203)
    active.get_by_text("Передать на вторую линию", exact=True).click()
    active.get_by_role("button", name="Закрыть", exact=True).click()
    active.locator('[name="outcome"]').fill("Отправлена инструкция для входа.")
    page.once("dialog", lambda dialog: dialog.accept())
    button("Сохранить итог и закрыть").click()
    expect(panel).to_contain_text("Обращение закрыто")
    active.get_by_text("Итог · Отправлена", exact=False).scroll_into_view_if_needed()
    shot(204)
    panel.locator("summary").filter(has_text="Проверка ограничения").click()
    panel.get_by_label("Решение по апелляции").select_option("REDUCE")
    panel.get_by_label("Основание решения").fill("Срок ограничения пересмотрен")
    shot(205)
    button("Мои обращения").click()
    expect(panel).not_to_be_visible()
    expect(page.get_by_label("Тема", exact=True)).to_have_value("Проверка ограничения")


def community():
    page.goto(BASE + "community")
    button("Как видит участник").wait_for()
    shot(156)
    button("Как видит участник").click()
    expect(page.get_by_role("dialog")).to_contain_text("Уважайте друг друга.")
    shot(159)
    page.keyboard.press("Escape")
    button("Изменить название и описание").click()
    expect(page.get_by_label("Название сообщества")).to_be_visible()
    shot(158)
    button("К управлению").click()
    policy = test("community-entry")
    policy.locator("summary").click()
    expect(policy).to_contain_text("Строгий режим")
    policy.scroll_into_view_if_needed()
    shot(157)
    button("Открыть очередь").click()
    page.get_by_text("Анкета · v1", exact=False).first.wait_for()
    shot(174)


def application():
    answer.update(state="IN_PROGRESS")
    page.goto(BASE + "onboarding")
    button("Продолжить анкету").click()
    page.get_by_label("Другое", exact=True).check()
    page.get_by_label("Уточните ответ").fill("Книжная ярмарка")
    shot(150)
    answer.update(state="SUBMITTED")
    page.reload()
    page.get_by_text("Заявка на рассмотрении.", exact=True).wait_for()
    shot(171)
    answer["join_status"].update(state="APPROVED")
    button("Обновить статус").click()
    page.get_by_text("Заявка одобрена.", exact=True).wait_for()
    shot(172)
    answer["join_status"].update(state="DECLINED", reason="Уточните данные")
    button("Обновить статус").click()
    page.get_by_text("Причина · Уточните данные").wait_for()
    shot(173)
    page.get_by_text("Анкета и источник", exact=True).click()
    button("Исправить источник").click()
    page.get_by_label("Другое", exact=True).check()
    page.get_by_label("Уточните ответ").fill("Книжная ярмарка")
    shot(151)
    button("Сохранить исправление").click()
    expect(test("submitted-source")).to_contain_text("Другое")
    if not button("Удалить ответ").is_visible():
        page.get_by_text("Анкета и источник", exact=True).click()
    button("Удалить ответ").click()
    button("Подтвердить удаление").click()
    page.get_by_text("История корректировок", exact=False).click()
    expect(test("submitted-source")).to_have_count(0)
    shot(152)


def participants():
    row.update(state="APPROVED", submission_id="submission", allowed_actions=[], telegram_observation="ABSENT")
    page.goto(BASE + "participants")
    search = page.get_by_role("searchbox")
    search.fill("Читат")
    entry = page.get_by_role("button").filter(has_text="Читатель").last
    entry.wait_for()
    if not FOCUSED:
        shot(184)
    entry.click()
    button("К участникам").wait_for()
    limit = page.get_by_text("Ресурс № 1 · Встречи · Есть ограничения", exact=True)
    limit.wait_for()
    page.get_by_text("Состоит в группе", exact=False).first.wait_for()
    page.get_by_text("Ресурс № 1 · Отмечено отсутствие", exact=True).wait_for()
    limit.evaluate("el => el.scrollIntoView({block:'center', behavior:'instant'})")
    shot(186)
    if FOCUSED:
        return
    button("Интересы").click()
    page.get_by_text("Интересы не выбраны").wait_for()
    shot(185)
    button("Обращения").click()
    page.get_by_text("Нет доступных обращений").wait_for()
    button("История").click()
    page.get_by_text("История заявок").wait_for()
    shot("185-history")
    button("К участникам").click()
    expect(search).to_have_value("Читат")


def spaces():
    page.goto(BASE + "spaces")
    test("space-request-btn-hall").wait_for()
    if not FOCUSED:
        shot(187)
    library = test("space-card-hall2")
    library.locator("summary").click()
    expect(test("space-observation-state-hall2")).to_contain_text("Участие в Telegram подтверждено")
    expect(library.locator("time")).to_be_visible()
    library.evaluate("el => el.scrollIntoView({block:'center', behavior:'instant'})")
    shot(192)
    if FOCUSED:
        for suffix in (".png", "-full.png"):
            assert (OUT / ("186" + suffix)).read_bytes() != (OUT / ("192" + suffix)).read_bytes()
        return
    library.locator("summary").click()
    button("Изменить интересы").click()
    test("interest-tag-guides").click()
    button("К пространствам").click()
    button("Изменить интересы").click()
    expect(test("interest-tag-guides")).to_have_attribute("aria-pressed", "true")
    test("interests-save-btn").click()
    test("interests-save-feedback").wait_for()
    shot(189)
    button("К пространствам").click()
    test("space-request-btn-hall").click()
    test("space-cancel-btn-hall").wait_for()
    button("Мои запросы · 1").click()
    expect(test("space-card-hall2")).to_have_count(0)
    expect(test("space-cancel-btn-hall")).to_contain_text("Встречи")
    test("space-cancel-btn-hall").scroll_into_view_if_needed()
    shot(188)


def invitation():
    page.goto(BASE + f"community?project_id={tenant}&community_id={club}")
    button("Открыть группу · Встречи").wait_for()
    shot(154)
    button("Открыть группу · Встречи").click()
    expect(page.get_by_role("dialog")).to_contain_text("Доступ к группе выдан")
    expect(button("Открыть в Telegram")).to_have_count(0)
    shot(155)
    page.keyboard.press("Escape")
    page.goto(BASE + "community")
    button("Открыть группу · Встречи").wait_for()
    shot(170)
    page.get_by_text("Мои ограничения", exact=True).click()
    shot(193)


def admin_spaces():
    page.goto(BASE + "spaces")
    test("policy-space-toggle-hall").check()
    shot(190)
    page.get_by_label("Название", exact=True).fill("Обсуждения")
    shot(191)
    page.get_by_text("Действующие назначения", exact=False).scroll_into_view_if_needed()
    shot(194)


def entry():
    page.goto(BASE + "entry-control")
    test("entry-panel-policy").wait_for()
    shot(160)


with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=which("chromium"))
    scenarios = (participants, spaces, support) if FOCUSED else (
        forms, archive, queue, support, community, application, participants, spaces, invitation, admin_spaces, entry)
    for scenario in scenarios:
        if not FOCUSED and os.getenv("R4_ONLY") and scenario.__name__ not in os.environ["R4_ONLY"].split(","):
            continue
        role = "MEMBER" if scenario in (application, spaces, invitation) else "OWNER"
        tenant = "personal-book" if scenario in (application, spaces, invitation) else scope["tenant_id"]
        page = browser.new_page(locale="ru-RU", viewport=dict(width=WIDTH, height=844))
        page.context.add_cookies([dict(name="genezis_csrf", value="fixture", url=BASE)])
        page.set_default_timeout(10000)
        page.route("**/*", serve)
        test = page.get_by_test_id
        try:
            scenario()
        except Exception:
            print(page.locator("body").inner_text()[-650:])
            raise
        finally:
            page.close()
    browser.close()
