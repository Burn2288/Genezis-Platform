"""Run from mini-app after npm ci. Build the real screen in an isolated copy."""
from pathlib import Path
from shutil import copytree, copy2, which
from subprocess import run
from tempfile import TemporaryDirectory
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright


PROJECT = "ft-project-fixture"


def check(browser, dist):
    page = browser.new_page(viewport=dict(width=320, height=720))
    page.set_default_timeout(3500)
    page.context.add_cookies([dict(name="genezis_csrf", value="fixture", url="https://local.invalid")])
    calls, errors, rules = [], [], []
    page.on("pageerror", lambda e: errors.append(str(e)))

    def serve(route):
        path = urlparse(route.request.url).path
        if path.startswith("/app/assets/") or path == "/app/":
            return route.fulfill(path=dist / (path[5:] or "index.html"))
        calls.append(path)
        if path not in ("/v2/contracts/CR-09.rule.projection.v1", "/v2/contracts/CR-09.rule.draft.save.v1"):
            return route.abort()
        q = route.request.post_data_json
        assert q["scope"] == dict(kind="TENANT", tenant_id=PROJECT, resource_id="group")
        if path.endswith("projection.v1"):
            result = dict(tenant_id=PROJECT, resource_id="group", community_id="community", state_version=1,
                          permitted_actions=["rule.read", "rule.draft"], rules=rules,
                          resources=[dict(resource_id="group", name="Group", resource_type="SUPERGROUP")],
                          audit_log=[], sample_events=[], effects_emitted_count=0, durable_quota_used=0)
        else:
            assert route.request.headers["x-csrf-token"] == "fixture"
            spec = q["input"]["rule"]
            assert spec["trigger"] == "MESSAGE" and spec["actions"] == [dict(type="review")]
            key = spec["ruleId"]
            result = dict(rule_id=key, version=1, state="DRAFT", evaluation="NOT_EVALUATED")
            version = dict(rule_id=key, version=1, state="DRAFT", spec=spec, updated_by="actor",
                           saved_at="2026-01-01T00:00:00Z", rolled_back_from_version=None)
            rules.append(dict(rule_id=key, resource_id="group", current_version=1, latest_state="DRAFT",
                              published_version=None, versions=[version]))
        route.fulfill(json=dict(result=result, request_id=q["request_id"], correlation_id="fixture"))

    page.route("**/*", serve)
    page.goto("https://local.invalid/app/")
    get = page.get_by_test_id
    def template(name):
        get("simple-template").select_option(name)
        get("apply-template").click()

    save = get("rule-draft-save-btn")
    first = get("simple-predicate-value-input")
    template("spam")
    expect(get("condition-mode")).to_have_value("any")
    for suffix, value in [("", "http://"), ("-1", "https://"), ("-2", "t.me/")]:
        expect(get("simple-predicate-value-input"+suffix)).to_have_value(value)
    template("expression")
    expect(save).to_be_disabled()
    first.fill("я"*129)
    expect(save).to_be_disabled()
    first.fill("^тест[0-9]+$")
    expect(save).to_be_enabled()
    template("language")
    expect(save).to_be_disabled()
    first.fill("пример")
    get("add-phrase").click()
    get("simple-predicate-op-select-1").select_option("regex")
    get("simple-predicate-value-input-1").fill("^тест[0-9]+$")
    get("exclude-phrase").click()
    get("simple-predicate-value-input-2").fill("цитата")
    save.click()
    expect(get("rules-feedback")).to_be_visible()
    expect(get("simple-predicate-op-select-1")).to_have_value("regex")
    expect(get("simple-predicate-value-input-2")).to_have_value("цитата")
    assert rules[0]["versions"][0]["spec"]["predicate"] == dict(op="all", args=[
        dict(op="any", args=[dict(op="contains", field="event.text", value="пример"),
                             dict(op="regex", field="event.text", value="^тест[0-9]+$")]),
        dict(op="not", arg=dict(op="contains", field="event.text", value="цитата"))])
    assert not errors and calls == ["/v2/contracts/CR-09.rule."+name+".v1"
                                    for name in ("projection", "draft.save", "projection")], (errors, calls)
    print("PASS filter settings and draft readback only, no evaluation or publication")


if __name__ == "__main__":
    with TemporaryDirectory(dir=Path.cwd()) as tmp:
        app = Path(tmp)
        copytree("src", app / "src")
        for name in ("tsconfig.json", "vite.config.ts", "package.json"):
            copy2(name, app / name)
        (app / "index.html").write_text('<div id="root"></div><script type="module" src="/src/check.tsx"></script>')
        (app / "src/check.tsx").write_text("""
import {createRoot} from "react-dom/client";
import {PersonalRuleEditor} from "./screens/RulesView";
createRoot(document.getElementById("root")!).render(<PersonalRuleEditor
  locale="ru" subjectId="actor" projectId="ft-project-fixture" resourceId="group"/>);
""")
        run([which("npm") or "npm", "run", "build"], cwd=app, check=True)
        with sync_playwright() as api:
            chromium = api.chromium.launch(executable_path=which("chromium"))
            check(chromium, app / "dist")
            chromium.close()
