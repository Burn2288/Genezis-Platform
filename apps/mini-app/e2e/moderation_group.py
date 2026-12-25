"""Run from mini-app after npm ci. Build the real screen in an isolated copy."""
from pathlib import Path
from shutil import copytree, which
from subprocess import run
from tempfile import TemporaryDirectory
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright


def check(browser, dist):
    page = browser.new_page(timezone_id="Europe/Moscow", viewport=dict(width=320, height=700))
    page.set_default_timeout(3500)
    page.context.add_cookies([dict(name="genezis_csrf", value="fixture", url="https://local.invalid")])
    reads, unexpected, writes, records = [], [], [], []
    page.on("pageerror", lambda error: unexpected.append(str(error)))

    def serve(route):
        request = route.request
        path = urlparse(request.url).path
        if path.startswith("/app/assets/") or path == "/app/":
            return route.fulfill(path=dist / (path[5:] or "index.html"))
        if path == "/v2/contracts/CR-08.restriction.apply.v1":
            body = request.post_data_json
            writes.append(path)
            assert request.headers["x-csrf-token"] == "fixture" and body["idempotency_key"]
            assert body["scope"] == dict(kind="TENANT", tenant_id="project", resource_id="group")
            assert body["expected_version"] == 7 and len(reads) == 2
            assert body["input"] == dict(resource_id="group", subject_selector="member", cause="ABUSE",
                                         until="2090-01-01T10:00:00Z", reason="Test reason")
            records.append(dict(id="restriction-a", version=1, tenant_id="project", resource_id="group",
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
                     policy_version=7, bot_is_admin=True, can_restrict_members=len(reads) != 5)
        grants = ["moderation.read", "moderation.signals.read"]
        if len(reads) != 4:
            grants.append("moderation.restrict")
        spam = dict(signal_id="a", subject_id="member", resource_id="group", version=1,
                    observed_at="2026-01-01T00:00:00Z", provenance="test", source_event_id="evt",
                    kind="CONFIRMED_VIOLATION", evidence_basis="CONFIRMED_SPAM_EVENT",
                    violation_proved=True, summary="Test event")
        signals = [spam, dict(spam, signal_id="b", evidence_basis="CONFIRMED_ABUSE_EVENT"),
                   dict(spam, signal_id="c", kind="SUSPICION", violation_proved=False)]
        if len(reads) == 6:
            signals[0]["resource_id"] = "foreign"
        result = dict(tenant_id="project", community_id="community", resource_id="group",
                      resource_policy_version=7, resources=[group], signals=signals,
                      permitted_actions=grants, restrictions=records, effective_subjects=[],
                      external_facts=[], audit_log=[], moderation_version=1)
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
    get("measure-until").fill("2090-01-01T13:00")
    review.click()
    assert not writes
    get("measure-apply").click()
    receipt = get("measure-result")
    for value in ("IN_FORCE", "operation-a", "restriction-a", "Запись ограничения проверена",
                  "Исполнение в Telegram не подтверждено"):
        expect(receipt).to_contain_text(value)
    expect(get("measure-apply")).to_have_count(0)
    for _ in range(2):
        get("violations-refresh").click()
        rows.first.click()
        expect(get("violation-card")).to_be_visible()
        expect(measure).to_have_count(0)
    get("violations-refresh").click()
    expect(page.get_by_role("alert")).to_be_visible()
    expect(rows).to_have_count(0)
    assert len(reads) == 6 and len(writes) == 1 and not unexpected, unexpected
    print("PASS group moderation, 6 scoped reads, one simulated apply and verified receipt")


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        app = Path(tmp)
        copytree("src", app / "src")
        for name in ("node_modules", "tsconfig.json", "vite.config.ts", "package.json"):
            (app / name).symlink_to(Path(name).resolve())
        (app / "index.html").write_text('<div id="root"></div><script type="module" src="/src/check.tsx"></script>')
        (app / "src/check.tsx").write_text("""
import {createRoot} from "react-dom/client";
import {PersonalModerationView} from "./screens/ModerationView";
createRoot(document.getElementById("root")!).render(<PersonalModerationView
  locale="ru" subjectId="actor" projectId="project" communityId="community" resourceId="group"/>);
""")
        run(["npm", "run", "build"], cwd=app, check=True)
        with sync_playwright() as api:
            chromium = api.chromium.launch(executable_path=which("chromium"))
            check(chromium, app / "dist")
            chromium.close()
