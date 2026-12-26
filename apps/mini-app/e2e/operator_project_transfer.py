"""FUNCTIONAL_TEST: isolated operator UI, three synthetic actors, local contract replies only."""
import os
from pathlib import Path
from time import time
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright

DIST = Path(__file__).resolve().parents[1] / "dist"
BASE = "https://local.invalid/app/"
PROJECT, COMMUNITY = "ft-project-club", "fixture-community"
OWNER, REVIEWER, RECIPIENT = "fixture-owner", "fixture-reviewer", "fixture-recipient"
OFFER, ACCEPT = "CR-12.owner.transfer.v1", "CR-12.owner.transfer.accept.v1"
SCOPE = dict(kind="TENANT", tenant_id=PROJECT)


def check(browser):
    contexts, errors, events = [], [], []
    intents = {}
    expires = int(time()) + 300
    common = dict(tenant=PROJECT, owner=OWNER, recipient=RECIPIENT, permitted=True,
                  ownerName=OWNER, recipientName=RECIPIENT, projectName="Клуб", expiresAtMs=expires * 1000)

    def open_as(actor):
        context = browser.new_context(locale="ru-RU", offline=True, service_workers="block")
        contexts.append(context)
        context.add_init_script("Object.defineProperty(navigator, 'onLine', {get: () => true})")
        context.add_cookies([dict(name="genezis_csrf", value="fixture", url=BASE)])
        page = context.new_page()
        page.set_default_timeout(6000)
        page.on("pageerror", lambda error: errors.append(str(error)))
        entered = False
        command = OFFER if actor == OWNER else ACCEPT
        payload = dict(recipient_selector=RECIPIENT) if actor == OWNER else dict(transfer_id="transfer")
        proof = "proof-" + actor

        def serve(route):
            nonlocal entered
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
            owner = RECIPIENT if "accepted" in events else OWNER
            project = dict(project_id=PROJECT, community_id=COMMUNITY, name="Клуб", state="ACTIVE", version=1)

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
                return ok(subject_id=actor, active_project_id=PROJECT, active_community_id=COMMUNITY,
                          projects=[dict(project, presentation_role="OWNER" if actor == owner else "MEMBER",
                                         default_locale="ru")])
            if "home.read" in path:
                return ok(community_id=COMMUNITY, name="Клуб", description="", publication_state="PUBLISHED",
                          actions=[], grant=dict(state="ACTIVE"), observation="UNKNOWN", permitted_actions=[])
            if "team.list" in path:
                assert actor == owner and q["scope"] == SCOPE
                members = [dict(subject_id=a, role_label="OWNER" if a == owner else "MEMBER",
                                capabilities=["team.read"], state="ACTIVE", grants=[])
                           for a in (OWNER, REVIEWER, RECIPIENT)]
                return ok(project_id=PROJECT, members=members, invitations=[], team_activity=[],
                          available_capabilities=["team.read"], next_cursor=None)
            if contract == "FT.projects.v1" and op == "list":
                return ok(version=1, selected_project_id=PROJECT if actor == owner else None,
                          projects=[dict(project, step="resource", resource_id=None, binding_id=None,
                                         links_stale=False)] if actor == owner else [])
            if contract not in ("FT.projects.v1", "CR-14.assurance.establish.v1",
                                "CR-14.assurance.approve.v1", OFFER, ACCEPT):
                return route.fulfill(status=403, json={})
            assert req.method == "POST" and req.headers["x-csrf-token"] == "fixture"
            if contract == "FT.projects.v1":
                assert q["project_id"] == PROJECT
                if op == "owner_enter":
                    entered = True
                    return ok(project_id=PROJECT)
                assert entered
                if op == "owner_options":
                    grants, pending = [], []
                    if actor == OWNER and not events:
                        grants.append(dict(common, actor=actor, command=OFFER, selector=RECIPIENT, version=1))
                    if actor == REVIEWER and events == ["pending"]:
                        pending.append(dict(common, reviewer=actor, command=OFFER, state="PENDING",
                                            version=1, approvalId="approval", intentId="intent-" + OWNER))
                    if actor == RECIPIENT and events == ["pending", "approved", "offered"]:
                        grants.append(dict(common, actor=actor, command=ACCEPT, transferId="transfer", version=1))
                    return ok(project_id=PROJECT, actor=actor, grants=grants, pending=pending,
                              review_available=True, binding_reviews=[])
                if op == "owner_factors":
                    assert actor in (OWNER, RECIPIENT)
                    return ok(project_id=PROJECT, factors=[dict(factor_id="factor-" + actor, version=1)])
                assert actor == OWNER and op == "owner_status" and q["approval_id"] == "approval"
                assert q["intent_id"] == "intent-" + OWNER and events in (["pending"], ["pending", "approved"])
                approved = "approved" in events
                return ok(record_kind="APPROVAL", reference_id="approval", expires_at=expires,
                          state="APPROVED" if approved else "PENDING",
                          binding=dict(scope_kind="TENANT", tenant_id=PROJECT, intent_id=q["intent_id"],
                                       requester_subject_id=OWNER, approver_subject_id=REVIEWER if approved else None))

            assert entered and q["scope"] == SCOPE and q["request_id"]
            data = q["input"]
            if contract == "CR-14.assurance.approve.v1":
                assert actor == REVIEWER and events == ["pending"]
                assert data == dict(op="approve", approval_id="approval", credential="fixture-" + actor)
                events.append("approved")
                return ok(approval_id="approval", state="APPROVED", next_action="PROCEED")
            assert actor in (OWNER, RECIPIENT)
            if contract == "CR-14.assurance.establish.v1":
                assert data["command_id"] == command
                request = data["request"]
                assert request["idempotency_key"] and request["scope"] == SCOPE
                assert request["expected_version"] == 1 and request["input"] == payload
                if data["op"] == "confirm":
                    assert actor not in intents
                    intents[actor] = request
                    return ok(intent_id="intent-" + actor, challenge_id="challenge-" + actor,
                              next_action="PROVE", expires_at=expires)
                assert data["op"] == "prove" and request == intents[actor]
                assert data["factor_id"] == "factor-" + actor and data["credential"] == "fixture-" + actor
                assert data["challenge_id"] == "challenge-" + actor
                result = dict(intent_id="intent-" + actor, state="ACTIVE", proof_id=proof,
                              reference_id=proof, expires_at=expires)
                if actor == OWNER:
                    assert not events
                    events.append("pending")
                    return ok(**result, next_action="APPROVE", approval_status="PENDING", approval_id="approval")
                assert events == ["pending", "approved", "offered"]
                events.append("proved")
                return ok(**result, next_action="PROCEED")

            assert contract == command and q["idempotency_key"] == intents[actor]["idempotency_key"]
            assert q["expected_version"] == 1
            refs = dict(proof_id=proof)
            expected = dict(payload, proof_id=proof)
            if actor == OWNER:
                assert events == ["pending", "approved"]
                refs["approval_ids"] = ["approval"]
                expected["approval_id"] = "approval"
            else:
                assert events == ["pending", "approved", "offered", "proved"]
            assert q["security_references"] == refs and data == expected
            if actor == OWNER:
                events.append("offered")
                return ok(transfer_id="transfer", state="PENDING_ACCEPTANCE", version=1)
            events.append("accepted")
            return ok(transfer_id="transfer", state="COMPLETED", version=2, ownership_epoch=2)

        context.route("**/*", serve)
        page.goto(BASE + ("team" if actor == OWNER else "workspace"))
        summary = page.locator("summary").filter(has_text="Передача владения и перенос ботов")
        summary.click()
        panel = summary.locator("..")
        button(panel, "Открыть раздел передачи").click()
        return page, panel

    def button(panel, name):
        return panel.get_by_role("button", name=name, exact=True)

    def verify(panel, actor, label):
        action = button(panel, label)
        expect(action).to_be_disabled()
        panel.get_by_role("checkbox").check()
        action.click()
        button(panel, "Начать подтверждение").click()
        expect(panel.locator('select[name="factor"]')).to_have_value("factor-" + actor)
        panel.locator('input[name="credential"]').fill("fixture-" + actor)
        button(panel, "Подтвердить").click()

    try:
        _, sender = open_as(OWNER)
        verify(sender, OWNER, "Предложить передачу владения")
        button(sender, "Проверить статус").click()
        expect(sender).to_contain_text("Одобрение ещё не получено")
        assert events == ["pending"]
        _, review = open_as(REVIEWER)
        review.locator('input[name="credential"]').fill("fixture-" + REVIEWER)
        button(review, "Одобрить передачу").click()
        expect(review).to_contain_text("Передача согласована")
        button(sender, "Проверить статус").click()
        expect(sender).to_contain_text("Предложение отправлено. До принятия владелец не изменится.")
        page, recipient = open_as(RECIPIENT)
        management = page.get_by_role("heading", name="Управление", exact=True, level=2)
        expect(management).to_have_count(0)
        with page.expect_response(lambda r: "home.context" in r.url and "accepted" in events):
            verify(recipient, RECIPIENT, "Принять владение")
        expect(management).to_be_visible()
        expect(page.get_by_text("Передача владения и перенос ботов", exact=True)).to_have_count(0)
        assert events == ["pending", "approved", "offered", "proved", "accepted"] and not errors
    finally:
        for context in contexts:
            context.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=os.environ["FT_BROWSER"])
        try:
            check(browser)
            print("PASS local ownership offer, independent approval and acceptance")
        finally:
            browser.close()
