"""Run against existing dist. All requests are intercepted, including Telegram assets."""
import os
from pathlib import Path
from shutil import which
from urllib.parse import urlparse
from playwright.sync_api import expect, sync_playwright

DIST = Path(__file__).resolve().parents[1] / "dist"
OUT = Path(os.environ["R4_OUT"])
WIDTH = int(os.getenv("R4_WIDTH", "390"))
PROJECT = "ft-project-fixture"
GROUP = "Книжный клуб"
BASE = "https://local.invalid"


def scenario(browser):
    page = browser.new_page(locale="ru-RU", timezone_id="Europe/Moscow", viewport=dict(width=WIDTH, height=844))
    page.set_default_timeout(3500)
    page.clock.set_fixed_time("2026-01-02T00:00:00Z")
    page.context.add_cookies([dict(name="genezis_csrf", value="fixture", url=BASE)])
    errors, rules, records, writes = [], [], [], []
    page.on("pageerror", lambda e: errors.append(str(e)))
    history = [dict(name="/help", reply="Задайте вопрос модератору", enabled=False, op="save",
                    version=1, actor="actor", operation_id="op0", at=1739999999),
               dict(name="/help", reply="Задайте вопрос модератору", enabled=True, op="enable",
                    version=2, actor="actor", operation_id="op1", at=1740000000)]
    rights = ["rule.read", "rule.draft", "rule.preview", "rule.publish"]

    def serve(route):
        request = route.request
        path = urlparse(request.url).path
        if path.startswith("/app/assets/"):
            return route.fulfill(path=DIST / path[5:])
        if path.startswith("/app/vendor"):
            return route.fulfill(body="", content_type="application/javascript")
        if path.startswith("/app/"):
            return route.fulfill(path=DIST / "index.html")
        if path == "/v2/runtime":
            return route.fulfill(json=dict(environment="pilot", ft_operator_profile=True,
                                           capabilities=dict(synthetic_personas=False)))
        q = request.post_data_json or {}

        def ok(**data):
            return route.fulfill(json=dict(result=data, request_id=q.get("request_id", "fixture"), correlation_id="fixture"))

        if "session.read" in path:
            return ok(subject_id="actor", session_id="s", role="owner", purpose="STANDARD", version=1, capability_version=1)
        if "home.context" in path:
            project = dict(project_id=PROJECT, community_id="community", name=GROUP, version=2,
                           state="ACTIVE", presentation_role="OWNER", default_locale="ru")
            return ok(subject_id="actor", projects=[project], active_project_id=PROJECT, active_community_id="community")
        if "home.read" in path:
            return ok(community_id="community", name=GROUP, description="", rules_version=None,
                      publication_state="UNCONFIGURED", rules=None, actions=[], permitted_actions=[dict(command_id=k) for k in rights],
                      onboarding=dict(state="NOT_STARTED", submission_id=None),
                      grant=dict(state="NONE", version=None), observation="UNKNOWN", observed_at=None)
        if "FT.platform.admin" in path:
            return ok(subject_id="actor", global_owner=True, rights=[], spaces=[dict(kind="personal")])
        if "resource.read" in path:
            return ok(items=[dict(resource_id="group", community_id="community", resource_type="GROUP",
                                  name=GROUP, provider_chat_id="-10011", is_administrator=True, state="VERIFIED")])
        if "binding.list" in path:
            return ok(items=[dict(binding_id="b1", primary_resource_id="group", bot_id="club_bot",
                                  project_id=PROJECT, custody_receipt_id="receipt", binding_epoch=1,
                                  credential_epoch=1, binding_state="ACTIVE")])
        if "rule.projection" in path:
            return ok(tenant_id=PROJECT, resource_id="group", community_id="community", state_version=1,
                      permitted_actions=rights, rules=rules, resources=[dict(resource_id="group", name=GROUP,
                      resource_type="SUPERGROUP")], audit_log=[], sample_events=[dict(id="link", trigger="MESSAGE",
                      tenant_id=PROJECT, resource_id="group", event_type="MESSAGE", text="https://example.invalid")],
                      effects_emitted_count=0, durable_quota_used=0)
        if "rule.draft.save" in path:
            spec = q["input"]["rule"]
            assert spec["resourceId"] == "group" and spec["tenantId"] == PROJECT
            assert spec["predicate"] == dict(op="any", args=[dict(op="contains", field="event.text", value=v)
                                                            for v in ("http://", "https://", "t.me/")])
            key = spec["ruleId"]
            version = dict(rule_id=key, version=1, state="DRAFT", spec=spec, updated_by="actor",
                           saved_at="2026-01-01T00:00:00Z", rolled_back_from_version=None)
            rules.append(dict(rule_id=key, resource_id="group", current_version=1, latest_state="DRAFT",
                              published_version=None, versions=[version], matches=[]))
            return ok(rule_id=key, version=1, state="DRAFT", evaluation="NOT_EVALUATED")
        if "rule.preview" in path:
            assert q["input"]["sample_event_ids"] == ["link"]
            return ok(rule_id=rules[0]["rule_id"], version=1, state="DRAFT", evaluation="MATCH")
        if path.endswith("FT.commands.v1"):
            assert q["project_id"] == PROJECT and q["resource_id"] == "group" and q["binding_id"] == "b1"
            assert q["op"] in ("list", "save", "enable", "delete", "disable")
            latest = {v["name"]: v for v in history}
            if q["op"] != "list":
                prev = latest.get(q["name"], {})
                assert prev.get("version", 0) == q["expected_version"]
                row = dict(name=q["name"], op=q["op"], actor="actor", version=q["expected_version"] + 1,
                           at=1740000000 + len(history), operation_id="op" + str(len(history)+1),
                           enabled=q["op"] == "enable" or (q["op"] == "save" and prev.get("enabled", False)),
                           buttons=q.get("buttons", []), reply="" if q["op"] == "delete" else q.get("reply", prev.get("reply")))
                history.append(row)
                latest[row["name"]] = row
            logs = [dict(**row, status="SUCCESS") for row in history]
            for i, state in enumerate(["PENDING", "UNKNOWN", "SUCCESS"]):
                logs.append(dict(name="/help", version=2, op="reply", revision_id="op1", operation_id="send"+str(i),
                                 status=state, at=1740000010+i, finished_at=1740000018 if i else None,
                                 message_id=5 if i == 2 else None))
            return ok(project_id=PROJECT, resource_id="group", binding_id="b1", history=history,
                      commands=[v for v in latest.values() if v["op"] != "delete"], operations=logs)
        if path.endswith("CR-10.operation.read.v1"):
            return ok(operation_id=q["input"]["operation_id"], state="UNKNOWN", reason_code="TG_M04_UNVERIFIED",
                      observed_at="2026-01-01T00:00:00Z")
        if path == "/v2/contracts/CR-08.restriction.apply.v1":
            body = request.post_data_json
            writes.append(path)
            assert request.headers["x-csrf-token"] == "fixture" and body["idempotency_key"]
            assert body["scope"] == dict(kind="TENANT", tenant_id=PROJECT, resource_id="group")
            assert body["expected_version"] == 7
            assert body["input"] == dict(resource_id="group", subject_selector="member", cause="ABUSE",
                                         until="2026-01-03T10:00:00Z", reason="Оскорбление участника")
            records.append(dict(id="other", version=1, tenant_id=PROJECT, resource_id="group",
                                subject_id="member", cause="SPAM", reason="Спам", state="IN_FORCE",
                                created_at="2026-01-01T00:00:00Z", apply_operation_id="operation-b"))
            records.append(dict(created_at="2026-01-02T00:00:00Z", id="restriction-a", version=1, tenant_id=PROJECT, resource_id="group",
                                subject_id="member", cause="ABUSE", reason="Оскорбление участника", state="IN_FORCE",
                                expires_at=body["input"]["until"], apply_operation_id="operation-a"))
            result = dict(restriction_id="restriction-a", operation_id="operation-a", version=1, state="IN_FORCE")
            return route.fulfill(json=dict(result=result, request_id=body["request_id"], correlation_id="test"))
        if path != "/v2/contracts/CR-08.moderation.projection.v1":
            assert request.method != "POST" or not any(key in path for key in ("CR-08", "CR-09", "FT.commands")), path
            return route.fulfill(status=403, json={})
        body = request.post_data_json
        assert body["scope"] == dict(kind="TENANT", tenant_id=PROJECT, resource_id="group")
        assert body["input"] == dict(resource_id="group")
        group = dict(resource_id="group", name=GROUP, resource_type="SUPERGROUP",
                     policy_version=7, bot_is_admin=True, can_restrict_members=True)
        grants = ["moderation.read", "moderation.signals.read"]
        grants.append("moderation.restrict")
        spam = dict(signal_id="a", subject_id="member", resource_id="group", version=1,
                    observed_at="2026-01-01T00:00:00Z", provenance="test", source_event_id="evt",
                    kind="CONFIRMED_VIOLATION", evidence_basis="CONFIRMED_SPAM_EVENT",
                    violation_proved=True, summary="Повторная публикация ссылки в обсуждении")
        signals = [spam, dict(spam, signal_id="b", evidence_basis="CONFIRMED_ABUSE_EVENT"),
                   dict(spam, signal_id="c", kind="SUSPICION", violation_proved=False)]
        effective = dict(subject_id="member", resource_id="group", external_readback_state="UNKNOWN",
                         active_restriction_ids=[r["id"] for r in records if r["state"] == "IN_FORCE"],
                         raise_rights_deferred=True)
        audit = dict(id="audit", subject_id="member", tenant_id=PROJECT, resource_id="group",
                     target_id="restriction-a", command_id="CR-08.restriction.lift.v1",
                     actor_id="test-reviewer", at="2026-02-01T00:00:00Z", outcome_state="LIFTED")
        events = [audit, dict(audit, id="x", actor_id="foreign-actor", resource_id="foreign")] if len(writes) == 2 else []
        own_record = dict(id="own", tenant_id=PROJECT, resource_id="group", subject_id="actor",
                          cause="MANUAL", version=1, state="IN_FORCE", reason="Моё ограничение",
                          created_at="2026-01-04T00:00:00Z", apply_operation_id="own-op")
        own_state = dict(effective, subject_id="actor", active_restriction_ids=["own"])
        result = dict(tenant_id=PROJECT, community_id="community", resource_id="group",
                      resource_policy_version=7, resources=[group], signals=signals,
                      permitted_actions=grants, restrictions=records + [own_record], effective_subjects=[effective, own_state],
                      external_facts=[], audit_log=events, moderation_version=1)
        route.fulfill(json=dict(result=result, request_id=body["request_id"], correlation_id="test"))

    page.route("**/*", serve)
    page.goto(BASE + "/app/rules")
    get = page.get_by_test_id

    def click(label):
        page.get_by_role("button", name=label, exact=True).click()

    def shot(number):
        page.evaluate("window.scrollTo(0,0)")
        page.evaluate("document.fonts.ready")
        assert not errors, errors
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth"), number
        page.screenshot(path=OUT / f"{number}.png", animations="disabled")
        page.screenshot(path=OUT / f"{number}-full.png", full_page=True, animations="disabled")

    try:
        get("group-rule-list").wait_for()
        shot(208)
        click("Создать правило")
        get("rule-next").click()
        get("simple-template").select_option("spam")
        shot(209)
        page.once("dialog", lambda d: d.accept())
        get("apply-template").click()
        page.once("dialog", lambda d: d.dismiss())
        get("simple-trigger-select").select_option("JOIN_OBSERVED")
        expect(get("simple-trigger-select")).to_have_value("MESSAGE")
        get("rule-next").click()
        expect(get("rule-alternatives")).to_have_value("http://\nhttps://\nt.me/")
        shot(210)
        get("rule-next").click()
        shot(211)
        get("rule-next").click()
        expect(get("rule-sentence")).to_contain_text("любое из")
        shot(212)
        get("rule-draft-save-btn").click()
        get("rules-feedback").wait_for()
        shot(213)
        assert len(rules) == 1
        get("preview-sample-checkbox-link").check()
        get("rule-preview-run-btn").click()
        expect(get("rule-preview-panel")).to_contain_text("Условие выполнено")
        shot(214)
        get("rule-step-2").click()
        page.get_by_text("Дополнительно · Приоритет и код", exact=True).click()
        get("simple-priority-input").fill("75")
        shot(215)
        page.get_by_text("Дополнительно · Исключения").click()
        get("exclude-phrase").click()
        get("simple-predicate-value-input-3").fill("цитата")
        shot(216)
        page.get_by_text("Дополнительно · JSON", exact=True).click()
        get("editor-mode-advanced-btn").click()
        assert '"priority": 75' in get("advanced-json-textarea").input_value()
        shot(217)
        get("editor-mode-simple-btn").click()
        get("rule-step-1").click()
        for number, template in [(218, "flood"), (219, "newcomer"), (220, "burst")]:
            get("simple-template").select_option(template)
            page.once("dialog", lambda d: d.accept())
            get("apply-template").click()
            get("rule-next").click()
            shot(number)
            get("rule-step-1").click()
        get("rule-step-0").click()
        click("← К правилам")
        page.locator(".rule-tabs").get_by_text("Модерация", exact=True).click()
        expect(get("violation-row")).to_have_count(2)
        shot(221)
        get("violation-row").last.click()
        shot(222)
        get("violation-measure").select_option("ABUSE")
        get("measure-until").fill("2026-01-03T13:00")
        get("measure-reason").fill("Оскорбление участника")
        shot(223)
        get("measure-review").click()
        expect(get("violation-card")).to_contain_text("2040 мин.")
        shot(224)
        assert not writes
        get("measure-apply").click()
        expect(get("measure-result")).to_contain_text("Запись ограничения проверена")
        click("Сверить статус операции")
        page.get_by_text("Сверить статус операции", exact=True).wait_for()
        shot(225)
        click("← К нарушениям")
        expect(get("restriction-row")).to_have_count(3)
        get("restriction-row").nth(1).click()
        expect(get("active-count")).to_contain_text("· 2")
        shot(226)
        click("← К нарушениям")
        click("Команды")
        page.get_by_text("/help", exact=True).first.wait_for()
        shot(227)
        click("Создать команду")
        page.get_by_placeholder("/help").fill("/books")
        page.get_by_label("Ответ бота").fill("Встречаемся в пятницу в 19:00.")
        shot(228)
        click("← К командам")
        click("Продолжить черновик")
        expect(page.get_by_placeholder("/help")).to_have_value("/books")
        click("Сохранить команду")
        page.get_by_text("Команда сохранена.", exact=False).wait_for()
        assert history[-1]["name"] == "/books" and not history[-1]["enabled"]
        shot(229)
        card = page.locator("article").filter(has_text="/books")
        card.locator("summary").click()
        card.get_by_text("Включить", exact=True).click()
        page.get_by_text("Команда включена.", exact=True).wait_for()
        card.get_by_text("Удалить команду", exact=True).click()
        shot(230)
        click("Отмена")
        click("Создать команду")
        page.get_by_label("Условие ответа").select_option("keyword")
        page.get_by_placeholder("Привет", exact=True).fill("Расписание")
        page.get_by_label("Ответ бота").fill("Встречи проходят по пятницам.")
        shot(231)
        click("Сохранить автоответ")
        page.get_by_text("Ответ сохранён.", exact=True).wait_for()
        click("Создать команду")
        page.get_by_label("Условие ответа").select_option("welcome")
        page.get_by_label("Ответ бота").fill("Добро пожаловать в книжный клуб!")
        page.get_by_role("checkbox", name="/help").check()
        shot(232)
        click("Сохранить приветствие")
        page.get_by_text("Приветствие сохранено.", exact=True).wait_for()
        assert history[-1]["buttons"] == ["/help"]
        shot(233)
        click("История доставки и изменений")
        click("Проверить результат доставки")
        expect(page.locator("[data-phase]")).to_have_count(3)
        shot(234)
        click("← К командам")
        click("Диагностика очереди")
        shot(235)
        click("← К командам")
        assert not errors
        print("PASS R4 S5", WIDTH)
    except Exception:
        print(errors, page.locator("body").inner_text()[:1200])
        raise


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as pw:
        scenario(pw.chromium.launch(executable_path=which("chromium")))
