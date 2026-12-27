"""Run from apps/mini-app against dist. All requests stay in Chromium fixtures."""
import os
from pathlib import Path
from shutil import which
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright

OUT = Path(os.environ.get("R4_OUT", "/tmp/r4-s4"))
OUT.mkdir(parents=True, exist_ok=True)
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
drafts = []
answer = dict(state="SUBMITTED", submission_id="submission", version=2, form_id="form", form_version=1,
              rules_version=1, answer=dict(choice_id="friend", other_text=None),
              join_status=dict(state="APPROVED", reason=None, operation=None, observation="UNKNOWN"))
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
        if role == "MEMBER":
            rights = []
        if role == "OWNER":
            rights += ["access.read", "request.decide", "CR-04.form.versions.list.v1", "CR-04.form.publish.v1",
                       "portal.support.team", "portal.read"]
        return ok(community_id=club, name="Читатели", description="Читаем вместе", publication_state="PUBLISHED",
                  rules_version=1, rules=dict(form_id="form", rules_text="\n\n".join(texts["ru"]),
                  rules_version=1, locale="ru", locale_fallback=False), actions=["RESUME"], onboarding=answer,
                  grant=dict(state="NONE"), observation="UNKNOWN",
                  permitted_actions=[dict(command_id=k, resource_id=None) for k in rights])
    if "onboarding.projection" in path:
        if data["view"] == "SELF":
            return ok(view="SELF", self=answer)
        return ok(view="EDITOR", editor=dict(community_id=club, community_version=1,
                  active_form_id="form" if drafts else None, active_draft_version=1 if drafts else None,
                  current_published_version=None, current_rules_version=None,
                  applications=dict(items=[], card=None), capabilities=dict(can_draft=True, can_preview=True,
                  can_list_versions=True, can_publish=True)))
    if "form.draft.save" in path:
        assert len(data["choices"]) == 4 and data["choices"][2]["label_i18n"]["ru"] == "От друзей"
        drafts.append(data)
        return ok(form_id="form", version=1, write_mode="CREATE", state="DRAFT")
    if "form.versions.list" in path:
        return ok(form_id="form", next_after_version=None, versions=[dict(version=1, state="DRAFT", published_at=None)])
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
    if "portal.projection" in path and data.get("community_id") == club:
        return ok(**scope, project_queue_available=True, permitted_actions=["portal.support.read","portal.support.team"],
                  subject_id=actor, diagnostic_refs=[], redacted_diagnostics=[], state_version=1,
                  tickets=[], appealable_restrictions=[], op_cases=[], jit_grants=[])
    if "ticket.list" in path:
        return ok(**scope, view="QUEUE", tickets=[ticket], assignees=[actor])
    if "list" in path:
        return ok(items=[], next_cursor=None)
    return route.fulfill(status=403, json={})


def shot(n):
    page.evaluate("document.fonts.ready")
    page.evaluate("() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)))")
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth"), n
    for full in (False, True):
        page.screenshot(path=OUT / f"{n:03d}{'-full' if full else ''}.png", full_page=full, animations="disabled")
    print(n, flush=True)


def button(name):
    return page.get_by_role("button", name=name, exact=True)


def forms():
    page.goto(BASE + "forms")
    button("Создать анкету").click()
    expect(test("form-editor-heading-ru")).to_be_visible()
    shot(162)
    for language in ("ru", "en"):
        button("Русский" if language == "ru" else "English").click()
        for field, value in zip(("heading","intro","question","rules"), texts[language]):
            test(f"form-editor-{field}-{language}").fill(value)
    button("Ответы").click()
    test("form-editor-add-choice").click()
    test("choice-edit-3").click()
    test("form-editor-choice-ru-3").fill("От друзей")
    expect(test("choice-edit-3")).to_contain_text("EN")
    test("form-editor-choice-en-3").fill("Friends")
    test("form-editor-choice-up-3").click()
    expect(test("form-editor-choice-ru-2")).to_have_value("От друзей")
    button("Готово").click()
    test("choice-edit-0").evaluate("e=>e.scrollIntoView({block:'center'})")
    shot(163)
    test("form-editor-save-btn").click()
    expect(test("form-editor-save-success")).to_be_visible()
    button("Версии и публикация").click()
    expect(test("form-preview-btn-v1")).to_be_visible()
    shot(165)
    test("form-preview-btn-v1").click()
    expect(test("form-preview-dialog")).to_contain_text("Книжный клуб")
    shot(166)


def queue():
    page.goto(BASE + "queue")
    expect(test("queue-item-join")).to_be_visible()
    shot(175)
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
    expect(test("queue-item-join")).to_be_visible()
    assert row["version"] == 2


def support():
    page.goto(BASE + "support")
    button("Очередь проекта").click()
    panel = test("project-queue")
    panel.locator("summary").filter(has_text="Доступ к встречам").click()
    field = panel.get_by_label("Ответ автору")
    field.fill("Выберите встречу в разделе «Пространства».")
    shot(202)
    button("Заметка").click()
    panel.get_by_label("Внутренняя заметка").fill("Проверить доступ")
    shot(203)
    panel.get_by_role("button", name="Закрыть", exact=True).click()
    expect(panel.locator('[name="outcome"]')).to_be_visible()
    expect(field).to_have_count(0)
    shot(204)
    button("Ответ").click()
    expect(field).to_have_value("Выберите встречу в разделе «Пространства».")
    button("Мои обращения").click()
    expect(panel).not_to_be_visible()


def community():
    page.goto(BASE + "community")
    button("Как видит участник").wait_for()
    shot(155)
    button("Как видит участник").click()
    expect(page.get_by_role("dialog")).to_contain_text("Уважайте друг друга.")
    shot(160)
    page.keyboard.press("Escape")
    button("Изменить название и описание").click()
    expect(page.get_by_label("Название сообщества")).to_be_visible()
    shot(159)
    button("К управлению").click()


def application():
    page.goto(BASE + "onboarding")
    page.get_by_text("Заявка одобрена.", exact=True).wait_for()
    shot(172)
    answer["join_status"].update(state="DECLINED", reason="Уточните данные")
    button("Обновить статус").click()
    page.get_by_text("Причина · Уточните данные").wait_for()
    shot(173)


with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=which("chromium"))
    for scenario in (forms, queue, support, community, application):
        if os.getenv("R4_ONLY") and scenario.__name__ not in os.environ["R4_ONLY"].split(","):
            continue
        role = "MEMBER" if scenario == application else "OWNER"
        tenant = "personal-book" if scenario == application else scope["tenant_id"]
        page = browser.new_page(locale="ru-RU", viewport=dict(width=WIDTH, height=844))
        page.context.add_cookies([dict(name="genezis_csrf", value="fixture", url=BASE)])
        page.set_default_timeout(6000)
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
