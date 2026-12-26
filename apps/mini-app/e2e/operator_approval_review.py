"""F-01.23/24 FUNCTIONAL_TEST. Local dist, synthetic reviewer, no transfer execution."""
import os
from pathlib import Path
from time import time
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright

DIST = Path(__file__).resolve().parents[1] / "dist"
BASE = "https://local.invalid/app/"
TENANT, COMMUNITY, ACTOR = "ft-project-review", "fixture-community", "reviewer"
SCOPE = dict(kind="TENANT", tenant_id=TENANT)


def check(browser):
    context = browser.new_context(locale="ru-RU", offline=True, service_workers="block")
    context.add_init_script("Object.defineProperty(navigator, 'onLine', {get: () => true})")
    context.add_cookies([dict(name="genezis_csrf", value="fixture", url=BASE)])
    page = context.new_page()
    page.set_default_timeout(6000)
    errors, events = [], []
    page.on("pageerror", lambda error: errors.append(str(error)))
    expires = int(time()) + 180
    row = dict(tenant=TENANT, command="CR-12.owner.transfer.v1", permitted=True, version=2,
               owner="owner", recipient="recipient", reviewer=ACTOR, projectName="Клуб",
               ownerName="Анна", recipientName="Борис", approvalId="approval", intentId="offer",
               expiresAtMs=expires * 1000, state="PENDING")
    revoke = None

    def serve(route):
        nonlocal revoke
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
            return route.fulfill(json=dict(request_id=q.get("request_id", "fixture"),
                                           correlation_id="fixture", result=result))

        if "session.read" in path:
            return ok(subject_id=ACTOR, session_id="fixture", role="member", purpose="STANDARD",
                      version=1, capability_version=1)
        if "preferences.read" in path:
            return ok(locale="ru", reduced_motion=True, version=1)
        if "FT.platform.admin" in path:
            return ok(subject_id=ACTOR, global_owner=False, rights=[], spaces=[dict(kind="personal")])
        if "home.context" in path:
            project = dict(project_id=TENANT, community_id=COMMUNITY, name="Клуб", state="ACTIVE",
                           version=2, presentation_role="MEMBER", default_locale="ru")
            return ok(subject_id=ACTOR, projects=[project], active_project_id=TENANT, active_community_id=COMMUNITY)
        if "home.read" in path:
            return ok(community_id=COMMUNITY, name="Клуб", description="", publication_state="PUBLISHED",
                      grant=dict(state="NONE"), actions=[], observation="UNKNOWN", permitted_actions=[])
        if path not in ("/v2/contracts/FT.projects.v1", "/v2/contracts/CR-14.assurance.approve.v1"):
            if "CR-12.owner." in path:
                errors.append(path)
            return route.fulfill(status=403, json={})
        assert req.method == "POST" and req.headers["x-csrf-token"] == "fixture"
        if path.endswith("assurance.approve.v1"):
            assert q["request_id"] and q["scope"] == SCOPE and row["state"] == "PENDING"
            assert q["input"] == dict(op="approve", approval_id="approval", credential="fixture-first")
            events.append("approve")
            row["state"] = "APPROVED"
            return ok(approval_id="approval", state="APPROVED", next_action="PROCEED")
        if q["op"] == "list":
            return ok(version=0, selected_project_id=None, projects=[])
        assert q["project_id"] == TENANT
        if q["op"] == "owner_enter":
            return ok(project_id=TENANT)
        if q["op"] == "owner_options":
            events.append(row["state"])
            conflict = dict(row, owner=ACTOR, approvalId="self", intentId="other", ownerName="Самоодобрение")
            return ok(project_id=TENANT, actor=ACTOR, review_available=True, grants=[], binding_reviews=[],
                      pending=[row, conflict] if row["state"] == "PENDING" else [],
                      revocable=[row] if row["state"] == "APPROVED" else [])
        assert q["op"] == "owner_revoke" and row["state"] == "APPROVED"
        phase = q["phase"]
        events.append(phase["kind"])
        if phase == dict(kind="confirm"):
            revoke = q["request"]
            assert revoke["request_id"] and revoke["idempotency_key"] and revoke["scope"] == SCOPE
            assert revoke["expected_version"] == 2 and "security_references" not in revoke
            assert revoke["input"] == dict(approval_id="approval", reason_code="REVIEWER_WITHDRAWAL")
            return ok(next_action="PROVE", challenge_id="challenge", intent_id="withdraw", expires_at=expires)
        if phase["kind"] == "prove":
            assert q["request"] == revoke
            assert phase == dict(kind="prove", challenge_id="challenge", credential="fixture-second")
            return ok(next_action="PROCEED", intent_id="withdraw", proof_id="fixture-proof", expires_at=expires)
        assert phase == dict(kind="apply")
        assert q["request"] == dict(revoke, security_references=dict(proof_id="fixture-proof"))
        row["state"] = "REVOKED"
        return ok(approval_id="approval", version=3, state="REVOKED")

    context.route("**/*", serve)
    page.goto(BASE)

    def button(name):
        return page.get_by_role("button", name=name, exact=True)

    button("Клуб").click()
    page.get_by_text("Передача владения и перенос ботов", exact=True).click()
    button("Открыть раздел передачи").click()
    approve = button("Одобрить передачу")
    withdraw = button("Отозвать моё одобрение")
    factor = page.get_by_label("Подтверждение фактора")
    expect(approve).to_be_visible()
    expect(page.get_by_text("Самоодобрение")).to_have_count(0)
    expect(withdraw).to_have_count(0)
    factor.fill("fixture-first")
    approve.click()
    expect(page.get_by_text("Передача согласована.", exact=False)).to_be_visible()
    withdraw.click()
    expect(factor).to_have_value("")
    assert events == ["PENDING", "approve", "APPROVED", "confirm"]
    factor.fill("fixture-second")
    button("Подтвердить отзыв").click()
    expect(page.get_by_text("Ваше одобрение отозвано.", exact=True)).to_be_visible()
    expect(button("Обновить заявки")).to_be_visible()
    expect(approve).to_have_count(0)
    expect(withdraw).to_have_count(0)
    assert events == ["PENDING", "approve", "APPROVED", "confirm", "prove", "apply", "REVOKED"]
    assert not errors, errors
    context.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=os.environ["FT_BROWSER"])
        try:
            check(browser)
        finally:
            browser.close()
