"""F-12.12 FUNCTIONAL_TEST. Separate offline owner and reviewer contexts, local dist."""
import os
from pathlib import Path
from time import time
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright

DIST = Path(__file__).resolve().parents[1] / "dist"
BASE = "https://local.invalid/app/"
SOURCE, DEST = "ft-project-source", "ft-project-destination"
BOT = "999000111"
PROJECTS = [dict(project_id=t, community_id="community-" + t, name=name, state="ACTIVE",
                 version=1, step="resource", resource_id=None, binding_id=None, links_stale=False,
                 connection_assurance="DEVICE_ED25519_V1", authority_version=1)
            for t, name in [(SOURCE, "Источник"), (DEST, "Назначение")]]


def check(browser):
    errors, completed = [], []

    def stage(activate):
        project = PROJECTS[int(activate)]
        tenant, community = project["project_id"], project["community_id"]
        command = "CR-01.binding.activate.v1" if activate else "CR-01.binding.transfer.v1"
        binding, version = ("new", 1) if activate else ("old", 3)
        scope = dict(kind="TENANT", tenant_id=tenant)
        payload = (dict(binding_id=binding, intent="BINDING", verification_id="verified") if activate
                   else dict(binding_id=binding, target_tenant_id=DEST))
        proof, approval = "proof-" + binding, "approval-" + binding
        expires = int(time()) + 300
        review = dict(tenant=tenant, command=command, bindingId=binding, version=version,
                      approvalId=approval, intentId="intent-" + binding, expiresAtMs=expires * 1000,
                      botId=BOT, sourceTenant=SOURCE, destinationTenant=DEST, state="PENDING")
        events = []
        request = None

        def open_as(actor):
            owner = actor == "owner"
            context = browser.new_context(locale="ru-RU", offline=True, service_workers="block")
            context.add_init_script("Object.defineProperty(navigator, 'onLine', {get: () => true})")
            context.add_cookies([dict(name="genezis_csrf", value="fixture", url=BASE)])
            page = context.new_page()
            page.set_default_timeout(6000)
            page.on("pageerror", lambda error: errors.append(str(error)))

            def serve(route):
                nonlocal request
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
                op = q.get("op")
                contract = path.split("/")[-1]

                def ok(**result):
                    return route.fulfill(json=dict(request_id=q.get("request_id", "test"),
                                                   correlation_id="fixture", result=result))

                if "session.read" in path:
                    return ok(subject_id=actor, session_id="session-" + actor, role="member",
                              purpose="STANDARD", version=1, capability_version=1)
                if "preferences.read" in path:
                    return ok(locale="ru", reduced_motion=True, version=1)
                if "FT.platform.admin" in path:
                    return ok(subject_id=actor, global_owner=False, rights=[], spaces=[dict(kind="personal")])
                if "home.context" in path:
                    return ok(subject_id=actor, active_project_id=tenant, active_community_id=community,
                              projects=[dict(project, presentation_role="OWNER" if owner else "MEMBER",
                                             default_locale="ru")])
                if "home.read" in path:
                    return ok(community_id=community, name=project["name"], description="", publication_state="PUBLISHED",
                              actions=[], grant=dict(state="ACTIVE"), observation="UNKNOWN", permitted_actions=[])
                if contract == "FT.projects.v1":
                    workspace = dict(version=1, selected_project_id=tenant if owner else None,
                                     projects=PROJECTS if owner else [])
                    if op == "list":
                        return ok(**workspace)
                    assert q["project_id"] == tenant
                    if owner:
                        assert op == "activate" and q["expected_version"] == 1
                        return ok(**workspace, project_id=tenant, activation_operation_id="setup")
                    if op == "owner_enter":
                        return ok(project_id=tenant)
                    assert op == "owner_options"
                    return ok(project_id=tenant, actor=actor, grants=[], pending=[], review_available=True,
                              binding_reviews=[review] if events[-1] == "prove" else [])
                if "project.read" in path:
                    return ok(**project, resource_setup=None)
                if "resource.read" in path:
                    return ok(items=[dict(resource_id="group", community_id=community, resource_type="GROUP",
                                          role="PRIMARY", version=1, state="VERIFIED", name="Группа",
                                          is_administrator=True, can_invite_users=True, evidence_id="verified")])
                if "custody.status" in path:
                    return ok(receipts=[])
                if "binding.list" in path:
                    return ok(items=[dict(project_id=tenant, binding_id=binding, bot_id=BOT, version=version,
                                          primary_resource_id="group", transfer_pending=activate,
                                          binding_state="STAGED" if activate else "ACTIVE")])
                if not contract.startswith(("CR-14.", "CR-01.binding.")):
                    return route.fulfill(status=403, json={})
                assert req.method == "POST" and req.headers["x-csrf-token"] == "fixture"
                assert q["request_id"] and q["scope"] == scope
                data = q["input"]
                if contract == "CR-14.assurance.establish.v1":
                    assert owner and data["command_id"] == command
                    if data["op"] == "confirm":
                        assert not events
                        request = data["request"]
                        assert request["scope"] == scope and request["input"] == payload
                        assert request["expected_version"] == version and request["idempotency_key"]
                        events.append("confirm")
                        return ok(intent_id=review["intentId"], challenge_id=binding,
                                  next_action="PROVE", expires_at=expires)
                    assert events == ["confirm"] and data["op"] == "prove" and data["request"] == request
                    assert data["challenge_id"] == binding and data["factor_id"] == "fixture"
                    assert data["credential"] == "fixture-owner"
                    events.append("prove")
                    return ok(intent_id=review["intentId"], state="ACTIVE", next_action="APPROVE",
                              approval_status="PENDING", approval_id=approval, proof_id=proof,
                              reference_id=proof, expires_at=expires)
                if contract == "CR-14.assurance.approve.v1":
                    assert not owner and events == ["confirm", "prove"]
                    assert data == dict(op="approve", approval_id=approval, credential="fixture-reviewer")
                    events.append("approve")
                    return ok(approval_id=approval, state="APPROVED", next_action="PROCEED")
                assert owner and contract == command and events == ["confirm", "prove", "approve"]
                assert q == dict(request, security_references=dict(proof_id=proof, approval_ids=[approval]))
                events.append("execute")
                completed.append(command)
                if activate:
                    return ok(operation_id="activate", binding_id="new", intent="BINDING", state="ACTIVE", version=2)
                return ok(operation_id="transfer", binding_id="new", state="STAGED", version=1, source_version=4)

            context.route("**/*", serve)
            page.goto(BASE + ("setup" if owner else "workspace"))
            return page

        def click(page, name):
            page.get_by_role("button", name=name, exact=True).click()

        owner = open_as("owner")
        owner.get_by_test_id("setup-open-connection").click()
        if activate:
            expect(owner.get_by_text("Ожидается принятие переноса.", exact=False)).to_be_visible()
            click(owner, "Принять перенос")
        else:
            click(owner, "Перенести привязку")
            owner.get_by_label("Целевой проект").select_option(DEST)
            click(owner, "Подтвердить выбор")
        owner.get_by_label("Идентификатор фактора").fill("fixture")
        owner.get_by_label("Подтверждение фактора").fill("fixture-owner")
        click(owner, "Запросить согласование")
        expect(owner.get_by_text(approval, exact=True)).to_be_visible()

        reviewer = open_as("reviewer")
        reviewer.locator("summary").filter(has_text="Передача владения и перенос ботов").click()
        click(reviewer, "Открыть раздел передачи")
        card = reviewer.get_by_role("listitem").filter(has_text=BOT)
        for value in (SOURCE, DEST, binding):
            expect(card).to_contain_text(value)
        click(reviewer, "Проверить заявку перед одобрением")
        reviewer.get_by_label("Подтверждение фактора").fill("fixture-reviewer")
        click(reviewer, "Одобрить активацию" if activate else "Одобрить перенос")
        expect(reviewer.get_by_text("Заявка по привязке бота одобрена.")).to_be_visible()
        click(owner, "Активировать" if activate else "Выполнить перенос")
        message = "Перенос принят. Привязка активна." if activate else "Исходная привязка отключена."
        expect(owner.get_by_text(message, exact=False)).to_be_visible()
        assert events == ["confirm", "prove", "approve", "execute"]
        reviewer.context.close()
        owner.context.close()

    stage(False)
    assert completed == ["CR-01.binding.transfer.v1"]
    stage(True)
    assert completed == ["CR-01.binding.transfer.v1", "CR-01.binding.activate.v1"]
    assert not errors, errors


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=os.environ["FT_BROWSER"])
        try:
            check(browser)
        finally:
            browser.close()
