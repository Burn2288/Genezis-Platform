"""FUNCTIONAL_TEST against the assembled mini-app dist. All requests stay local."""
import os
from pathlib import Path
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright

DIST = Path(__file__).resolve().parents[1] / "dist"
ORIGIN = "https://local.invalid"
COMMANDS = "/v2/contracts/FT.commands.v1"
PROJECTION = "/v2/contracts/CR-08.moderation.projection.v1"
TARGET = dict(project_id="ft-project-test", binding_id="b1", resource_id="r1")
SCOPE = dict(tenant_id="ft-project-test", community_id="c", resource_id="r1")
NOW = "2026-01-01T00:00:00Z"
UNTIL = "2026-01-01T13:00:00Z"


def check(browser):
    context = browser.new_context(locale="ru-RU", service_workers="block", offline=True, timezone_id="UTC")
    context.add_cookies([dict(name="genezis_csrf", value="fixture", url=ORIGIN)])
    # Keep the network offline while letting the app use the intercepted contracts.
    context.add_init_script("Object.defineProperty(navigator, 'onLine', {get: () => true})")
    page = context.new_page()
    page.clock.set_fixed_time(NOW)
    page.set_default_timeout(5000)
    errors, writes, records = [], [], []
    page.on("pageerror", lambda error: errors.append(str(error)))
    confirmed = set()
    rechecks, operation_reads = [], []
    manual_rechecks = []
    manual_requested = False
    requested = False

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

        def ok(result, request_id=None):
            if not request_id and req.post_data:
                request_id = req.post_data_json.get("request_id", "test")
            return route.fulfill(json=dict(result=result, request_id=request_id or "test", correlation_id="fixture"))

        if "session.read" in path:
            return ok(dict(subject_id="test", session_id="test", role="member",
                           purpose="STANDARD", version=1, capability_version=1))
        if "home.context" in path:
            return ok(dict(projects=[]))
        if "FT.platform.admin" in path:
            return ok(dict(subject_id="test", global_owner=False, rights=[], spaces=[dict(kind="personal")]))
        if "FT.projects" in path:
            project = dict(project_id="ft-project-test", community_id="c", name="Проект", state="ACTIVE",
                           version=1, step="commands", resource_id=None, binding_id=None, links_stale=False)
            return ok(dict(version=1, selected_project_id="ft-project-test", projects=[project]))
        if "resource.read" in path:
            return ok(dict(items=[dict(resource_id="r1", community_id="c", name="Группа",
                                       provider_chat_id="-1001", is_administrator=True,
                                       resource_type="GROUP", state="VERIFIED")]))
        if "binding.list" in path:
            return ok(dict(items=[dict(primary_resource_id="r1", project_id="ft-project-test", bot_id="bot1",
                                       custody_receipt_id="fixture", binding_epoch=1, credential_epoch=1,
                                       binding_id="b1", binding_state="ACTIVE")]))
        if path == COMMANDS:
            body = req.post_data_json
            if body.get("op") == "recheck_manual_lift":
                assert manual_requested and not manual_rechecks and "lift" in operation_reads
                assert req.method == "POST" and req.headers["x-csrf-token"] == "fixture"
                key = body["idempotency_key"]
                assert isinstance(key, str) and key.strip()
                assert body == dict(op="recheck_manual_lift", project_id=TARGET["project_id"], resource_id="r1",
                                    restriction_id="measure", operation_id="lift",
                                    expected_version=2, idempotency_key=key)
                measure = records[0]
                assert measure["lift_operation_id"] == "lift" and NOW < measure["expires_at"]
                manual_rechecks.append(body)
                measure.update(lift_operation_id="manual-read", updated_at=NOW)
                return ok(dict(operation_id="manual-read", restriction_id="measure", version=2))
            if body.get("op") == "recheck_lift":
                assert requested and not rechecks and "old-lift" in operation_reads
                assert req.method == "POST" and req.headers["x-csrf-token"] == "fixture"
                key = body["idempotency_key"]
                assert isinstance(key, str) and key.strip()
                assert body == dict(op="recheck_lift", project_id=TARGET["project_id"], resource_id="r1",
                                    restriction_id="expired", operation_id="old-lift",
                                    expected_version=2, idempotency_key=key)
                rechecks.append(body)
                expired = next(record for record in records if record["id"] == body["restriction_id"])
                assert expired["lift_operation_id"] == body["operation_id"]
                expired.update(lift_operation_id="lift-read", updated_at=NOW)
                return route.fulfill(json=dict(correlation_id="fixture", result=dict(
                    operation_id="lift-read", restriction_id="expired", version=2)))
            assert body == dict(**TARGET, op="list")
            return ok(dict(**TARGET, commands=[], history=[], operations=[]))
        if not path.startswith(("/v2/contracts/CR-08.", "/v2/contracts/CR-10.")):
            return route.fulfill(status=403, json={})
        q = req.post_data_json
        assert q["scope"] == dict(kind="TENANT", tenant_id=SCOPE["tenant_id"], resource_id="r1")
        data = q["input"]
        if path == PROJECTION:
            group = dict(resource_id="r1", name="Группа", resource_type="SUPERGROUP",
                         policy_version=7, bot_is_admin=True, can_restrict_members=True)
            signal = dict(signal_id="signal", subject_id="member", resource_id="r1", version=1,
                          observed_at=NOW, provenance="test", source_event_id="evt", summary="Test",
                          kind="CONFIRMED_VIOLATION", evidence_basis="CONFIRMED_ABUSE_EVENT", violation_proved=True)
            effective = dict(subject_id="member", resource_id="r1", external_readback_state="UNKNOWN",
                             active_restriction_ids=[r["id"] for r in records if r["state"] == "IN_FORCE"])
            return ok(dict(**SCOPE, resource_policy_version=7, resources=[group], signals=[] if writes else [signal],
                           permitted_actions=["moderation.read", "moderation.signals.read", "moderation.restrict"],
                           restrictions=records, effective_subjects=[effective], audit_log=[], external_facts=[],
                           moderation_version=1))
        if path == "/v2/contracts/CR-10.operation.read.v1":
            op = data["operation_id"]
            operation_reads.append(op)
            if op == "lift-read":
                assert len(rechecks) == 1
                return ok(dict(operation_id=op, observed_at=NOW, state="CONFIRMED",
                               reason_code="TG_M04_NO_OVERRIDE_OBSERVED"))
            if op in ("old-apply", "old-lift"):
                return ok(dict(operation_id=op, observed_at="2025-12-30T12:00:00Z",
                               state="UNKNOWN" if op == "old-lift" else "CONFIRMED",
                               reason_code="TG_M04_UNVERIFIED" if op == "old-lift" else "TG_M04_MUTE_OBSERVED"))
            if op == "manual-read":
                assert len(manual_rechecks) == 1
                if op not in confirmed:
                    return ok(dict(operation_id=op, observed_at=NOW, state="UNKNOWN",
                                   reason_code="TG_M04_READBACK_PENDING"))
            else:
                assert op in writes
            reason = "TG_M04_MUTE_OBSERVED" if op == "apply" else "TG_M04_NO_OVERRIDE_OBSERVED"
            return ok(dict(operation_id=op, observed_at=NOW, state="CONFIRMED" if op in confirmed else "UNKNOWN",
                           reason_code=reason if op in confirmed else "TG_M04_UNVERIFIED"))
        assert req.headers["x-csrf-token"] == "fixture" and q["idempotency_key"]
        if path == "/v2/contracts/CR-08.restriction.apply.v1":
            assert not writes and q["expected_version"] == 7
            assert data == dict(resource_id="r1", subject_selector="member", cause="ABUSE", until=UNTIL, reason="Test reason")
            writes.append("apply")
            records.append(dict(id="measure", version=1, tenant_id=SCOPE["tenant_id"], resource_id="r1",
                                subject_id="member", cause="ABUSE", reason="Test reason", state="IN_FORCE",
                                created_at=NOW, expires_at=UNTIL, apply_operation_id="apply"))
        else:
            assert path == "/v2/contracts/CR-08.restriction.lift.v1"
            assert writes == ["apply"] and q["expected_version"] == 1
            assert data == dict(restriction_id="measure", reason="Reviewed")
            writes.append("lift")
            records[0].update(state="LIFTED", version=2, lift_operation_id="lift", updated_at=NOW)
        return ok(dict(restriction_id="measure", operation_id=writes[-1], version=len(writes), state=records[0]["state"]))

    context.route("**/*", serve)
    page.goto(ORIGIN + "/app/")

    def button(name):
        return page.get_by_role("button", name=name, exact=True)

    button("Проекты").click()
    page.locator(".ft-project-name").click()
    button("Открыть проект").click()
    page.get_by_label("Привязанная группа").select_option("b1")
    page.get_by_label("Управление группой").select_option(label="Модерация")
    get = page.get_by_test_id
    get("violation-row").click()
    get("violation-measure").select_option("ABUSE")
    get("measure-reason").fill("Test reason")
    get("measure-until").fill("2090-01-01T13:00")
    expect(get("measure-review")).to_be_disabled()
    get("measure-until").fill("2026-01-01T00:00:59")
    expect(get("measure-review")).to_be_disabled()
    get("measure-until").fill(UNTIL[:16])
    get("measure-review").click()
    get("measure-apply").click()

    def verify(card, op, success):
        check = card.get_by_role("button", name="Проверить операцию").last
        status = check.locator("..").get_by_role("status")
        expect(status).to_contain_text("Исход неизвестен")
        expect(status).not_to_contain_text(success)
        if op == "manual-read":
            expect(status).to_contain_text("Отсутствие индивидуального ограничения в Telegram не подтверждено")
        confirmed.add(op)
        check.click()
        expect(status).to_contain_text(success)

    expect(get("measure-result")).to_contain_text("Запись ограничения проверена")
    expect(get("violation-row")).to_have_count(0)
    verify(get("measure-result"), "apply", "Проверка в Telegram подтвердила ограничение")
    get("restriction-row").click()
    get("lift-reason").fill("Reviewed")
    get("lift-review").click()
    get("lift-confirm").click()
    expect(get("lift-result")).to_contain_text("Снято в GENEZIS")
    card = get("restriction-review")
    success = "подтвердил отсутствие индивидуального ограничения"
    expect(card).to_contain_text("Исход неизвестен")
    expect(card).not_to_contain_text(success)
    expect(get("recheck-lift")).to_have_count(0)
    manual = get("recheck-manual-lift")
    expect(manual).to_be_enabled()
    assert not manual_rechecks and writes == ["apply", "lift"]
    manual_requested = True
    manual.click()
    # The receipt alone must not confirm the lift. Wait for the new operation.
    expect(card).to_contain_text("Ожидается проверка в Telegram")
    verify(card, "manual-read", success)
    assert len(manual_rechecks) == 1 and operation_reads.count("manual-read") >= 2
    assert writes == ["apply", "lift"] and not rechecks

    # Previously lifted before expiry. Only a new observation can confirm its outcome.
    records.append(dict(records[0], id="expired", created_at="2025-12-30T10:00:00Z",
                        updated_at="2025-12-30T11:00:00Z", expires_at="2025-12-31T10:00:00Z",
                        apply_operation_id="old-apply", lift_operation_id="old-lift"))
    get("violations-refresh").click()
    get("restriction-row").filter(has_text="expired").click()
    expect(manual).to_have_count(0)
    expect(card).to_contain_text("Исход неизвестен")
    expect(card).not_to_contain_text(success)
    expect(get("lift-review")).to_have_count(0)
    recheck = card.get_by_role("button", name="Сверить с Telegram", exact=True)
    expect(recheck).to_be_enabled()
    assert not rechecks
    requested = True
    recheck.click()
    expect(card).to_contain_text(success)
    assert len(rechecks) == 1 and "lift-read" in operation_reads
    assert len(manual_rechecks) == 1
    assert writes == ["apply", "lift"] and not errors, errors
    context.close()


if __name__ == "__main__":
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(executable_path=os.environ["FT_BROWSER"])
        try:
            check(browser)
        finally:
            browser.close()
