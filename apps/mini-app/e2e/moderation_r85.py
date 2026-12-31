"""Local-only R8.5 rank editor and moderation routes. Run from apps/mini-app."""
from pathlib import Path
from shutil import which
from subprocess import run
from tempfile import TemporaryDirectory

from playwright.sync_api import expect, sync_playwright


SOURCE = """
import {createRoot} from 'react-dom/client';
import {ModerationHub} from './src/screens/ModerationHub';
import {routeToPath,parseRoutePath,moderationPages} from './src/router';
for (const page of moderationPages) {
  if(parseRoutePath(routeToPath({kind:'moderation',page})).page!==page) throw Error(page);
}
const root = createRoot(document.querySelector('#root'));
const navigate = page => root.render(<ModerationHub key={page} page={page}
  actor="owner" project="p" community="c" locale={document.documentElement.lang}
  navigate={navigate} support={()=>document.title='support'} />);
navigate();
"""


def check(page, directory, lang, width, view):
    posts, errors = [], []
    page.on("pageerror", lambda err: errors.append(str(err)))
    page.set_default_timeout(5000)

    def serve(route):
        url = route.request.url
        if url == "http://localhost/":
            return route.fulfill(content_type="text/html", body=f"""
                <html lang="{lang}" data-r85-view="{view}">
                <meta charset="utf-8"><div id="root"></div></html>""")
        if not url.startswith("http://localhost/v2/contracts/CR-08.moderation."):
            errors.append(url)
            return route.abort()
        body = route.request.post_data_json
        assert body["scope"]["tenant_id"] == "p"
        if url.endswith("ranks.set.v1"):
            assert body["expected_version"] == 1 and body["idempotency_key"]
            posts.append(body["input"])
            result = dict(version=2)
        elif url.endswith("ranks.read.v1"):
            ranks = [dict(name=name, description="Rank", commands=["warn"],
                          mute_seconds=3600, ban_seconds=86400)
                     for name in ["Помощник", "Модератор", "Старший модератор"]]
            result = dict(edit=True, team=True, templates=ranks, enabled=["warn", "del"],
                          staff=[dict(id="mod", subject="mod", epoch=1, level=1, groups=["g"])],
                          groups=[dict(id="g", name="Group")], history=[], version=1)
        else:
            assert url.endswith("projection.v1")
            assert body["input"]["resource_id"] == body["scope"]["resource_id"] == "g"
            rows = [dict(id=state, tenant_id="p", resource_id="g", subject_id="member",
                         cause="SPAM", created_at="2025-01-01T00:00:00Z", state=state, version=1)
                    for state in ["IN_FORCE", "LIFTED"]]
            result = dict(tenant_id="p", resource_id="g", community_id="c",
                          resources=[dict(resource_id="g", name="Group", bot_is_admin=None)],
                          permitted_actions=["moderation.read", "moderation.signals.read"],
                          signals=[], audit_log=[], restrictions=rows,
                          effective_subjects=[dict(resource_id="g", subject_id="member",
                                                   active_restriction_ids=["IN_FORCE"])])
        route.fulfill(json=dict(request_id=body["request_id"], result=result))

    page.route("**/*", serve)
    page.goto("http://localhost/")
    page.add_style_tag(path=directory / "fixture.css")
    page.add_script_tag(path=directory / "fixture.js", type="module")
    tiles = page.locator("nav button")
    expect(tiles).to_have_count(7)
    back = page.locator(".mod85>button").first

    def fit():
        assert page.evaluate("document.documentElement.scrollWidth") <= width

    fit()
    tiles.nth(1).click()
    boxes = page.locator("input[type=checkbox]")
    boxes.nth(1).check()
    expect(boxes.nth(2)).to_be_disabled()
    fit()
    page.locator("form button").click()
    expect(page.get_by_text("Сохранено." if lang == "ru" else "Saved.", exact=True)).to_be_visible()
    assert posts[0]["affected"] == 1 and posts[0]["rank"]["commands"] == ["warn", "del"]
    back.click()
    tiles.first.click()
    expect(page.locator("form button")).to_be_disabled()
    page.select_option("select", "2")
    page.locator("form button").click()
    expect(page.get_by_text("Сохранено." if lang == "ru" else "Saved.", exact=True)).to_be_visible()
    assert posts[-1] == dict(level=2, kind="Assign", id="mod", epoch=1)
    fit()
    for index, count in [(3, 0), (4, 1), (6, 2)]:
        back.click()
        tiles.nth(index).click()
        expect(page.get_by_test_id("violations-refresh")).to_be_enabled()
        expect(page.get_by_test_id("restriction-row")).to_have_count(count)
        expect(page.get_by_role("alert")).to_have_count(0)
    back.click()
    tiles.nth(2).click()
    expect(page.locator(".mod85>article")).to_have_count(7)
    back.click()
    tiles.nth(5).click()
    page.locator(".mod85>article button").click()
    expect(page).to_have_title("support")
    assert not errors, errors
    print(lang, width, view, "PASS")


if __name__ == "__main__":
    with TemporaryDirectory() as tmp, sync_playwright() as pw:
        directory = Path(tmp)
        run(["node_modules/.bin/esbuild", "--bundle", "--jsx=automatic", "--loader=tsx",
             "--format=esm", f"--outfile={directory}/fixture.js"], input=SOURCE, text=True, check=True)
        browser = pw.chromium.launch(executable_path=which("chromium"), headless=True)
        for lang, width, view in [("ru", 320, "compact"), ("en", 1280, "informative")]:
            page = browser.new_page(viewport=dict(width=width, height=900))
            check(page, directory, lang, width, view)
            page.close()
        browser.close()
