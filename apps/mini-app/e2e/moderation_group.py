"""Run from mini-app after npm ci. Build the real screen in an isolated copy."""
from pathlib import Path
from shutil import copytree, copy2, which
from subprocess import run
from tempfile import TemporaryDirectory
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright


def check(browser, dist):
    page = browser.new_page(timezone_id="Europe/Moscow", viewport=dict(width=320, height=700))
    page.clock.set_fixed_time("2026-01-02T00:00:00Z")
    page.set_default_timeout(3500)
    page.context.add_cookies([dict(name="genezis_csrf", value="fixture", url="https://local.invalid")])
    reads, unexpected, writes, records = [], [], [], []
    portals = []
    page.on("pageerror", lambda error: unexpected.append(str(error)))

    def serve(route):
        request = route.request
        path = urlparse(request.url).path
        if path.startswith("/app/assets/") or path == "/app/":
            return route.fulfill(path=dist / (path[5:] or "index.html"))
        if path == "/v2/contracts/CR-19.portal.projection.v1":
            body = request.post_data_json
            assert body["scope"] == dict(kind="TENANT", tenant_id="project")
            assert body["input"] == dict(community_id="community")
            portals.append(path)
            identity = dict(subject_id="actor", tenant_id="project", community_id="community")
            own = dict(**identity, resource_id="group", restriction_id="own", version=1,
                       kind="MANUAL", status="ACTIVE", appeal_ticket_id=None)
            if len(portals) == 2:
                own["resource_id"] = "different"
            result = dict(**identity, tickets=[], permitted_actions=["portal.support.self"],
                          appealable_restrictions=[own])
            return route.fulfill(json=dict(result=result, request_id=body["request_id"], correlation_id="test"))
        if path == "/v2/contracts/CR-08.restriction.lift.v1":
            body = request.post_data_json
            writes.append(path)
            assert request.headers["x-csrf-token"] == "fixture" and body["idempotency_key"]
            assert body["scope"] == dict(kind="TENANT", tenant_id="project", resource_id="group")
            assert body["expected_version"] == 1 and len(reads) == 4
            assert body["input"] == dict(restriction_id="restriction-a", reason="Reviewed")
            records[-1].update(version=2, state="LIFTED", lift_operation_id="lift-a", updated_at="2026-02-01T00:00:00Z")
            result = dict(restriction_id="restriction-a", operation_id="lift-a", version=2, state="LIFTED")
            return route.fulfill(json=dict(result=result, request_id=body["request_id"], correlation_id="test"))
        if path == "/v2/contracts/CR-08.restriction.apply.v1":
            body = request.post_data_json
            writes.append(path)
            assert request.headers["x-csrf-token"] == "fixture" and body["idempotency_key"]
            assert body["scope"] == dict(kind="TENANT", tenant_id="project", resource_id="group")
            assert body["expected_version"] == 7 and len(reads) == 2
            assert body["input"] == dict(resource_id="group", subject_selector="member", cause="ABUSE",
                                         until="2026-01-03T10:00:00Z", reason="Test reason")
            records.append(dict(id="other", version=1, tenant_id="project", resource_id="group",
                                subject_id="member", cause="SPAM", reason="Separate", state="IN_FORCE",
                                created_at="2026-01-01T00:00:00Z", apply_operation_id="operation-b"))
            records.append(dict(created_at="2026-01-02T00:00:00Z", id="restriction-a", version=1, tenant_id="project", resource_id="group",
                                subject_id="member", cause="ABUSE", reason="Test reason", state="IN_FORCE",
                                expires_at=body["input"]["until"], apply_operation_id="operation-a"))
            result = dict(restriction_id="restriction-a", operation_id="operation-a", version=1, state="IN_FORCE")
            return route.fulfill(json=dict(result=result, request_id=body["request_id"], correlation_id="test"))
        if path != "/v2/contracts/CR-08.moderation.projection.v1":
            unexpected.append(path)
            return route.abort()
        body = request.post_data_json
        assert body["scope"] == dict(kind="TENANT", tenant_id="project", resource_id="group")
        assert body["input"] == dict(resource_id="group")
        reads.append(path)
        group = dict(resource_id="group", name="Test", resource_type="SUPERGROUP",
                     policy_version=7, bot_is_admin=True, can_restrict_members=len(reads) != 7)
        grants = ["moderation.read", "moderation.signals.read"]
        if len(reads) != 6:
            grants.append("moderation.restrict")
        spam = dict(signal_id="a", subject_id="member", resource_id="group", version=1,
                    observed_at="2026-01-01T00:00:00Z", provenance="test", source_event_id="evt",
                    kind="CONFIRMED_VIOLATION", evidence_basis="CONFIRMED_SPAM_EVENT",
                    violation_proved=True, summary="Test event")
        signals = [spam, dict(spam, signal_id="b", evidence_basis="CONFIRMED_ABUSE_EVENT"),
                   dict(spam, signal_id="c", kind="SUSPICION", violation_proved=False)]
        if len(reads) == 8:
            signals[0]["resource_id"] = "foreign"
        effective = dict(subject_id="member", resource_id="group", external_readback_state="UNKNOWN",
                         active_restriction_ids=[r["id"] for r in records if r["state"] == "IN_FORCE"],
                         raise_rights_deferred=True)
        audit = dict(id="audit", subject_id="member", tenant_id="project", resource_id="group",
                     target_id="restriction-a", command_id="CR-08.restriction.lift.v1",
                     actor_id="test-reviewer", at="2026-02-01T00:00:00Z", outcome_state="LIFTED")
        events = [audit, dict(audit, id="x", actor_id="foreign-actor", resource_id="foreign")] if len(writes) == 2 else []
        own_record = dict(id="own", tenant_id="project", resource_id="group", subject_id="actor",
                          cause="MANUAL", version=1, state="IN_FORCE", reason="Own restriction",
                          created_at="2026-01-04T00:00:00Z", apply_operation_id="own-op")
        own_state = dict(effective, subject_id="actor", active_restriction_ids=["own"])
        result = dict(tenant_id="project", community_id="community", resource_id="group",
                      resource_policy_version=7, resources=[group], signals=signals,
                      permitted_actions=grants, restrictions=records + [own_record], effective_subjects=[effective, own_state],
                      external_facts=[], audit_log=events, moderation_version=1)
        route.fulfill(json=dict(result=result, request_id=body["request_id"], correlation_id="test"))

    page.route("**/*", serve)
    page.goto("https://local.invalid/app/")
    get = page.get_by_test_id
    rows, measure = get("violation-row"), get("violation-measure")
    expect(rows).to_have_count(2)
    rows.first.click()
    expect(get("violation-card")).to_contain_text("Test event")
    measure.select_option("SPAM")
    expect(get("violation-card")).to_contain_text("Мера не применена")
    rows.last.click()
    expect(measure).to_have_value("")
    expect(measure.locator('[value="SPAM"]')).to_have_count(0)
    measure.select_option("ABUSE")
    review = get("measure-review")
    expect(review).to_be_disabled()
    get("measure-reason").fill("Test reason")
    get("measure-until").fill("2000-01-01T13:00")
    expect(review).to_be_disabled()
    get("measure-until").fill("2026-01-03T13:00")
    review.click()
    assert not writes
    get("measure-apply").click()
    receipt = get("measure-result")
    for value in ("IN_FORCE", "operation-a", "restriction-a", "Запись ограничения проверена",
                  "Исполнение в Telegram не подтверждено"):
        expect(receipt).to_contain_text(value)
    expect(get("measure-apply")).to_have_count(0)
    history = get("restriction-row")
    expect(history).to_have_count(3)
    history.nth(1).click()
    expect(get("active-count")).to_contain_text("· 2")
    expect(get("member-measure")).to_have_count(2)
    expect(get("member-history")).not_to_contain_text("Own restriction")
    expect(get("appeal-guidance")).to_be_visible()
    get("member-measure").last.click()
    expect(get("restriction-review")).to_contain_text("operation-b")
    get("member-measure").first.click()
    assert not portals
    expect(get("lift-review")).to_be_disabled()
    get("lift-reason").fill("Reviewed")
    get("lift-review").click()
    assert len(writes) == 1
    get("lift-confirm").click()
    expect(get("lift-result")).to_contain_text("Снятие проверено в базе")
    review_card = get("restriction-review")
    for value in ("LIFTED", "lift-a", "test-reviewer", "CR-08 · other", "UNKNOWN", "Исполнение в Telegram не подтверждено"):
        expect(review_card).to_contain_text(value)
    expect(review_card).not_to_contain_text("foreign-actor")
    expect(get("lift-confirm")).to_have_count(0)
    expect(get("active-count")).to_contain_text("· 1")
    expect(get("member-history")).to_contain_text("Снято")
    for index in range(2):
        get("violations-refresh").click()
        history.first.click()
        if index == 0:
            expect(get("own-appeal").locator("a")).to_have_attribute("href", "/app/support")
        else:
            expect(get("restriction-review")).to_contain_text("Обжалование этой меры сейчас недоступно")
            expect(get("own-appeal")).to_have_count(0)
        history.last.click()
        expect(get("restriction-review")).to_be_visible()
        expect(get("lift-review")).to_have_count(0)
        rows.first.click()
        expect(get("violation-card")).to_be_visible()
        expect(measure).to_have_count(0)
    get("violations-refresh").click()
    expect(page.get_by_role("alert")).to_be_visible()
    expect(rows).to_have_count(0)
    assert len(reads) == 8 and len(writes) == 2 and len(portals) == 2 and not unexpected, unexpected
    print("PASS simultaneous restrictions, scoped history, self-only appeal path, no tickets created")


if __name__ == "__main__":
    # Resolve dependencies in the parent app without privileged Windows symlinks.
    with TemporaryDirectory(dir=Path.cwd()) as tmp:
        app = Path(tmp)
        copytree("src", app / "src")
        for name in ("tsconfig.json", "vite.config.ts", "package.json"):
            copy2(name, app / name)
        (app / "index.html").write_text('<div id="root"></div><script type="module" src="/src/check.tsx"></script>')
        (app / "src/check.tsx").write_text("""
import {createRoot} from "react-dom/client";
import {PersonalModerationView} from "./screens/ModerationView";
createRoot(document.getElementById("root")!).render(<PersonalModerationView
  locale="ru" subjectId="actor" projectId="project" communityId="community" resourceId="group"/>);
""")
        run([which("npm") or "npm", "run", "build"], cwd=app, check=True)
        with sync_playwright() as api:
            chromium = api.chromium.launch(executable_path=which("chromium"))
            check(chromium, app / "dist")
            chromium.close()
