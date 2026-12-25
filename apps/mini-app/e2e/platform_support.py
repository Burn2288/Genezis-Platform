"""Run from apps/mini-app. Exercise the standalone component against a fake contract."""
import shutil
import subprocess

from playwright.sync_api import expect, sync_playwright


def main():
    bundle = subprocess.run([
        "node_modules/.bin/esbuild", "--bundle", "--loader=tsx", "--jsx=automatic",
        "--format=iife", "--define:import.meta.env={}", "--log-level=error",
    ], input="""
        import {createRoot} from "react-dom/client";
        import {PlatformSupport} from "./src/components/PlatformSupport";
        createRoot(document.getElementById("root")).render(
            <PlatformSupport locale="ru" subjectId="staff"/>);
    """, text=True, stdout=subprocess.PIPE, check=True).stdout
    origin = "https://local.invalid"
    calls = []
    denied = False
    row = dict(ticket_id="t1", tenant_id="p1", project="Клуб", title="Проверка",
               kind="COMPLAINT", state="OPEN", assignment="UNASSIGNED",
               created=1700000000, updated=1700000100)

    extra = dict(version=1, assignees=["a", "b"], can_reply=True, messages=[], notes=[],
                 can_note=True, can_close=True, can_reopen=False, resolution=None)
    extra["messages"] = [dict(body="Первое уточнение", customer=True, created=1700000010),
                         dict(body="Первый ответ", customer=False, created=1700000020)]
    extra["diagnostics"] = [dict(operation_id="operation-1", visibility="OP_REDACTED",
                                 created=1700000030, summary="PRIVATE-CONTENT"),
                            dict(operation_id="private-op", visibility="INTERNAL", created=1700000031)]
    keys = set()

    def serve(route):
        req = route.request
        if req.url == origin + "/":
            return route.fulfill(content_type="text/html", body='<div id="root"></div>')
        if req.url in [origin + "/v2/contracts/CR-11.ticket." + op + ".v1" for op in ("assign", "reply", "close", "reopen")]:
            data = req.post_data_json
            assert req.headers["x-csrf-token"] == "fixture"
            assert data["scope"] == dict(kind="TENANT", tenant_id="p1")
            assert data["expected_version"] == extra["version"]
            assert data["idempotency_key"] and data["idempotency_key"] not in keys
            keys.add(data["idempotency_key"])
            result = {}
            if req.url.endswith("assign.v1"):
                staff = "a" if extra["version"] == 1 else "b"
                assert data["input"] == dict(ticket_id="t1", assignee_id=staff, reason_code="TRIAGE_ASSIGNED")
                row.update(state="ASSIGNED", assignment="ASSIGNED")
                extra.update(assignee_id=staff, assignees=["b" if staff == "a" else "a"])
            elif req.url.endswith("close.v1"):
                assert data["input"] == dict(ticket_id="t1", resolution_note="Готово")
                row.update(state="CLOSED")
                extra.update(can_note=False, can_reply=False, can_close=False, can_reopen=True,
                             resolution="Готово", assignees=[])
            elif req.url.endswith("reopen.v1"):
                assert data["input"] == dict(ticket_id="t1", body="Уточнение")
                row.update(state="OPEN", assignment="UNASSIGNED")
                extra.update(can_note=True, can_reply=True, can_close=True, can_reopen=False,
                             resolution=None, assignees=["a", "b"], assignee_id=None)
                extra["messages"].extend(dict(body=b, customer=False) for b in ("Готово", "Уточнение"))
            else:
                internal = extra["version"] == 4
                body = "Для команды" if internal else "Здравствуйте"
                visibility = "INTERNAL" if internal else "PUBLIC"
                assert data["input"] == dict(ticket_id="t1", body=body, visibility=visibility)
                result["message_id"] = "m" + str(extra["version"])
                if internal:
                    extra["notes"].append(body)
                else:
                    extra["messages"].append(dict(body=body, customer=False))
            extra["version"] += 1
            result["ticket"] = dict(row, **extra, resolution_note=extra["resolution"])
            if result.get("message_id"):
                result["ticket"]["messages"] = [dict(message_id=result["message_id"], author_subject_id="staff",
                                                     visibility=visibility, body=body)]
            elif req.url.endswith("reopen.v1"):
                result["ticket"]["messages"] = [dict(author_subject_id="staff", visibility="PUBLIC",
                                                     body=m["body"]) for m in extra["messages"]]
            return route.fulfill(json=dict(request_id=data["request_id"], correlation_id="test", result=result))
        if req.url != origin + "/v2/contracts/FT.platform.admin.v1":
            return route.abort()
        assert req.headers["x-contract-version"] == "1"
        assert req.headers["x-csrf-token"] == "fixture"
        data = req.post_data_json
        assert data["operation"] == "support"
        calls.append(data["input"])
        if denied:
            return route.fulfill(status=403, json=dict(code="FORBIDDEN", retryable=False))
        result = dict(subject_id="staff")
        if calls[-1]["view"] == "QUEUE":
            result.update(items=[row], total=1, offset=0, limit=20)
        else:
            result.update(card=dict(row, body="Текст обращения", **extra))
        route.fulfill(json=dict(request_id=data["request_id"], correlation_id="test", result=result))

    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=shutil.which("chromium"))
        page = browser.new_page(viewport={"width": 320, "height": 740})
        page.set_default_timeout(4000)
        page.context.add_cookies([dict(name="genezis_csrf", value="fixture", url=origin)])
        page.route("**/*", serve)
        page.goto(origin)
        page.add_script_tag(content=bundle)
        ticket = page.get_by_text("Проверка", exact=True)
        body = page.get_by_text("Текст обращения")
        page.get_by_text("Обращения клиентов").click()
        expect(ticket).to_be_visible()
        expect(body).to_have_count(0)
        page.get_by_role("searchbox").fill("p1")
        page.get_by_label("Все категории").select_option("COMPLAINT")
        page.get_by_label("Все статусы").select_option("OPEN")
        page.get_by_label("Все назначения").select_option("UNASSIGNED")
        page.get_by_text("Показать").click()
        expect(ticket).to_be_visible()
        filters = dict(view="QUEUE", offset=0, q="p1", kind="COMPLAINT", state="OPEN", assignment="UNASSIGNED")
        assert calls[-1] == filters
        ticket.click()
        expect(body).to_be_visible()
        assert calls[-1] == dict(view="CARD", tenant_id="p1", ticket_id="t1")
        expect(page.get_by_text("История переписки")).to_be_visible()
        expect(page.get_by_text("Часы поддержки уточняются")).to_be_visible()
        history = page.locator("article > h3 ~ p")
        expect(history.nth(0)).to_contain_text("Текст обращения")
        expect(history.nth(1)).to_contain_text("Первое уточнение")
        expect(history.nth(2)).to_contain_text("Первый ответ")
        expect(history.nth(2).locator("small")).to_be_visible()
        expect(page.get_by_text("Операция · operation-1")).to_be_visible()
        expect(page.get_by_text("PRIVATE-CONTENT")).to_have_count(0)
        expect(page.get_by_text("private-op", exact=False)).to_have_count(0)
        extra.pop("diagnostics")
        page.get_by_text("Обновить", exact=True).click()
        expect(page.get_by_text("Связанная диагностика")).to_have_count(0)
        expect(body).to_be_visible()
        for staff, action in [("a", "Назначить"), ("b", "Переназначить")]:
            page.get_by_label("Сотрудник", exact=True).select_option(staff)
            page.get_by_role("button", name=action, exact=True).click()
            expect(page.get_by_label("Сотрудник", exact=True).locator(f'option[value="{staff}"]')).to_have_count(0)
        page.get_by_label("Ответ клиенту").fill("Здравствуйте")
        page.get_by_text("Отправить ответ").click()
        expect(page.get_by_text("Ответ отправлен")).to_be_visible()
        expect(page.locator("article p").filter(has_text="Здравствуйте")).to_be_visible()
        page.get_by_label("Внутренняя заметка").fill("Для команды")
        page.get_by_text("Добавить заметку").click()
        expect(page.get_by_text("Заметка сохранена")).to_be_visible()
        expect(page.locator("article p").filter(has_text="Для команды")).to_contain_text("Только команде")
        page.get_by_label("Итог для клиента").fill("Готово")
        page.get_by_text("Закрыть обращение").click()
        expect(page.get_by_text("Статус · Закрыто")).to_be_visible()
        expect(page.get_by_label("Внутренняя заметка")).to_have_count(0)
        expect(page.get_by_label("Ответ клиенту")).to_have_count(0)
        page.get_by_label("Новое сообщение клиенту").fill("Уточнение")
        page.get_by_role("button", name="Открыть повторно").click()
        expect(page.get_by_text("Обращение открыто повторно")).to_be_visible()
        expect(page.get_by_text("Статус · Открыто", exact=True)).to_be_visible()
        expect(page.locator("article p").filter(has_text="Готово")).to_be_visible()
        assert len(keys) == 6
        page.get_by_text("К очереди").click()
        expect(ticket).to_be_visible()
        assert calls[-1] == filters
        denied = True
        ticket.click()
        expect(page.get_by_role("alert")).to_have_text("Доступ к данным не подтверждён")
        expect(ticket).to_have_count(0)
        expect(body).to_have_count(0)
        browser.close()


if __name__ == "__main__":
    main()
