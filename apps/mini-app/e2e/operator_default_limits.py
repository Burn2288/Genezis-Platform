"""F-09.15 FUNCTIONAL_TEST against assembled dist. FT_BROWSER points to Edge."""
import os
from pathlib import Path
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright

DIST = Path(__file__).resolve().parents[1] / "dist"
ORIGIN = "https://local.invalid"
ADMIN = "/v2/contracts/FT.platform.admin.v1"
PRESENTATION = dict(name="GENEZIS", description="", greeting="Привет",
                    launch_label="Открыть GENEZIS", default_locale="ru")
CEILING = dict(max_projects=5, max_rules=20, max_resources=10, max_exports_per_day=3)
DEFAULTS = dict(timezone_minutes=180, support_email="", support_handle="", rules_enabled=True,
                spaces_enabled=True, exports_enabled=True, notify_tickets=True, notify_failures=False,
                max_projects=2, max_rules=12, max_resources=None, max_exports_per_day=1)


def check(browser, owner):
    user = "owner" if owner else "reader"
    settings = dict(version=1, presentation=PRESENTATION, ceiling=CEILING, defaults=DEFAULTS)
    calls, errors = [], []
    context = browser.new_context(locale="ru-RU", offline=True, service_workers="block")
    context.add_cookies([dict(name="genezis_csrf", value="fixture", url=ORIGIN)])
    # The client checks navigator.onLine before sending intercepted requests.
    context.add_init_script("Object.defineProperty(navigator, 'onLine', {get: () => true})")
    page = context.new_page()
    page.set_default_timeout(5000)
    page.on("pageerror", lambda error: errors.append(str(error)))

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
        body = req.post_data_json or {}
        if "session.read" in path:
            result = dict(subject_id=user, session_id=user, role="owner" if owner else "admin",
                          purpose="STANDARD", version=1, capability_version=1)
        elif "home.context" in path:
            result = dict(projects=[])
        elif path == ADMIN:
            op = body["operation"]
            if op == "context":
                result = dict(subject_id=user, global_owner=owner, spaces=[dict(kind="personal"), dict(kind="platform")],
                              rights=["registry.read"] + (["registry.manage", "audit.read"] if owner else []))
            elif op == "list":
                result = dict(owner_id="owner", admins=[])
            else:
                assert req.method == "POST" and req.headers["x-csrf-token"] == "fixture"
                assert op in ("settings_read", "settings_update")
                calls.append(op)
                if op == "settings_update":
                    version = settings["version"]
                    assert owner and body["expected_version"] == version
                    expected = dict(DEFAULTS, max_projects={1: 5, 2: None}[version])
                    assert body["defaults"] == expected and body["input"] == PRESENTATION
                    assert "ceiling" not in body and "access" not in body
                    settings.update(version=version + 1, defaults=expected)
                result = dict(subject_id=user, can_edit=owner, settings=settings)
        else:
            return route.fulfill(status=403, json={})
        return route.fulfill(json=dict(request_id=body.get("request_id", "fixture"), result=result))

    context.route("**/*", serve)
    page.goto(ORIGIN + "/app/")
    page.get_by_text("Платформа владельца" if owner else "Платформа администратора").click()
    toggle = page.get_by_role("button", name="Настройки платформы")
    toggle.click()
    panel = page.get_by_test_id("platform-settings")
    limit = panel.get_by_role("spinbutton", name="Проекты на владельца (1–5)", exact=True)
    save = panel.get_by_role("button", name="Сохранить настройки")
    expect(limit).to_have_value("2")
    if owner:
        limit.fill("6")
        expect(panel.get_by_role("alert")).to_contain_text("диапазоны лимитов")
        expect(save).to_be_disabled()
        assert calls == ["settings_read"]
        for value in ("5", ""):
            limit.fill(value)
            save.click()
            expect(panel.get_by_text("Настройки сохранены")).to_be_visible()
            # Discard the draft so a stale field cannot satisfy the readback.
            toggle.click()
            expect(panel).to_have_count(0)
            toggle.click()
            expect(limit).to_be_enabled()
            expect(limit).to_have_value(value)
            expect(save).to_be_disabled()
        assert calls == ["settings_read"] + ["settings_update", "settings_read"] * 2
    else:
        expect(panel.get_by_text("Только просмотр")).to_be_visible()
        expect(panel.get_by_role("spinbutton")).to_have_count(4)
        for field in panel.get_by_role("spinbutton").all():
            expect(field).to_be_disabled()
        expect(save).to_have_count(0)
        assert calls == ["settings_read"]
    assert not errors, errors
    context.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=os.environ["FT_BROWSER"])
        try:
            check(browser, True)
            check(browser, False)
        finally:
            browser.close()
