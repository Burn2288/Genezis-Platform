"""R4 visual inventory. Run from apps/mini-app after a local Vite build."""
from r4_root import capture, viewport, browser_path
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright


BASE = "https://local.invalid/app/"
ACTOR = "fixture-member"


def project(n):
    return dict(project_id=f"p{n}", community_id=f"c{n}", name=f"Клуб {n}",
                state="ACTIVE", step="bot", version=1, resource_id=None,
                binding_id=None, links_stale=False)


with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=browser_path)
    page = browser.new_page(locale="ru-RU", viewport=viewport)
    page.set_default_timeout(15000)
    page.context.add_cookies([dict(name="genezis_csrf", value="fixture", url=BASE)])
    errors, auth = [], []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.add_init_script("window.Telegram={WebApp:{initData:'fixture'}}")
    phase = "normal"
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
            if phase == "maintenance":
                return route.fulfill(status=503, json=dict(entry_reason="PLATFORM_MAINTENANCE", maintenance_notice="Обновляем платформу. Попробуйте войти через несколько минут."))
            if phase == "error":
                return route.fulfill(status=503, json={})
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
            if phase == "staff":
                roles = [dict(project(n), presentation_role=role, default_locale="ru") for n, role in [(6, "MODERATOR"), (7, "MEMBER")]]
                return ok(subject_id=ACTOR, projects=roles, active_project_id="p6", active_community_id="c6")
            return ok(subject_id=ACTOR, projects=[])
        if "home.read" in path:
            return ok(community_id="c6", name="Клуб 6", description="", publication_state="PUBLISHED",
                      actions=[], permitted_actions=[], onboarding=dict(state="SUBMITTED"), grant=dict(state="NONE"), observation="UNKNOWN")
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
                return ok(version=1, selected_project_id="p2" if projects else None, projects=projects)
            errors.append("Unexpected project mutation")
        return route.fulfill(status=403, json={})

    def click(name):
        page.get_by_role("button", name=name, exact=True).click()

    page.route("**/*", serve)
    page.goto(BASE)
    page.locator(".r3-picker button").last.wait_for()
    capture(page, "001")
    page.locator(".r3-picker button").last.click()
    assert auth[:2] == ["auth", "read"]
    expect(page.locator(".atlas[data-mode=admin]")).to_be_visible()
    expect(page.locator("nav")).to_have_count(0)
    click("Уведомления")
    page.get_by_test_id("platform-notifications").wait_for()
    expect(page.get_by_text("Открыть обращение", exact=True)).to_be_visible()
    capture(page, "008")
    page.keyboard.press("Escape")
    click("Личные настройки")
    capture(page, "002")
    click("Админка")
    page.keyboard.press("Escape")
    privilege = False
    page.reload()
    expect(page.get_by_role("heading", name="Главная")).to_be_visible()
    assert page.evaluate('JSON.parse(localStorage.getItem("genezis.view.v3.fixture-member")).start') == "menu"

    page.locator(".at-hero button").wait_for()
    capture(page, "003")
    projects.extend([project(2), dict(project(4), recent_events=[dict(kind="created", at=1700000000)])])
    page.goto(BASE)
    expect(page.locator(".ft-project-name")).to_have_count(2)
    expect(page.locator(".ft-project-name").first).to_be_in_viewport()
    capture(page, "004")
    click("Уведомления")
    page.get_by_text("Показать в проектах", exact=True).wait_for()
    capture(page, "005")
    click("Показать в проектах")
    expect(page.locator(".ft-project-name").first).to_contain_text("Клуб 4")
    capture(page, "006")
    click("Личные настройки")
    click("Lite")
    capture(page, "007")
    click("Pro")
    click("Все настройки")
    test = page.get_by_test_id
    test("settings-theme").wait_for()
    expect(test("current-session")).not_to_be_visible()
    capture(page, "013")
    test("reduced-motion-toggle").click()
    click("Язык")
    test("locale-en-btn").click()
    capture(page, "013-language")
    test("preferences-save-btn").click()
    expect(test("preferences-version")).to_contain_text("2")
    for route, number in [("old-link","015"), ("unavailable/team_management","016")]:
        page.goto(BASE+route)
        page.locator("main h1").first.wait_for()
        capture(page, number)
    projects[0].update(description="Клуб",resource_count=2, pending_connection_count=1,primary_connection_pending=True,
                       problem_resources=[dict(name="Клуб",group=True,reason="rights")])
    page.goto(BASE)
    page.get_by_text("Проблемные ресурсы",exact=False).first.wait_for()
    capture(page,"041")
    phase="staff"
    page.goto(BASE)
    page.get_by_text("Я в команде",exact=True).first.wait_for()
    capture(page,"014")
    for phase, number in [("maintenance", "039"), ("error", "017")]:
        auth.clear()
        page.goto(BASE)
        if phase == "maintenance":
            test("maintenance").wait_for()
        else:
            page.locator("main button").first.wait_for()
        capture(page, number)
    assert not errors, errors
    browser.close()
    print("PASS R4 shell")
