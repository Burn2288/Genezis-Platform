"""FUNCTIONAL_TEST for the assembled dist. FT_BROWSER points to Edge."""
import os
from pathlib import Path
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright

DIST = Path(__file__).resolve().parents[1] / "dist"
BASE = "https://local.invalid/app/"
OWNER, PROJECT, COMMUNITY = "fixture-owner", "ft-project-club", "ft-community-club"
PROFILE, OP = "fixture-profile", "fixture-deletion"
NOW = "2026-01-02T10:00:00Z"


def check(browser, journal=True, factor_selector=False):
    context = browser.new_context(locale="ru-RU", offline=True, service_workers="block")
    # The client checks navigator.onLine before making even intercepted requests.
    context.add_init_script("Object.defineProperty(navigator, 'onLine', {get: () => true})")
    context.add_cookies([dict(name="genezis_csrf", value="fixture", url=BASE)])
    page = context.new_page()
    page.set_default_timeout(5000)
    errors, writes, reads = [], [], []
    page.on("pageerror", lambda error: errors.append(str(error)))
    project = dict(project_id=PROJECT, community_id=COMMUNITY, name="Клуб", state="ACTIVE", version=2)
    profile = dict(profile_id=PROFILE, version=4, generation=1, subject_id=OWNER, tenant_id=PROJECT,
                   display_name="Лиса", bio="Тест", visibility="PRIVATE", published_fields=[],
                   deleted=False, created_at=NOW, updated_at=NOW, deleted_at=None)
    phase = "pending"

    def serve(route):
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

        def ok(result):
            return route.fulfill(json=dict(request_id=q.get("request_id", "test"),
                                           correlation_id="fixture", result=result))

        if "session.read" in path:
            return ok(dict(subject_id=OWNER, session_id="fixture-session", role="member",
                           purpose="STANDARD", version=1, capability_version=1))
        if "FT.platform.admin" in path:
            return ok(dict(subject_id=OWNER, global_owner=False, rights=[], spaces=[dict(kind="personal")]))
        if "preferences.read" in path:
            return ok(dict(locale="ru", reduced_motion=True, version=1))
        if factor_selector and path == "/v2/contracts/FT.commands.v1":
            assert q == dict(op="factor_list", project_id=PROJECT)
            reads.append("list")
            return ok(dict(project_id=PROJECT, factors=[
                dict(factor_id=name, version=1) for name in ("first", "second")[:len(reads)-1]]))
        if "FT.projects" in path:
            assert q == dict(op="list")
            return ok(dict(version=2, selected_project_id=PROJECT, projects=[
                dict(project, step="resource", resource_id=None, binding_id=None, links_stale=False)]))
        if "home.context" in path:
            return ok(dict(subject_id=OWNER, active_project_id=PROJECT, active_community_id=COMMUNITY,
                           projects=[dict(project, presentation_role="OWNER", default_locale="ru")]))
        if "home.read" in path:
            return ok(dict(community_id=COMMUNITY, name="Клуб", description="", publication_state="UNCONFIGURED",
                           grant=dict(state="NONE"), actions=[], observation="UNKNOWN",
                           permitted_actions=[dict(command_id="portal.profile.self", resource_id=None)]))
        if path == "/v2/contracts/CR-19.portal.projection.v1":
            assert q["scope"] == dict(kind="TENANT", tenant_id=PROJECT) and q["input"] == {}
            return ok(dict(tenant_id=PROJECT, community_id=COMMUNITY, subject_id=OWNER, uid_active=True,
                           state_version=10 if writes else 9, own_profile=None if writes else profile,
                           handle_records=[], permitted_actions=["portal.profile.self"],
                           profile_deletion_journal=journal, profile_deletion_operation_id=OP if journal and writes else None))
        if path.startswith("/v2/contracts/CR-15.profile."):
            assert req.method == "POST" and req.headers["x-csrf-token"] == "fixture"
            assert q["request_id"]
            if not journal:
                assert path.endswith(".delete.v1") and not writes
                assert q["scope"] == dict(kind="TENANT", tenant_id=PROJECT)
                assert q["expected_version"] == 4 and q["idempotency_key"]
                assert q["input"]["reason_code"] == "USER_REQUESTED_DELETE" and q["input"]["confirmation_ref"]
                writes.append(q)
                return ok(dict(deleted=True, uid_active=True, deleted_watermark=5,
                               cache_ack_generation=1, state_version=10))
            assert q["scope"] == dict(kind="GLOBAL_OWNER")
            if path.endswith(".delete.v1"):
                assert not writes and q["expected_version"] == 4 and q["idempotency_key"]
                assert q["input"] == dict(confirmation="DELETE_PROFILE", confirmation_ref=PROFILE,
                                          reason_code="USER_REQUESTED_DELETE")
                writes.append(q)
                return ok(dict(profile_id=PROFILE, version=5, state="DELETION_PENDING", profile_state="DISABLED",
                               privacy_epoch=1, fields={}, operation_id=OP))
            assert path.endswith(".deletion.read.v1") and writes and q["input"] == dict(operation_id=OP)
            reads.append(phase)
            return ok(dict(operation_id="other" if phase == "foreign" else OP, visibility_denied=True,
                           state="PENDING" if phase == "pending" else "COMPLETED",
                           completed_at=None if phase == "pending" else NOW))
        return route.fulfill(status=403, json={})

    context.route("**/*", serve)
    page.goto(BASE)
    page.locator(".ft-project-name").wait_for()
    page.get_by_role("button", name="Профиль", exact=True).click()
    if factor_selector:
        page.get_by_role("button", name="Настройки", exact=True).click()
        page.locator("summary").filter(has_text="Факторы подтверждения").click()
        load = page.get_by_role("button", name="Показать действующие факторы", exact=True)
        load.click()
        expect(page.get_by_text("Действующих факторов нет.", exact=False)).to_be_visible()
        load.click()
        expect(page.get_by_text("Последний фактор отозвать нельзя.")).to_be_visible()
        target = page.locator('select[name="target"]')
        expect(target.locator("option")).to_have_count(1)
        load.click()
        expect(target.locator("option")).to_have_count(3)
        target.select_option("first")
        confirming = page.locator('select[name="confirming"]')
        expect(confirming.locator("option")).to_have_count(1)
        expect(confirming).to_have_value("second")
        assert reads == ["list"] * 3 and not writes and not errors
        context.close()
        return
    page.locator("main summary").filter(has_text="Данные профиля и имя").click()
    page.get_by_test_id("profile-delete-btn").click()
    assert not writes
    page.get_by_test_id("profile-delete-confirm").click()
    status = page.get_by_test_id("profile-deletion-status")
    if not journal:
        expect(page.get_by_test_id("profile-feedback")).to_contain_text("Завершение не подтверждено.")
        expect(status).to_have_count(0)
        expect(page.get_by_text("Данные профиля удалены.")).to_have_count(0)
        assert len(writes) == 1 and not reads and not errors
        context.close()
        return
    refresh = status.get_by_role("button", name="Проверить состояние удаления")
    expect(status).to_contain_text("Профиль скрыт. Запрос в очереди.")
    expect(page.get_by_test_id("profile-feedback")).to_contain_text("Запрос на удаление принят")
    phase = "foreign"
    refresh.click()
    expect(status).to_contain_text("Не удалось подтвердить статус удаления.")
    expect(page.get_by_text("Удаление завершено")).to_have_count(0)
    expect(page.get_by_text("Данные профиля удалены.")).to_have_count(0)
    phase = "confirmed"
    refresh.click()
    expect(status).to_contain_text("Удаление завершено")
    expect(refresh).to_have_count(0)
    assert len(writes) == 1 and reads == ["pending", "foreign", "confirmed"]
    assert not errors, errors
    context.close()


if __name__ == "__main__":
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(executable_path=os.environ["FT_BROWSER"])
        try:
            check(browser)
            check(browser, journal=False)
            check(browser, factor_selector=True)
        finally:
            browser.close()
