"""R4.1 S1 dialog and entry checks. Uses only intercepted local responses."""
import os
from pathlib import Path
from shutil import which
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright


OUT = Path(os.environ["R4_OUT"])
OUT.mkdir(parents=True, exist_ok=True)
WIDTH = int(os.getenv("R4_WIDTH", "390"))
DIST = Path(__file__).resolve().parents[1] / "dist"
BASE = "https://local.invalid/app/"
ACTOR = "fixture-member"

with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=os.getenv("FT_BROWSER") or which("chromium"))
    page = browser.new_page(locale="ru-RU", viewport=dict(width=WIDTH, height=844))
    page.set_default_timeout(15000)
    page.context.add_cookies([dict(name="genezis_csrf", value="fixture", url=BASE)])
    errors, auth = [], []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.add_init_script("if (!location.search.includes('service')) window.Telegram={WebApp:{initData:'fixture'}}")
    state = "active"
    project_id, community = "ft-project-club", "ft-community-club"
    club = dict(project_id=project_id, community_id=community, state="ACTIVE", version=2,
                name="Книжный клуб")
    rights = ["portal.profile.self", "portal.profile.visible", "portal.handle.self",
              "portal.plan.read", "data.export", "access.read"]
    profile = dict(profile_id="prof-one", subject_id=ACTOR, tenant_id=project_id, generation=1,
                   version=1, visibility="PRIVATE", published_fields=[], deleted=False,
                   display_name="Лиса", bio="Обсуждаем новые книги", preferred_badge=None)
    handle = dict(reservation_id="mine", normalized_handle="book_club", owner_subject_id=ACTOR,
                  state="CLAIMED", version=4, generation=2)
    quota = dict(tenant_id=project_id, plan_tier="PRO", version=4, rules_used=3, resources_used=10,
                 exports_used=21, limits=dict(max_rules=20, max_resources=10, max_exports_per_day=20,
                                               retention_days=90, custom_spaces_enabled=True))

    def serve(route):
        url = urlparse(route.request.url)
        if url.netloc != "local.invalid":
            return route.abort()
        path = url.path
        if path.startswith("/app/vendor"):
            return route.fulfill(body="", content_type="application/javascript")
        if path.startswith("/app/"):
            asset = path[5:] if path.startswith("/app/assets/") else "index.html"
            return route.fulfill(path=DIST / asset)
        if path == "/v2/runtime":
            return route.fulfill(json=dict(environment="pilot", ft_operator_profile=state == "active",
                                           capabilities=dict(synthetic_personas=False)))

        q = route.request.post_data_json if route.request.post_data else {}


        def ok(**result):
            return route.fulfill(json=dict(request_id=q.get("request_id", "fixture"), result=result, correlation_id="fixture"))

        if "handle.release" in path or "session.revoke" in path:
            errors.append(path)
            return route.abort()
        if path == "/v2/auth/telegram/webapp":
            assert route.request.post_data_json == dict(initData="fixture")
            auth.append("auth")
            return route.fulfill(json=dict(authenticated=True, subject_id=ACTOR, role="member",
                                           owner_bootstrap_required=False, csrf_token="fixture", telegram_user_id=1))
        if "session.read" in path:
            if not auth or state != "active":
                return route.fulfill(status=401, json={})
            auth.append("read")
            return ok(subject_id=ACTOR, session_id="fixture", role="member",
                      purpose="STANDARD", expires_at="2030-01-15T18:00:00Z", version=1, capability_version=1)
        if "preferences.read" in path:
            return ok(locale="ru", reduced_motion=False, version=1)
        if "home.context" in path:
            if not projects:
                return ok(subject_id=ACTOR, projects=[])
            return ok(subject_id=ACTOR, active_project_id=project_id, active_community_id=community,
                      projects=[dict(club, presentation_role="OWNER", default_locale="ru")])
        if "home.read" in path:
            return ok(community_id=community, name=club["name"], description="", publication_state="UNCONFIGURED",
                      grant=dict(state="NONE"), actions=[], observation="UNKNOWN",
                      permitted_actions=[dict(command_id=r, resource_id=None) for r in rights])
        if "access.projection" in path:
            return ok(tenant_id=project_id, view="QUEUE", resource_id=None,
                      permitted_actions=["access.read"], counts=dict(pending=4))
        if "portal.projection" in path:
            return ok(tenant_id=project_id, subject_id=ACTOR, state_version=10+profile["version"],
                      permitted_actions=rights, own_profile=profile, handle_records=[handle], entitlements=quota)
        if "FT.platform.admin" in path:
            op = route.request.post_data_json["operation"]
            if op == "context":
                return ok(subject_id=ACTOR, global_owner=False, support_available=True,
                          rights=[],
                          spaces=[dict(kind="personal")])
        if "FT.projects" in path:
            cmd = route.request.post_data_json
            if cmd == dict(op="my_applications"):
                return ok(communities=[])
            if cmd == dict(op="list"):
                return ok(version=1, selected_project_id=project_id if projects else None, projects=projects)
            errors.append("Unexpected project mutation")
        return route.fulfill(status=403, json={})

    def click(name):
        page.get_by_role("button", name=name, exact=True).click()

    page.route("**/*", serve)
    test = page.get_by_test_id
    def row(label):
        page.locator(".r3-row:visible").filter(has_text=label).click()
    projects = [dict(club, step="bot", binding_id=None, resource_id=None,
                     description="Читательское сообщество", links_stale=False,
                     recent_events=[dict(at=1736000000, kind="created")])]

    def capture(tag, target):
        expect(target).to_be_visible()
        target.scroll_into_view_if_needed()
        page.evaluate("document.fonts.ready")
        for full in (False, True):
            name = tag + ("-full" if full else "") + ".png"
            page.screenshot(path=OUT / name, full_page=full, animations="disabled")

    def dialog(tag, key):
        box = test(key)
        title = box.locator("h2").first
        close = box.get_by_test_id("dialog-close-btn")
        capture(tag, title)
        expect(close).to_be_in_viewport()
        rect = close.bounding_box()
        heading = title.bounding_box()
        print(tag, WIDTH, heading, rect)
        if not os.getenv("R41_BEFORE"):
            assert 43.5 <= rect["width"] <= 44.5 and rect["height"] >= 44
            assert heading["width"] >= box.bounding_box()["width"] - 95
            assert heading["x"] + heading["width"] <= rect["x"]
            assert box.evaluate("e => e.scrollWidth <= e.clientWidth + 1")

    page.goto(BASE + "settings")
    click("Безопасность и сеансы")
    test("session-end").click()
    dialog("020", "session-end-dialog")
    page.keyboard.press("Escape")
    for tag, name in [("028", "book_club"), ("028-long", "a" * 24)]:
        handle["normalized_handle"] = name
        page.goto(BASE)
        page.locator("nav").get_by_text("Профиль", exact=True).click()
        row("Мои данные")
        row("Имя пользователя")
        test("handle-release-btn").click()
        box = test("release-dialog")
        expect(box.locator("h2")).to_have_text(f"Освободить @{name}?")
        expect(box).to_contain_text("30 дней")
        expect(test("handle-release-confirm")).to_be_visible()
        dialog(tag, "release-dialog")
        box.get_by_text("Отмена", exact=True).click()
        expect(box).not_to_be_visible()

    state = "service"
    auth.clear()
    page.goto(BASE + "entry?service")
    test("telegram-open-notice").wait_for()
    capture("040", test("provider-bootstrap-entry"))
    assert not errors, errors
    browser.close()
