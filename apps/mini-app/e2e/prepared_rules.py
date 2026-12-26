"""Offline smoke for the assembled mini-app dist. FT_BROWSER may point to Edge."""
import json
import os
from pathlib import Path
from shutil import which
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright

DIST = Path(__file__).resolve().parents[1] / "dist"
BASE = "https://local.invalid/app/"
PROJECT = "ft-project-fixture"
RULE = "prepared-filter"
PHRASE = "проверочная фраза"


def check(browser):
    context = browser.new_context(locale="ru-RU", offline=True, service_workers="block")
    context.add_init_script("Object.defineProperty(navigator, 'onLine', {get: () => true})")
    context.add_cookies([dict(name="genezis_csrf", value="fixture", url=BASE)])
    page = context.new_page()
    page.set_default_timeout(6000)
    errors, rule_calls = [], []
    page.on("pageerror", lambda error: errors.append(str(error)))
    connected = False
    project = dict(project_id=PROJECT, community_id="community", name="Клуб", state="ACTIVE", version=1)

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

        def ok(**result):
            return route.fulfill(json=dict(result=result, request_id=q.get("request_id", "test"),
                                           correlation_id="fixture"))

        if "session.read" in path:
            return ok(subject_id="actor", session_id="fixture", role="member", purpose="STANDARD",
                      version=1, capability_version=1)
        if "preferences.read" in path:
            return ok(locale="ru", reduced_motion=True, version=1)
        if "FT.platform.admin" in path:
            return ok(subject_id="actor", global_owner=False, rights=[], spaces=[dict(kind="personal")])
        if "home.context" in path:
            return ok(subject_id="actor", active_project_id=PROJECT, active_community_id="community",
                      projects=[dict(project, presentation_role="OWNER", default_locale="ru")])
        if "home.read" in path:
            return ok(community_id="community", name="Клуб", description="", publication_state="UNCONFIGURED",
                      actions=[], grant=dict(state="NONE"), observation="UNKNOWN", permitted_actions=[])
        if path.endswith("/FT.projects.v1"):
            assert q in (dict(op="list"), dict(op="activate", project_id=PROJECT, expected_version=1))
            entry = dict(project, step="resource", resource_id=None, binding_id=None, links_stale=False,
                         connection_assurance="DEVICE_ED25519_V1", authority_version=1,
                         pending_connection_count=int(not connected), primary_connection_pending=not connected)
            return ok(version=1, selected_project_id=PROJECT, projects=[entry])
        if "resource.read" in path:
            return ok(items=[dict(resource_id="group", community_id="community", name="Новая группа",
                                  resource_type="GROUP", role="PRIMARY", version=2, state="VERIFIED",
                                  is_administrator=True, can_invite_users=True, evidence_id="verified",
                                  provider_chat_id="-123")] if connected else [])
        if "binding.list" in path:
            return ok(items=[dict(project_id=PROJECT, binding_id="binding", primary_resource_id="group",
                                  binding_state="ACTIVE", version=2, bot_id="9", binding_epoch=1,
                                  credential_epoch=1, custody_receipt_id="fixture")] if connected else [])
        if "custody.status" in path:
            return ok(receipts=[])
        if path.endswith("/FT.commands.v1"):
            assert q == dict(op="list", project_id=PROJECT, binding_id="binding", resource_id="group")
            return ok(project_id=PROJECT, binding_id="binding", resource_id="group",
                      commands=[], history=[], operations=[])
        if "/CR-09." in path:
            rule_calls.append(path)
            assert connected and path == "/v2/contracts/CR-09.rule.projection.v1"
            assert q["scope"] == dict(kind="TENANT", tenant_id=PROJECT, resource_id="group")
            return ok(tenant_id=PROJECT, resource_id="group", community_id="community", state_version=1,
                      permitted_actions=["rule.read", "rule.draft", "rule.preview"], rules=[],
                      resources=[dict(resource_id="group", name="Новая группа", resource_type="SUPERGROUP")],
                      audit_log=[], sample_events=[], effects_emitted_count=0, durable_quota_used=0)
        return route.fulfill(status=403, json={})

    context.route("**/*", serve)
    page.goto(BASE)
    get = page.get_by_test_id
    project_row = page.locator(".ft-project-name")
    prepare = page.get_by_text("Подготовить правила", exact=True)
    back = page.get_by_role("button", name="← Все проекты", exact=True)
    project_row.click()
    prepare.click()
    get("simple-template").select_option("language")
    get("apply-template").click()
    get("simple-rule-id-input").fill(RULE)
    get("simple-predicate-value-input").fill(PHRASE)
    get("prepared-rule-save").click()
    expect(get("prepared-rule-open")).to_be_visible()

    back.click()
    expect(get("local-rule-preparation")).to_have_count(0)
    project_row.click()
    prepare.click()
    get("prepared-rule-open").click()
    expect(get("simple-rule-id-input")).to_have_value(RULE)
    expect(get("simple-predicate-value-input")).to_have_value(PHRASE)
    assert not rule_calls

    back.click()
    expect(project_row).to_be_visible()
    connected = True
    project_row.click()
    page.get_by_role("button", name="Перейти к командам").click()
    page.get_by_label("Привязанная группа").select_option("binding")
    page.get_by_label("Управление группой").select_option("rules")
    expect(get("rule-group")).to_contain_text("Новая группа")
    expect(get("rules-select")).to_have_value("__new__")
    picker = get("prepared-rule-picker")
    expect(picker).to_be_visible()
    # A single saved draft may be offered in a select or directly as a row.
    choices = picker.locator("select").or_(page.locator('select[data-testid="prepared-rule-picker"]'))
    if choices.count():
        choices.select_option(index=choices.locator("option").count() - 1)
    get("prepared-rule-pick").click()
    expect(get("rule-draft-save-btn")).to_be_enabled()
    get("editor-mode-advanced-btn").click()
    spec = json.loads(get("advanced-json-textarea").input_value())
    assert (spec["ruleId"], spec["tenantId"], spec["resourceId"], spec["version"]) == (RULE, PROJECT, "group", 1)
    assert spec["predicate"] == dict(op="contains", field="event.text", value=PHRASE)
    assert spec["actions"] == [dict(type="review")]
    page.wait_for_load_state("networkidle")
    assert rule_calls and set(rule_calls) == {"/v2/contracts/CR-09.rule.projection.v1"} and not errors, (rule_calls, errors)
    context.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=os.getenv("FT_BROWSER") or which("chromium"))
        try:
            check(browser)
        finally:
            browser.close()
