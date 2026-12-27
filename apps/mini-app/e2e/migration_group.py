"""Local Chromium against the actual mini-app dist with intercepted requests."""
from datetime import datetime, timedelta, timezone
from pathlib import Path
from r4_root import browser_path, capture, viewport
from urllib.parse import urlparse

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
from playwright.sync_api import expect, sync_playwright


def check(browser, dist):
    page = browser.new_page(timezone_id="Europe/Moscow", viewport=viewport, locale="ru-RU")
    page.set_default_timeout(3500)
    page.context.add_cookies([dict(name="genezis_csrf", value="fixture", url="https://local.invalid")])
    previews, mutations, reads = [], [], []
    plans = []
    challenges, proofs = [], []
    page.once("dialog", lambda dialog: dialog.accept())
    actions = ["COMMIT", "ACTIVATE", "PAUSE", "RESUME", "CANCEL"]
    states_after = ["DRAFT", "RUNNING", "PAUSED", "RUNNING", "CANCELLED"]
    expiry = (datetime.now(timezone.utc) + timedelta(minutes=10)).strftime("%Y-%m-%dT%H:%M:%SZ")
    calls, errors = [], []
    page.on("pageerror", lambda error: errors.append(str(error)))
    project = "ft-project-test"
    groups = ["one", "two", "unbound", "channel"]

    def serve(route):
        path = urlparse(route.request.url).path
        if path.startswith("/app/vendor"):
            return route.fulfill(body="", content_type="application/javascript")
        if path.startswith("/app/") and not path.startswith("/app/assets/"):
            return route.fulfill(path=dist / "index.html")
        if path == "/v2/runtime":
            return route.fulfill(json=dict(environment="pilot", ft_operator_profile=True, capabilities=dict(synthetic_personas=False)))
        def ok(result):
            return route.fulfill(json=dict(result=result, request_id="fixture", correlation_id="fixture"))
        row = dict(project_id=project, name="Мастерская", version=1, state="ACTIVE",
                   presentation_role="OWNER", community_id="community", default_locale="ru")
        if "session.read" in path:
            return ok(dict(subject_id="actor", session_id="test-session", role="admin", purpose="STANDARD", version=1, capability_version=1))
        if "FT.platform.admin" in path:
            return ok(dict(subject_id="actor", global_owner=False, rights=[], spaces=[dict(kind="personal")]))
        if "preferences.read" in path:
            return ok(dict(locale="ru", version=1, reduced_motion=True))
        if "FT.projects" in path:
            return ok(dict(version=1, selected_project_id=project, projects=[dict(**row, links_stale=False,
                resource_id="one", binding_id="one", step="commands", project_session_linked=True)]))
        if "home.context" in path:
            return ok(dict(subject_id="actor", projects=[row], active_project_id=project, active_community_id="community"))
        if "home.read" in path:
            return ok(dict(community_id="community", name=row["name"], publication_state="PUBLISHED", description="",
                           actions=[], onboarding=dict(state="SUBMITTED"), grant=dict(state="NONE"), observation="UNKNOWN",
                           permitted_actions=[dict(command_id=c, resource_id=None) for c in ["migration.read","migration.manage"]]))
        if path.startswith("/app/assets/") or path == "/app/":
            return route.fulfill(path=dist / (path[5:] or "index.html"))
        body = route.request.post_data_json
        scope = dict(kind="TENANT", tenant_id=project)
        if path == "/v2/contracts/FT.connection.v1":
            assert route.request.headers.get("x-csrf-token") == "fixture"
            i = len(mutations)
            challenge = "fixture-challenge-" + str(i)
            expires = int(datetime.now(timezone.utc).timestamp()) + 120
            request = body["request"]
            assert request["scope"] == scope and "security_references" not in request
            if body["op"] == "confirm":
                assert len(challenges) == i
                challenges.append(body)
                result = dict(challenge_id=challenge, enrolling=i == 0, expires_at=expires)
            else:
                assert body["op"] == "prove" and body["challenge_id"] == challenge
                assert body["public_key"] == challenges[0]["public_key"]
                assert all(body[k] == challenges[i][k] for k in ("request", "command_id", "public_key"))
                key = Ed25519PublicKey.from_public_bytes(bytes.fromhex(body["public_key"]))
                key.verify(bytes.fromhex(body["signature"]), ("GENEZIS-FT-CONNECTION-V1\n"+challenge).encode())
                proofs.append("ftc-fixture-"+actions[i])
                result = dict(proof_id=proofs[i], expires_at=expires)
            return route.fulfill(json=dict(result=result, correlation_id="test"))
        if path == "/v2/contracts/CR-01.resource.read.v1":
            result = dict(items=[dict(resource_id=g, community_id="community", name="Общая мастерская" if g == "one" else "Клуб",
                                      resource_type="CHANNEL" if g == "channel" else "GROUP",
                                      state="VERIFIED", provider_chat_id="-1", is_administrator=True)
                                 for g in groups])
        elif path == "/v2/contracts/CR-01.binding.list.v1":
            result = dict(items=[dict(project_id=project, primary_resource_id=g, binding_state="ACTIVE",
                                      bot_id="bot", binding_id=g, custody_receipt_id="fixture",
                                      binding_epoch=1, credential_epoch=1) for g in groups if g != "unbound"])
        elif path == "/v2/contracts/CR-06.migration.read.v1":
            scope["resource_id"] = "one"
            intent = actions[len(mutations)]
            assert intent in ("ACTIVATE", "RESUME")
            assert body["input"] == dict(migration_id="plan", preview_for=intent)
            reads.append(intent)
            result = dict(**plans[0], preview=dict(intent=intent, preview_token=intent+"-fixture",
                                                  valid_until=expiry, plan_version=len(mutations)))
        elif "idempotency_key" in body:
            i = len(mutations)
            action = actions[i]
            endpoint = ["plan", "start", "pause", "resume", "cancel"][i]
            assert path == f"/v2/contracts/CR-06.migration.{endpoint}.v1"
            assert route.request.headers.get("x-csrf-token") == "fixture"
            assert path == "/v2/contracts/" + challenges[i]["command_id"]
            assert body == dict(challenges[i]["request"], security_references=dict(proof_id=proofs[i]))
            assert body["expected_version"] == max(1, i)
            assert body["idempotency_key"] and body["idempotency_key"] not in mutations
            expected = dict(migration_id="plan")
            if not i:
                expected = dict(previews[-1], intent="COMMIT", preview_token="fixture-preview",
                                instruction=dict(ru="Тест", en="Test"))
            elif action in ("ACTIVATE", "RESUME"):
                expected["preview_token"] = action+"-fixture"
                if action == "ACTIVATE":
                    expected["intent"] = action
            elif action == "CANCEL":
                expected["reason_code"] = "OPERATOR_ABORT"
            assert body["input"] == expected
            mutations.append(body["idempotency_key"])
            result = dict(migration_id="plan", version=i+1, state=states_after[i])
            following = [["ACTIVATE", "CANCEL"], ["PAUSE"], ["RESUME"], ["CANCEL"], []]
            plans[:] = [dict(**result, tenant_id=project, community_id="community", resource_id="one",
                            next_actions=following[i], known_count=1, completed_count=0, pending_count=1,
                            failed_count=0, instruction_ru="Тест", instruction_en="Test",
                            notice_at=previews[-1]["notice_at"], deadline_at=previews[-1]["deadline_at"])]
        elif path == "/v2/contracts/CR-06.migration.plan.v1":
            previews.append(body["input"])
            assert route.request.headers.get("x-csrf-token") == "fixture"
            assert not {"expected_version", "security_references"}.intersection(body)
            assert body["input"] == dict(intent="PREVIEW", resource_id="one",
                                         subject_selectors=["private-fixture-1", "private-fixture-2"],
                                         notice_at="2090-01-01T10:00:00Z", deadline_at="2090-01-16T10:00:00Z")
            result = dict(intent="PREVIEW", preview_token="fixture-preview", eligibility_watermark="a"*64,
                          valid_until=expiry, coverage_state="PARTIAL",
                          eligible_count=1, excluded_count=0, unverified_count=1, unknown_count=1,
                          binding_epoch=1, entry_policy_revision=1)
        elif path == "/v2/contracts/CR-06.migration.projection.v1":
            group = body["input"]["resource_id"]
            calls.append(group)
            scope["resource_id"] = group
            expected_input = dict(community_id="community", resource_id=group)
            # A fresh group selection clears the plan cursor, even with older plans.
            if group == "one" and plans and "two" not in calls:
                expected_input["migration_id"] = "plan"
            assert body["input"] == expected_input
            common = dict(tenant_id=project, community_id="community", resource_id=group)
            states = ["UNVERIFIED_UNKNOWN"]
            if group == "one":
                states += ["VERIFIED_ELIGIBLE", "VERIFIED_ELIGIBLE", "EXCLUDED_OR_EXEMPT"]
            candidates = [dict(**common, candidate_id=str(i), subject_id="private-fixture-"+str(i),
                               display_label=f"Member {i}", verification=state, eligible=state == "VERIFIED_ELIGIBLE")
                          for i, state in enumerate(states)]
            if group == "two" and calls.count("two") > 1:
                candidates, states = [], []
            elif "two" in calls[:-1]:
                candidates[0]["resource_id"] = "foreign"
            counts = dict(verified_count=states.count("VERIFIED_ELIGIBLE"), unverified_count=states.count("UNVERIFIED_UNKNOWN"),
                          excluded_count=states.count("EXCLUDED_OR_EXEMPT"))
            resource = dict(**common, resource_kind="SUPERGROUP", candidate_count=len(states), **counts)
            summary = dict(**counts, total_candidates=len(states),
                           coverage_state="PARTIAL" if group == "one" else "UNKNOWN")
            result = dict(tenant_id=project, community_id="community", candidates=candidates,
                          resources=[resource] if states else [], coverage_summary=summary, plans=plans if group == "one" else [], active_plan=None,
                          cohort_items=[], permitted_actions=["migration.read", "migration.manage"] if group == "one" else ["migration.read"])
            if group == "one" and plans:
                result.update(active_plan=plans[0], cohort_items=[dict(cohort_id="demo", snapshot_ordinal=1,
                    subject_id="member", state="PENDING", external_observation="UNKNOWN")])
        else:
            errors.append(path)
            return route.abort()
        assert body["scope"] == scope
        route.fulfill(json=dict(result=result, request_id=body["request_id"], correlation_id="test"))

    page.route("**/*", serve)
    page.goto("https://local.invalid/app/migration")
    select = page.get_by_test_id("migration-group")
    coverage = page.get_by_test_id("group-coverage")
    expect(select.locator("option")).to_have_count(3)
    assert not calls
    select.select_option("one")
    for text in ["Частичный охват", "Записей всего · 4", "Подтверждённых участников · 2",
                 "Исключено · 1", "Не проверено · 1"]:
        expect(coverage).to_contain_text(text)
    expect(coverage).not_to_contain_text("private-fixture")
    capture(page, "180")
    page.get_by_test_id("prepare-plan").click()
    members = page.get_by_test_id("plan-member")
    expect(members).to_have_count(2)
    members.first.check()
    members.last.check()
    page.get_by_test_id("plan-notice").fill("2090-01-01T13:00")
    deadline = page.get_by_test_id("plan-deadline")
    expect(deadline).to_have_value("2090-01-16T13:00")
    deadline.fill("2090-01-15T13:00")
    preview = page.get_by_test_id("plan-preview")
    expect(preview).to_be_disabled()
    deadline.fill("2090-01-16T13:00")
    capture(page, "181")
    preview.click()
    result = page.get_by_test_id("plan-result")
    expect(result).to_contain_text("Из выбранных могут войти в план · 1")
    expect(result).to_contain_text("Не проверено · 1")
    expect(coverage).not_to_contain_text("fixture-preview")
    capture(page, "182")
    page.get_by_test_id("migration-plan").locator("[data-r4-back]").click()
    members.last.uncheck()
    expect(result).to_have_count(0)
    members.last.check()
    preview.click()
    page.get_by_test_id("review-plan").click()
    result.locator("textarea").first.fill("Тест")
    result.locator("textarea").last.fill("Test")
    capture(page, "182-confirm")
    status = page.get_by_test_id("plan-status")
    for action, label in zip(actions, ["Черновик", "В работе", "Приостановлено", "В работе", "Результат · Отменено"]):
        button = page.get_by_test_id(action)
        controls = button.locator("..")
        expect(coverage.locator("input[type=password]")).to_have_count(0)
        if action in ("ACTIVATE", "CANCEL"):
            expect(button).to_be_disabled()
            controls.get_by_role("checkbox").check()
        button.click()
        expect(status).to_contain_text(label)
        expect(status).to_contain_text("Ожидают · 1")
        if action in ("ACTIVATE", "CANCEL"):
            capture(page, "183" if action == "ACTIVATE" else "183-cancel")
        if action == "ACTIVATE":
            expect(page.get_by_test_id("CANCEL")).to_have_count(0)
    expect(status.locator("button")).to_have_count(0)
    assert len(challenges) == len(proofs) == len(mutations) == 5 and reads == ["ACTIVATE", "RESUME"]
    select.select_option("two")
    expect(coverage).to_contain_text("Охват неизвестен")
    expect(page.get_by_test_id("migration-plan")).to_have_count(0)
    expect(coverage).to_contain_text("Допущено · 0")
    page.get_by_role("button", name="Обновить состояние").click()
    expect(page.get_by_text("Пока нет данных об участниках", exact=False)).to_be_visible()
    expect(coverage).to_have_count(0)
    expect(page.get_by_test_id("migration-plan")).to_have_count(0)
    select.select_option("one")
    expect(page.get_by_role("alert")).to_be_visible()
    expect(coverage).to_have_count(0)
    assert len(previews) == 2
    assert calls == ["one"] * 6 + ["two", "two", "one"] and not errors, (calls, errors)
    print("PASS signed device requests, verified group selection, partial/unknown coverage, rejected foreign record, mock draft, activate, pause, resume, cancel, result")


if __name__ == "__main__":
    with sync_playwright() as api:
        chromium = api.chromium.launch(executable_path=browser_path)
        check(chromium, Path("dist"))
        chromium.close()
