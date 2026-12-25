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

    samples = [dict(id="sample-flood", trigger="MODERATION_FACT", fact_kind="FLOOD_THRESHOLD_EXCEEDED",
                    fact_count=8, notification_eligible=True),
               dict(id="sample-group-burst", trigger="MODERATION_FACT", fact_kind="GROUP_MESSAGE_BURST",
                    fact_count=8, notification_eligible=None),
               dict(id="sample-join", trigger="JOIN_OBSERVED", is_newcomer=True)]
    for sample in samples:
        sample.update(tenant_id=PROJECT, resource_id="group", event_type=sample["trigger"])

    def serve(route):
        path = urlparse(route.request.url).path
        if path.startswith("/app/assets/") or path == "/app/":
            return route.fulfill(path=dist / (path[5:] or "index.html"))
        calls.append(path)
        if path not in ("/v2/contracts/CR-09.rule.projection.v1", "/v2/contracts/CR-09.rule.draft.save.v1",
                        "/v2/contracts/CR-09.rule.preview.v1"):
            return route.abort()
        q = route.request.post_data_json
        if q["scope"].get("resource_id") == "second":
            assert path.endswith("projection.v1") and q["scope"]["tenant_id"] == PROJECT
            result = dict(tenant_id=PROJECT, resource_id="second", community_id="community", state_version=1,
                          permitted_actions=["rule.read"], rules=[], sample_events=[], audit_log=[],
                          resources=[dict(resource_id="second", name="Second group", resource_type="BASIC_GROUP")],
                          effects_emitted_count=0, durable_quota_used=0)
            return route.fulfill(json=dict(result=result, request_id=q["request_id"], correlation_id="fixture"))
        assert q["scope"] == dict(kind="TENANT", tenant_id=PROJECT, resource_id="group")
        if path.endswith("projection.v1"):
            result = dict(tenant_id=PROJECT, resource_id="group", community_id="community", state_version=1,
                          permitted_actions=["rule.read", "rule.draft", "rule.preview"], rules=rules,
                          resources=[dict(resource_id="group", name="Group", resource_type="SUPERGROUP")],
                          audit_log=[], sample_events=samples, effects_emitted_count=0, durable_quota_used=0)
        elif path.endswith("preview.v1"):
            key = rules[-1]["rule_id"]
            sample = {"newcomer": "sample-join", "burst": "sample-group-burst"}.get(key, "sample-flood")
            assert q["input"] == dict(rule_id=key, rule_version=1, sample_event_ids=[sample])
            # Stub the response only. Rule evaluation belongs to the runtime.
            result = dict(rule_id=key, version=1, state="DRAFT",
                          evaluation="NO_MATCH" if key == "burst" else "MATCH")
        else:
            assert route.request.headers["x-csrf-token"] == "fixture"
            spec = q["input"]["rule"]
            if spec["ruleId"] == "media":
                assert spec["actions"] == [dict(type="restrict", durationSeconds=600, dimension="sendMessages")]
            else:
                assert spec["actions"] == [dict(type="review")]
            assert spec["tenantId"] == PROJECT and spec["resourceId"] == "group"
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
    kind = dict(op="eq", field="fact.kind", value="FLOOD_THRESHOLD_EXCEEDED")
    template("warn")
    expect(get("simple-action-type-select")).to_have_value("warn")
    expect(get("simple-predicate-field-select-2")).to_have_value("fact.notificationEligible")
    expect(get("simple-predicate-value-input-2")).to_have_value("true")
    template("join")
    expect(get("join-scope")).to_contain_text("отдельно")
    expect(get("simple-trigger-select")).to_have_value("JOIN_OBSERVED")
    for name, trigger, predicate in [
        ("flood", "MODERATION_FACT", dict(op="all", args=[kind, dict(op="gt", field="fact.count", value=5)])),
        ("newcomer", "JOIN_OBSERVED", dict(op="eq", field="subject.isNewcomer", value=True)),
        ("burst", "MODERATION_FACT", dict(op="all", args=[dict(kind, value="GROUP_MESSAGE_BURST"), dict(op="gte", field="fact.count", value=9)])),
    ]:
        get("rules-select").select_option("__new__")
        get("simple-rule-id-input").fill(name)
        if name == "burst":
            get("simple-template").select_option(name)
            expect(get("surge-scope")).to_contain_text("Все авторы выбранной группы за 10 секунд")
            expect(get("burst-minimum").locator("option")).to_have_count(123)
            get("burst-minimum").select_option("9")
            get("apply-template").click()
            get("simple-action-type-select").select_option("warn")
            expect(save).to_be_disabled()
            get("simple-action-type-select").select_option("review")
        else:
            template(name)
        save.click()
        expect(get("rules-feedback")).to_be_visible()
        spec = rules[-1]["versions"][0]["spec"]
        assert spec["ruleId"] == name and spec["trigger"] == trigger and spec["predicate"] == predicate
        if name == "newcomer":
            expect(get("join-scope")).to_contain_text("неизвестной истории")
            get("preview-sample-checkbox-sample-join").check()
        elif name == "burst":
            expect(get("group-burst-scope")).to_contain_text("Минимум сообщений 9")
            expect(get("flood-scope")).to_have_count(0)
            get("preview-sample-checkbox-sample-group-burst").check()
        else:
            expect(get("flood-scope")).to_contain_text("не меньше 6")
            get("preview-sample-checkbox-sample-flood").check()
        get("rule-preview-run-btn").click()
        outcome = "NO_MATCH" if name == "burst" else "MATCH"
        expect(get("preview-event-result")).to_contain_text(" · " + outcome)
    expect(get("rule-group")).to_contain_text("Group")
    expect(get("rules-resource-select")).to_have_count(0)
    get("rules-select").select_option("__new__")
    get("simple-rule-id-input").fill("media")
    get("simple-predicate-field-select").select_option("event.contentType")
    get("simple-predicate-op-select").select_option("in")
    values = get("condition-list")
    for invalid in ["photo\nphoto", "a"*129, "photo\n", "\n".join(map(str, range(33)))]:
        values.fill(invalid)
        expect(save).to_be_disabled()
    values.fill("photo\nvideo")
    get("add-exception").click()
    get("simple-predicate-field-select-1").select_option("event.text")
    get("simple-predicate-op-select-1").select_option("in")
    get("condition-list-1").fill("пример\nобразец")
    action = get("simple-action-type-select")
    action.select_option("restrict")
    duration = get("simple-restrict-seconds-input")
    expect(save).to_be_disabled()
    for invalid in ["0", "1.5", "2592001", ""]:
        duration.fill(invalid)
        expect(save).to_be_disabled()
    for valid in ["1", "2592000"]:
        duration.fill(valid)
        expect(save).to_be_enabled()
    get("restrict-600").click()
    save.click()
    expect(get("rules-feedback")).to_be_visible()
    expect(duration).to_have_value("600")
    expect(get("condition-list-1")).to_have_value("пример\nобразец")
    assert rules[-1]["versions"][0]["spec"]["predicate"] == dict(op="all", args=[
        dict(op="all", args=[dict(op="in", field="event.contentType", value=["photo", "video"])]),
        dict(op="not", arg=dict(op="in", field="event.text", value=["пример", "образец"]))])
    action.select_option("warn")
    expect(duration).to_have_count(0)
    expect(get("reaction-scope")).to_contain_text("Предупредить")
    get("switch-group").click()
    expect(get("rule-group")).to_contain_text("Second group")
    expect(get("group-rule-row")).to_have_count(0)
    expect(get("condition-list")).to_have_count(0)
    expect(get("rules-readonly-notice")).to_be_visible()
    expected = ["projection", "draft.save", "projection"] + ["draft.save", "projection", "preview"] * 3
    expected += ["draft.save", "projection", "projection"]
    assert not errors and calls == ["/v2/contracts/CR-09.rule."+name+".v1" for name in expected], (errors, calls)
    print("PASS groups, exact lists, exceptions, reactions, duration, scoped filters, flood, newcomer, burst draft readback and mocked PREVIEW only")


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
import {useState} from "react";
function Harness() {
  const [group, setGroup] = useState("group");
  return <><button data-testid="switch-group" onClick={() => setGroup("second")}>Switch</button>
    <PersonalRuleEditor locale="ru" subjectId="actor" projectId="ft-project-fixture" resourceId={group}/></>;
}
createRoot(document.getElementById("root")!).render(<Harness/>);
""")
        run([which("npm") or "npm", "run", "build"], cwd=app, check=True)
        with sync_playwright() as api:
            chromium = api.chromium.launch(executable_path=which("chromium"))
            check(chromium, app / "dist")
            chromium.close()
