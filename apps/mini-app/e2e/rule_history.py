"""Run from mini-app after npm ci. Build the real screen in an isolated copy."""
from time import time
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
from json import dumps, loads
from pathlib import Path
from shutil import copytree, copy2, which
from subprocess import run
from tempfile import TemporaryDirectory
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright


PROJECT = "ft-project-fixture"


def rule(key):
    versions = []
    for version, state in [(1, "PUBLISHED"), (2, "DRAFT")]:
        spec = dict(ruleId=key, tenantId=PROJECT, resourceId="group", version=version,
                    enabled=True, trigger="MESSAGE", limitsVersion=2, priority=version * 10,
                    predicate=dict(op="contains", field="event.text", value="link" if version == 1 else "other"),
                    actions=[dict(type="review")])
        versions.append(dict(rule_id=key, version=version, state=state, spec=spec,
                             saved_at="2026-01-01T00:00:00Z", updated_by="actor", rolled_back_from_version=None))
    return dict(rule_id=key, resource_id="group", current_version=2, published_version=1,
                latest_state="DRAFT", versions=versions)


def check(browser, dist):
    page = browser.new_page(viewport=dict(width=320, height=720))
    page.set_default_timeout(3500)
    page.context.add_cookies([dict(name="genezis_csrf", value="fixture", url="https://local.invalid")])
    calls, errors = [], []
    first, second = rule("first"), rule("second")
    kind = "TELEGRAM_MEMBERSHIP_PRESENT"
    for v in second["versions"]:
        v["spec"].update(trigger="MODERATION_FACT", predicate=dict(op="gte", field="fact.count", value=1))
    second["matches"] = [dict(version=1, fact_kind=kind, at="2026-01-02T01:02:03Z", planned_actions=2)]
    disable = "CR-09.rule.disable.v1"
    rollback = "CR-09.rule.rollback.v1"
    publish = "CR-09.rule.publish.v1"
    connection = "FT.connection.v1"
    targets = {2: disable, 3: rollback, 6: publish}
    challenge = []
    page.on("pageerror", lambda e: errors.append(str(e)))

    def serve(route):
        path = urlparse(route.request.url).path
        if path.startswith("/app/assets/") or path == "/app/":
            return route.fulfill(path=dist / (path[5:] or "index.html"))
        calls.append(path)
        q = route.request.post_data_json
        command = path.split("/")[-1]
        if command == "CR-09.rule.draft.save.v1":
            base = second["current_version"]
            assert base in (4, 5)
            assert q["expected_version"] == base and q["input"]["write_mode"] == "UPDATE"
            assert q["scope"] == dict(kind="TENANT", tenant_id=PROJECT, resource_id="group")
            assert route.request.headers["x-csrf-token"] == "fixture" and q["idempotency_key"]
            prior = second["versions"][-1]
            if base == 4:
                condition = dict(op="all", args=[prior["spec"]["predicate"],
                              dict(op="not", arg=dict(op="eq", field="fact.kind", value=kind))])
                spec = dict(prior["spec"], version=base+1, predicate=condition)
            else:
                condition = dict(op="all", args=[*prior["spec"]["predicate"]["args"],
                                 dict(op="eq", field="fact.notificationEligible", value=True)])
                spec = dict(prior["spec"], version=6, predicate=condition, priority=75,
                            actions=[dict(type="review"), dict(type="warn")])
            assert q["input"]["rule"] == spec and second["published_version"] == 4
            second["versions"].append(dict(prior, state="DRAFT", version=base+1, spec=spec, rolled_back_from_version=None))
            second.update(current_version=base+1, latest_state="DRAFT")
            result = dict(rule_id="second", version=base+1, state="DRAFT", evaluation="NOT_EVALUATED")
            return route.fulfill(json=dict(result=result, request_id=q["request_id"], correlation_id="fixture"))
        if command == connection or command in targets.values():
            current = second["current_version"]
            intent = targets[current]
            assert route.request.headers["x-csrf-token"] == "fixture"
            if command == connection:
                assert q["command_id"] == intent
                req = q["request"]
                assert req["scope"] == dict(kind="TENANT", tenant_id=PROJECT, resource_id="group")
                assert req["expected_version"] == current and "security_references" not in req
                assert req["input"] == dict(rule_id="second", rule_version=1 if intent == rollback else current)
                assert req["request_id"] and req["idempotency_key"]
                cid = "challenge-" + str(current)
                if q["op"] == "confirm":
                    if challenge:
                        assert q["public_key"] == challenge[0]["public_key"]
                    challenge.append(q)
                    result = dict(challenge_id=cid, enrolling=current == 2, expires_at=int(time())+90)
                else:
                    assert q["op"] == "prove" and q["challenge_id"] == cid
                    assert req == challenge[-1]["request"] and q["public_key"] == challenge[-1]["public_key"]
                    key = Ed25519PublicKey.from_public_bytes(bytes.fromhex(q["public_key"]))
                    key.verify(bytes.fromhex(q["signature"]), ("GENEZIS-FT-CONNECTION-V1\n"+cid).encode())
                    result = dict(proof_id="ftc-fixture-"+intent, expires_at=int(time())+90)
                return route.fulfill(json=dict(result=result, correlation_id="fixture"))
            assert command == intent
            assert q == dict(challenge[-1]["request"], security_references=dict(proof_id="ftc-fixture-"+intent))
            if command == publish:
                prior = second["versions"][-1]
                second["versions"].append(dict(prior, state="PUBLISHED", version=7,
                                                spec=dict(prior["spec"], version=7)))
                second.update(current_version=7, published_version=7, latest_state="PUBLISHED")
                result = dict(rule_id="second", version=7, state="PUBLISHED", evaluation="NOT_EVALUATED")
            elif command == rollback:
                assert q["scope"] == dict(kind="TENANT", tenant_id=PROJECT, resource_id="group")
                assert q["expected_version"] == 3 and q["security_references"] == dict(proof_id="ftc-fixture-"+rollback)
                assert q["input"] == dict(rule_id="second", rule_version=1)
                previous = second["versions"][0]
                second["versions"].append(dict(previous, version=4, rolled_back_from_version=1,
                                               spec=dict(previous["spec"], version=4)))
                second.update(current_version=4, published_version=4, latest_state="PUBLISHED")
                result = dict(rule_id="second", version=4, state="PUBLISHED", evaluation="NOT_EVALUATED")
            else:
                assert command == disable and second["current_version"] == 2
                assert q["scope"] == dict(kind="TENANT", tenant_id=PROJECT, resource_id="group")
                assert q["input"] == dict(rule_id="second", rule_version=2)
                assert q["expected_version"] == 2 and q["security_references"] == dict(proof_id="ftc-fixture-"+disable)
                previous = second["versions"][-1]
                second["versions"].append(dict(previous, state="DISABLED", version=3,
                                               spec=dict(previous["spec"], enabled=False, version=3)))
                second.update(current_version=3, published_version=None, latest_state="DISABLED")
                result = dict(rule_id="second", version=3, state="DISABLED", evaluation="NOT_EVALUATED")
            return route.fulfill(json=dict(result=result, request_id=q["request_id"], correlation_id="fixture"))
        assert command in ("CR-09.rule.projection.v1", "CR-09.rule.preview.v1")
        assert q["scope"] == dict(kind="TENANT", tenant_id=PROJECT, resource_id="group")
        if path.endswith("projection.v1"):
            grants = ["rule.read", "rule.preview", "rule.disable"]
            if second["current_version"] >= 3:
                grants += ["rule.publish", "rule.rollback", "rule.draft"]
            if len(calls) >= 20:
                grants = ["rule.read"]
            common = dict(tenant_id=PROJECT, resource_id="group")
            samples = [dict(**common, id=key, trigger="MODERATION_FACT", event_type="MODERATION_FACT",
                            fact_kind="FLOOD_THRESHOLD_EXCEEDED", fact_count=n, notification_eligible=True)
                       for key, n in (("other", 6), ("link", 8))]
            audit = [dict(**common, id=key, rule_id=key, version=2, actor_id="actor", at="2026-01-01",
                          command_id="CR-09.rule.draft.save.v1", outcome_state="DRAFT", summary="audit-"+key)
                     for key in ("first", "second")]
            result = dict(**common, community_id="community", state_version=2, permitted_actions=grants,
                          resources=[dict(resource_id="group", name="Group", resource_type="SUPERGROUP")],
                          rules=[first, second], audit_log=audit, sample_events=samples,
                          effects_emitted_count=0, durable_quota_used=0)
        else:
            version = 6 if second["current_version"] == 6 else 1
            assert q["input"] == dict(rule_id="second", rule_version=version, sample_event_ids=["link"])
            assert "idempotency_key" not in q
            result = dict(rule_id="second", version=version, state="DRAFT" if version == 6 else "PUBLISHED", evaluation="MATCH")
        route.fulfill(json=dict(result=result, request_id=q["request_id"], correlation_id="fixture"))

    page.route("**/*", serve)
    page.goto("https://local.invalid/app/")
    get = page.get_by_test_id
    expect(get("group-rule-row")).to_have_count(2)
    expect(get("rule-matches")).to_contain_text("недоступна")
    get("group-rule-row").last.click()
    expect(get("match-entry")).to_contain_text("v1 · 2026-01-02T01:02:03Z")
    expect(get("match-entry")).to_contain_text("Запланировано действий · 2")
    get("match-version").select_option("1")
    expect(get("match-version").locator("option")).to_have_count(2)
    expect(page.get_by_text("audit-first")).to_have_count(0)
    expect(page.get_by_text("audit-second")).to_be_visible()
    old = get("rule-history-row-second-v1")
    old.locator("summary").click()
    expect(old.locator("pre")).to_contain_text('"priority": 10')
    get("preview-version").select_option("1")
    get("preview-sample-checkbox-link").check()
    expect(get("preview-sample-checkbox-other")).not_to_be_checked()
    get("rule-preview-run-btn").click()
    expect(get("preview-event-result")).to_contain_text("second · v1 · link · MATCH")
    expect(get("simple-priority-input")).to_have_value("20")
    get("preview-sample-checkbox-other").check()
    expect(get("preview-event-result")).to_have_count(0)
    expect(get("match-entry")).to_have_count(1)
    expect(get("disable-impact")).to_contain_text("версия v1")
    expect(get("rule-disable-btn")).to_be_disabled()
    expect(get("rule-stepup-proof-input")).to_have_count(0)
    get("rule-stepup-proof-btn").click()
    expect(get("confirm-disable")).to_be_visible()
    expect(get("rule-disable-btn")).to_be_disabled()
    get("confirm-disable").check()
    get("rule-disable-btn").click()
    expect(get("rule-history-row-second-v3")).to_be_visible()
    expect(get("rule-published-version")).to_contain_text("—")
    expect(get("rule-disable-btn")).to_have_count(0)
    expect(get("match-entry")).to_have_count(1)
    get("rule-stepup-intent-select").select_option(rollback)
    expect(get("rule-stepup-proof-btn")).to_be_disabled()
    expect(get("rollback-source").locator("option")).to_have_count(2)
    get("rollback-source").select_option("1")
    get("rule-stepup-proof-btn").click()
    restore = get("rule-rollback-btn-second-v1")
    expect(get("confirm-rollback")).to_be_visible()
    expect(restore).to_be_disabled()
    get("confirm-rollback").check()
    restore.click()
    expect(get("rule-history-row-second-v4")).to_be_visible()
    expect(get("rule-published-version")).to_contain_text("v4")
    expect(get("rule-history-row-second-v3")).to_be_visible()
    expect(get("simple-priority-input")).to_have_value("10")
    get("review-match").locator("summary").click()
    expect(get("review-match")).to_contain_text(kind)
    get("prepare-exception").click()
    expect(get("simple-predicate-value-input-1")).to_have_value(kind)
    expect(get("rule-stepup-proof-btn")).to_have_count(0)
    get("rule-draft-save-btn").click()
    expect(get("rule-history-row-second-v5")).to_be_visible()
    expect(get("rule-published-version")).to_contain_text("v4")
    expect(get("match-entry")).to_have_count(1)
    get("editor-mode-advanced-btn").click()
    editor = get("advanced-json-textarea")
    original = loads(editor.input_value())
    editor.fill("{")
    expect(get("advanced-json-error")).to_be_visible()
    expect(get("rule-draft-save-btn")).to_be_disabled()
    get("advanced-reset").click()
    assert loads(editor.input_value()) == original
    editor.fill(dumps(dict(original, resourceId="foreign")))
    expect(get("rule-draft-save-btn")).to_be_disabled()
    editor.fill(dumps(dict(original, priority=75)))
    get("editor-mode-advanced-btn").click()
    assert loads(editor.input_value())["priority"] == 75
    get("toggle-warning").click()
    get("require-eligibility").click()
    expect(get("eligibility-present")).to_be_visible()
    get("toggle-warning").click()
    assert loads(editor.input_value())["actions"] == [dict(type="review")]
    get("toggle-warning").click()
    get("advanced-apply-json-btn").click()
    get("rule-draft-save-btn").click()
    expect(get("rule-history-row-second-v6")).to_be_visible()
    assert loads(editor.input_value()) == second["versions"][-1]["spec"]
    expect(get("rule-published-version")).to_contain_text("v4")
    get("preview-sample-checkbox-link").check()
    get("rule-preview-run-btn").click()
    expect(get("preview-event-result")).to_contain_text("second · v6 · link · MATCH")
    expect(get("preview-warning")).to_contain_text("ничего не отправляет")
    get("rule-stepup-intent-select").select_option(publish)
    get("rule-stepup-proof-btn").click()
    get("rule-publish-btn").click()
    expect(get("rule-history-row-second-v7")).to_be_visible()
    expect(get("rule-published-version")).to_contain_text("v7")
    get("rules-refresh-btn").click()
    expect(get("rule-validation")).to_contain_text("Нет права")
    expect(get("rule-preview-run-btn")).to_be_disabled()
    expect(get("toggle-warning")).to_be_disabled()
    expected = ["CR-09.rule.projection.v1", "CR-09.rule.preview.v1", connection, connection, disable,
                "CR-09.rule.projection.v1", connection, connection, rollback,
                "CR-09.rule.projection.v1", "CR-09.rule.draft.save.v1",
                "CR-09.rule.projection.v1", "CR-09.rule.draft.save.v1", "CR-09.rule.projection.v1",
                "CR-09.rule.preview.v1", connection, connection, publish,
                "CR-09.rule.projection.v1", "CR-09.rule.projection.v1"]
    assert not errors and calls == ["/v2/contracts/"+name for name in expected], (errors, calls)
    print("PASS scoped history, preview isolation, device signatures, publication, disable, rollback, false-positive correction and advanced warning readback without sends (mock API)")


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
