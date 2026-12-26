"""F-26.16/22 FUNCTIONAL_TEST. Local UI contracts only, no live reviewer or approval."""
import os
from pathlib import Path
from time import time
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright

DIST = Path(__file__).resolve().parents[1] / "dist"
BASE = "https://local.invalid/app/"
PROJECT, COMMUNITY = "ft-project-club", "fixture-community"
SCOPE = dict(kind="GLOBAL_OWNER")
REVIEW = "CR-16.handle.reissue.review.v1"


def check(browser, case):
    actor = "fixture-" + case
    rights = ["portal.profile.self", "portal.handle.self"]
    if case != "personal":
        rights.append("portal.handle.reissue")
    context = browser.new_context(locale="ru-RU", offline=True, service_workers="block")
    context.add_init_script("Object.defineProperty(navigator, 'onLine', {get: () => true})")
    context.add_cookies([dict(name="genezis_csrf", value="fixture", url=BASE)])
    page = context.new_page()
    page.set_default_timeout(6000)
    errors, events = [], []
    page.on("pageerror", lambda error: errors.append(str(error)))
    expires = int(time()) + 180
    request = None
    project = dict(project_id=PROJECT, community_id=COMMUNITY, name="Клуб", state="ACTIVE", version=2)

    def serve(route):
        nonlocal request
        req = route.request
        path = urlparse(req.url).path
        if not req.url.startswith("https://local.invalid/"):
            return route.abort()
        if path.startswith("/app/vendor"):
            return route.fulfill(body="", content_type="application/javascript")
        if path.startswith("/app/"):
            return route.fulfill(path=DIST / (path[5:] if path.startswith("/app/assets/") else "index.html"))
        if path == "/v2/runtime":
            return route.fulfill(json=dict(environment="pilot", ft_operator_profile=True,
                                           capabilities=dict(synthetic_personas=False)))
        q = req.post_data_json or {}

        def ok(**result):
            return route.fulfill(json=dict(request_id=q.get("request_id", "fixture"),
                                           correlation_id="fixture", result=result))
        if "session.read" in path:
            return ok(subject_id=actor, session_id="session-" + case, role="member",
                      purpose="STANDARD", version=1, capability_version=1)
        if "preferences.read" in path:
            return ok(locale="ru", reduced_motion=True, version=1)
        if "FT.platform.admin" in path:
            return ok(subject_id=actor, global_owner=False, rights=[], spaces=[dict(kind="personal")])
        if "FT.projects" in path:
            assert q == dict(op="list")
            return ok(version=2, selected_project_id=PROJECT, projects=[
                dict(project, step="resource", resource_id=None, binding_id=None, links_stale=False)])
        if "home.context" in path:
            return ok(subject_id=actor, active_project_id=PROJECT, active_community_id=COMMUNITY,
                      projects=[dict(project, presentation_role="OWNER", default_locale="ru")])
        if "home.read" in path:
            return ok(community_id=COMMUNITY, name="Клуб", description="", publication_state="UNCONFIGURED",
                      grant=dict(state="NONE"), actions=[], observation="UNKNOWN",
                      permitted_actions=[dict(command_id=r, resource_id=None) for r in rights])
        command = path.split("/")[-1]
        if command == "CR-19.portal.projection.v1":
            assert q["scope"] == dict(kind="TENANT", tenant_id=PROJECT) and q["input"] == {}
            return ok(tenant_id=PROJECT, community_id=COMMUNITY, subject_id=actor, uid_active=True,
                      state_version=1, own_profile=None, handle_records=[], permitted_actions=rights)
        if command == "FT.commands.v1":
            assert q == dict(op="factor_list", project_id=PROJECT)
            events.append("list")
            return ok(project_id=PROJECT, factors=[dict(factor_id="factor-" + case, version=1)])
        if command == "CR-16.handle.availability.v1":
            assert q["scope"] == SCOPE and q["request_id"]
            view = "OWN_STATUS" if case == "personal" else "REVIEW_QUEUE"
            assert q["input"] == dict(view=view, page=dict(limit=10))
            events.append(view)
            if case == "denied":
                return route.fulfill(status=403, json=dict(code="FORBIDDEN"))
            item = dict(normalized_handle="demo_name", reservation_id="fixture-reservation",
                        generation=2, version=4, state="COOLDOWN", review_state="PENDING",
                        eligible_at="2025-01-01T00:00:00Z")
            return ok(view=view, items=[item], next_cursor=None)
        if command not in ("CR-14.assurance.establish.v1", REVIEW):
            if command.startswith(("CR-14.", "CR-16.")):
                errors.append(command)
            return route.fulfill(status=403, json={})
        assert case == "review" and req.method == "POST" and req.headers["x-csrf-token"] == "fixture"
        assert q["scope"] == SCOPE and q["request_id"]
        if command == REVIEW:
            assert events[-1] == "prove" and request
            assert q == dict(request, security_references=dict(proof_id="proof", approval_ids=["approval"]))
            events.append("refused")
            # An outstanding approval is not a successful decision.
            return route.fulfill(status=403, json=dict(code="FORBIDDEN"))
        data = q["input"]
        assert data["command_id"] == REVIEW
        if data["op"] == "confirm":
            assert request is None
            request = data["request"]
            assert request["scope"] == SCOPE and request["request_id"] and request["idempotency_key"]
            assert request["expected_version"] == 4 and "security_references" not in request
            assert request["input"] == dict(reservation_id="fixture-reservation", generation=2,
                                            decision="APPROVE", reason_code="REVIEWED")
            events.append("confirm")
            return ok(next_action="PROVE", challenge_id="challenge", intent_id="intent", expires_at=expires)
        assert data["op"] == "prove" and data["request"] == request
        assert data["challenge_id"] == "challenge" and data["factor_id"] == "factor-review"
        assert data["credential"] == "fixture-only-review"
        events.append("prove")
        return ok(intent_id="intent", state="ACTIVE", proof_id="proof", reference_id="proof",
                  next_action="APPROVE", approval_id="approval", approval_status="PENDING", expires_at=expires)

    context.route("**/*", serve)
    page.goto(BASE)
    page.locator(".ft-project-name").wait_for()
    page.get_by_role("button", name="Профиль", exact=True).click()
    page.locator("main summary").filter(has_text="Данные профиля и имя").click()
    panel = page.get_by_test_id("profile-confirmation")
    queue = panel.locator("summary").filter(has_text="Рассмотреть повторную выдачу имён")
    expect(queue).to_have_count(0)
    panel.get_by_role("button", name="Проверить доступные факторы").click()
    expect(panel).to_contain_text("Активных факторов — 1")
    expect(panel.locator('input[type="password"]')).to_have_count(0)
    if case == "personal":
        expect(queue).to_have_count(0)
        own = page.locator("summary").filter(has_text="Состояние моих имён")
        own.click()
        expect(own.locator("..")).to_contain_text("@demo_name")
        expect(page.locator('select[name="decision"]')).to_have_count(0)
        assert events == ["list", "OWN_STATUS"]
        panel.get_by_role("button", name="Открыть настройки для управления факторами").click()
        expect(page.locator("summary").filter(has_text="Факторы подтверждения")).to_be_visible()
        assert events == ["list", "OWN_STATUS"]
    elif case == "denied":
        queue.click()
        expect(panel).to_contain_text("Сервер не подтвердил доступ к очереди")
        expect(panel.locator("form")).to_have_count(0)
        assert events == ["list", "REVIEW_QUEUE"]
    else:
        queue.click()
        expect(panel).to_contain_text("@demo_name")
        confirm = panel.get_by_role("button", name="Подтвердить решение")
        panel.locator('select[name="decision"]').select_option("APPROVE")
        panel.locator('input[name="reason"]').fill("REVIEWED")
        confirm.click()
        panel.locator('select[name="factor"]').select_option("factor-review")
        panel.locator('input[name="credential"]').fill("fixture-only-review")
        confirm.click()
        expect(panel).to_contain_text("Отправьте решение после независимого одобрения.")
        assert events == ["list", "REVIEW_QUEUE", "list", "confirm", "list", "prove"]
        panel.get_by_role("button", name="Отправить решение").click()
        expect(panel.get_by_role("alert")).to_contain_text("Решение не подтверждено")
        expect(panel).not_to_contain_text("Решение сохранено.")
        assert events[-1] == "refused"
    assert not errors
    context.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=os.environ["FT_BROWSER"])
        try:
            for case in ("personal", "denied", "review"):
                check(browser, case)
            print("PASS offline profile factors, own status, queue denial and pending approval refusal")
        finally:
            browser.close()
