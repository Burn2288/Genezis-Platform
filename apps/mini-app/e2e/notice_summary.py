"""FUNCTIONAL_TEST against the assembled mini-app dist. All requests stay local."""
import os
import re
from pathlib import Path
from shutil import which
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright

DIST = Path(__file__).resolve().parents[1] / "dist"
ORIGIN = "https://local.invalid"
COMMANDS = "/v2/contracts/FT.commands.v1"
PROJECTION = "/v2/contracts/CR-06.migration.projection.v1"
TARGET = dict(project_id="ft-project-test", binding_id="b1", resource_id="r1")
SCOPE = dict(tenant_id="ft-project-test", community_id="c", resource_id="r1")
SUMMARY = dict(**TARGET, migration_id="plan", version=7, total=60,
               not_requested=11, reserved=13, sent=17, unknown=19)


def check(browser):
    context = browser.new_context(locale="ru-RU", service_workers="block", offline=True)
    context.add_cookies([dict(name="genezis_csrf", value="fixture", url=ORIGIN)])
    # Keep the network offline while letting the app use the intercepted contracts.
    context.add_init_script("Object.defineProperty(navigator, 'onLine', {get: () => true})")
    page = context.new_page()
    page.set_default_timeout(5000)
    errors, requests = [], []
    page.on("pageerror", lambda error: errors.append(str(error)))
    version, manage = 7, True
    payload = SUMMARY

    def serve(route):
        req = route.request
        path = urlparse(req.url).path
        if not req.url.startswith(ORIGIN + "/"):
            return route.abort()
        if path.startswith("/app/vendor"):
            return route.fulfill(body="", content_type="application/javascript")
        if path == "/app/" or path.startswith("/app/assets/"):
            return route.fulfill(path=DIST / (path[5:] or "index.html"))
        if path == "/v2/runtime":
            return route.fulfill(json=dict(environment="pilot", ft_operator_profile=True,
                                           capabilities=dict(synthetic_personas=False)))

        def ok(result, request_id=None):
            if not request_id and req.post_data:
                request_id = req.post_data_json.get("request_id", "test")
            return route.fulfill(json=dict(result=result, request_id=request_id or "test", correlation_id="fixture"))

        if "session.read" in path:
            return ok(dict(subject_id="test", session_id="test", role="member",
                           purpose="STANDARD", version=1, capability_version=1))
        if "home.context" in path:
            return ok(dict(projects=[]))
        if "FT.platform.admin" in path:
            return ok(dict(subject_id="test", global_owner=False, rights=[], spaces=[dict(kind="personal")]))
        if "FT.projects" in path:
            project = dict(project_id="ft-project-test", community_id="c", name="Проект", state="ACTIVE",
                           version=1, step="commands", resource_id=None, binding_id=None, links_stale=False)
            return ok(dict(version=1, selected_project_id="ft-project-test", projects=[project]))
        if "resource.read" in path:
            return ok(dict(items=[dict(resource_id="r1", community_id="c", name="Группа",
                                       provider_chat_id="-1001", is_administrator=True,
                                       resource_type="GROUP", state="VERIFIED")]))
        if "binding.list" in path:
            return ok(dict(items=[dict(primary_resource_id="r1", project_id="ft-project-test", bot_id="bot1",
                                       custody_receipt_id="fixture", binding_epoch=1, credential_epoch=1,
                                       binding_id="b1", binding_state="ACTIVE")]))
        if path == PROJECTION:
            body = req.post_data_json
            assert body["input"] == dict(community_id="c", resource_id="r1")
            counts = dict(verified_count=0, excluded_count=0, unverified_count=0)
            resource = dict(**SCOPE, resource_kind="SUPERGROUP", candidate_count=0, **counts)
            plan = dict(**SCOPE, migration_id="plan", version=version, state="RUNNING",
                        known_count=60, pending_count=60, completed_count=0, failed_count=0,
                        notice_at="2026-01-01T00:00:00Z", grace_until="2026-01-15T00:00:00Z",
                        deadline_at="2090-01-01T00:00:00Z", next_actions=["PAUSE", "CANCEL"],
                        instruction_ru="Тест", instruction_en="Test")
            return ok(dict(tenant_id="ft-project-test", community_id="c", candidates=[], resources=[resource],
                           coverage_summary=dict(**counts, total_candidates=0, coverage_state="UNKNOWN"),
                           plans=[plan], active_plan=None, cohort_items=[],
                           permitted_actions=["migration.read"] + (["migration.manage"] if manage else [])),
                      body["request_id"])
        if path == COMMANDS:
            body = req.post_data_json
            if body == dict(**TARGET, op="list"):
                return ok(dict(**TARGET, commands=[], history=[], operations=[]))
            requests.append(body)
            assert req.method == "POST" and req.headers.get("x-csrf-token") == "fixture"
            assert req.headers.get("x-contract-version") == "1"
            assert req.headers.get("x-contract-manifest") == "2"
            assert body == dict(**TARGET, op="notice_summary", migration_id="plan", expected_version=version)
            assert type(body["expected_version"]) is int
            return ok(payload)
        if "CR-06.migration." in path:
            errors.append(path)
        return route.fulfill(status=403, json={})

    context.route("**/*", serve)
    page.goto(ORIGIN + "/app/")

    def button(name):
        return page.get_by_role("button", name=name, exact=True)

    button("Проекты").click()
    page.locator(".ft-project-name").click()
    button("Открыть проект").click()
    page.get_by_label("Привязанная группа").select_option("b1")
    page.get_by_label("Управление группой").select_option(label="Оформление участников")
    show = button("Показать отправку инструкций")
    summary = page.get_by_test_id("migration-notices")
    expect(show).to_be_visible()
    assert not requests
    show.click()
    expect(summary).to_be_visible()
    for count in (11, 13, 17, 19):
        expect(summary).to_contain_text(re.compile(rf"(?<!\d){count}(?!\d)"))

    expect(summary).not_to_contain_text("/migration_ack")
    expect(summary).not_to_contain_text("подтверждено получение")
    for count in (0, 6, 17):
        payload = dict(SUMMARY, acknowledged=count)
        button("Обновить сводку").click()
        expect(summary).to_contain_text(f"подтверждено получение · {count} / 17")
        expect(summary).to_contain_text("/migration_ack")
        expect(summary).to_contain_text("Всего 60")
    for count in (-1, 18, 0.5, None, "1"):
        payload = dict(SUMMARY, acknowledged=count)
        with page.expect_response(ORIGIN + COMMANDS) as response:
            button("Обновить сводку").click()
        response.value.json()
        expect(summary.get_by_role("alert")).to_be_visible()
    payload = SUMMARY
    button("Обновить сводку").click()
    expect(summary).to_contain_text("Отправлено · 17")
    expect(summary).not_to_contain_text("/migration_ack")

    def refresh():
        with page.expect_response(ORIGIN + PROJECTION) as response:
            button("Обновить состояние").click()
        response.value.json()
        expect(page.get_by_text(f"plan · Версия {version}", exact=True)).to_have_count(1)

    version = 8
    refresh()
    counters = re.compile(r"(?<!\d)(11|13|17|19)(?!\d)")
    expect(summary.filter(has_text=counters)).to_have_count(0)
    assert len(requests) == 10
    with page.expect_response(lambda r: r.url == ORIGIN + COMMANDS and
                              r.request.post_data_json.get("op") == "notice_summary") as response:
        show.click()
    response.value.json()
    page.evaluate("() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(() => done())))")
    expect(summary.filter(has_text=counters)).to_have_count(0)
    expect(page.get_by_text("В плане · 60", exact=True)).to_be_visible()

    version, manage = 9, False
    refresh()
    expect(show).to_have_count(0)
    assert [q["expected_version"] for q in requests] == [7] * 10 + [8]
    assert not errors, errors
    context.close()


if __name__ == "__main__":
    with sync_playwright() as playwright:
        choice = os.getenv("FT_BROWSER", "chromium")
        engine = getattr(playwright, choice if choice in ("chromium", "firefox", "webkit") else "chromium")
        executable = None if choice in ("firefox", "webkit") else which(choice) or (
            None if choice == "chromium" else choice)
        browser = engine.launch(executable_path=executable)
        try:
            check(browser)
        finally:
            browser.close()
