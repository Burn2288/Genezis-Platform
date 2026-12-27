"""R3 shell smoke test. Run from apps/mini-app after a local Vite build."""
from shutil import which
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright


BASE = "https://local.invalid/app/"
ACTOR = "fixture-member"


def project(n):
    return dict(project_id=f"p{n}", community_id=f"c{n}", name=f"Клуб {n}",
                state="ACTIVE", step="bot", version=1, resource_id=None,
                binding_id=None, links_stale=False)


with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=which("chromium"))
    page = browser.new_page(locale="ru-RU", viewport=dict(width=360, height=810))
    page.set_default_timeout(15000)
    page.context.add_cookies([dict(name="genezis_csrf", value="fixture", url=BASE)])
    errors, auth = [], []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.add_init_script("window.Telegram={WebApp:{initData:'fixture'}}")
    privilege = True
    projects = []

    def serve(route):
        url = urlparse(route.request.url)
        if url.netloc != "local.invalid":
            return route.abort()
        path = url.path
        if path.startswith("/app/vendor"):
            return route.fulfill(body="", content_type="application/javascript")
        if path.startswith("/app/"):
            asset = path[5:] if path.startswith("/app/assets/") else "index.html"
            return route.fulfill(path="dist/" + asset)
        if path == "/v2/runtime":
            return route.fulfill(json=dict(environment="pilot", ft_operator_profile=True,
                                           capabilities=dict(synthetic_personas=False)))

        def ok(**result):
            return route.fulfill(json=dict(request_id="fixture", result=result, correlation_id="fixture"))

        if path == "/v2/auth/telegram/webapp":
            assert route.request.post_data_json == dict(initData="fixture")
            auth.append("auth")
            return route.fulfill(json=dict(authenticated=True, subject_id=ACTOR, role="member",
                                           owner_bootstrap_required=False, csrf_token="fixture", telegram_user_id=1))
        if "session.read" in path:
            if not auth:
                return route.fulfill(status=401, json={})
            auth.append("read")
            return ok(subject_id=ACTOR, session_id="fixture", role="member",
                      purpose="STANDARD", version=1, capability_version=1)
        if "preferences.read" in path:
            return ok(locale="ru", reduced_motion=False, version=1)
        if "preferences.update" in path:
            q = route.request.post_data_json
            assert q["expected_version"] == 1 and q["input"] == dict(locale="en", reduced_motion=True)
            return ok(**q["input"], version=2)
        if "home.context" in path:
            return ok(subject_id=ACTOR, projects=[])
        if "FT.platform.admin" in path:
            op = route.request.post_data_json["operation"]
            if op == "settings_read":
                assert privilege
                return ok(subject_id=ACTOR, settings=dict(defaults=dict(notify_tickets=True, notify_failures=False)),
                          notification_sources=["ticket_history"])
            if op == "ticket_history":
                assert privilege
                ticket = dict(id="fixture-ticket", project="fixture", status="OPEN", created=1700000000)
                return ok(items=[ticket], total=1, limit=20, offset=0)
            if op == "context":
                return ok(subject_id=ACTOR, global_owner=False, support_available=True,
                          rights=["registry.read"] if privilege else [],
                          spaces=[dict(kind="personal")] + ([dict(kind="platform")] if privilege else []))
        if "FT.projects" in path:
            cmd = route.request.post_data_json
            if cmd == dict(op="my_applications"):
                return ok(communities=[])
            if cmd == dict(op="list"):
                return ok(version=1, selected_project_id=None, projects=projects)
            errors.append("Unexpected project mutation")
        return route.fulfill(status=403, json={})

    def click(name):
        page.get_by_role("button", name=name, exact=True).click()

    page.route("**/*", serve)
    page.goto(BASE)
    page.locator(".r3-picker button").last.click()
    assert auth[:2] == ["auth", "read"]
    expect(page.locator(".atlas[data-mode=admin]")).to_be_visible()
    expect(page.locator("nav")).to_have_count(0)
    click("Уведомления")
    expect(page.get_by_test_id("platform-notifications")).to_contain_text("fixture-ticket")
    expect(page.get_by_text("Открыть обращение", exact=True)).to_be_visible()
    page.keyboard.press("Escape")
    click("Личные настройки")
    click("Админка")
    page.keyboard.press("Escape")
    privilege = False
    page.reload()
    expect(page.get_by_role("heading", name="Главная")).to_be_visible()
    assert page.evaluate('JSON.parse(localStorage.getItem("genezis.view.v3.fixture-member")).start') == "menu"

    projects.extend([project(2), dict(project(4), recent_events=[dict(kind="created", at=1700000000)])])
    for width in [360, 430]:
        page.set_viewport_size(dict(width=width, height=810))
        page.goto(BASE)
        expect(page.locator(".ft-project-name")).to_have_count(2)
        expect(page.locator("nav")).to_have_count(1)
        expect(page.locator(".r3-picker")).to_have_count(0)
        click("Уведомления")
        click("Показать в проектах")
        expect(page.locator(".ft-project-name").first).to_contain_text("Клуб 4")
        page.locator("nav").get_by_text("Главная").click()
        click("Личные настройки")
        click("Lite")
        page.keyboard.press("Escape")
        page.reload()
        expect(page.locator(".atlas[data-lite=true]")).to_be_visible()
        click("Личные настройки")
        click("Pro")
        page.keyboard.press("Escape")
        for label in ["Профиль", "Поддержка", "Главная"]:
            page.locator("nav").get_by_role("button", name=label).click()
            assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")

    click("Личные настройки")
    page.locator(".safe-dialog").get_by_text("Язык и доступность").click()
    test = page.get_by_test_id
    expect(test("settings-theme")).to_contain_text("Тёмное")
    test("locale-en-btn").click()
    test("reduced-motion-toggle").click()
    test("preferences-save-btn").click()
    expect(test("preferences-version")).to_contain_text("2")
    assert not errors, errors
    print("PASS R3 S1")
    browser.close()
