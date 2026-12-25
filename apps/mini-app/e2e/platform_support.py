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
               kind="COMPLAINT", state="OPEN", assignment="MINE",
               created=1700000000, updated=1700000100)

    def serve(route):
        req = route.request
        if req.url == origin + "/":
            return route.fulfill(content_type="text/html", body='<div id="root"></div>')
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
            result.update(card=dict(row, body="Текст обращения", resolution=None))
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
        page.get_by_label("Все назначения").select_option("MINE")
        page.get_by_text("Показать").click()
        expect(ticket).to_be_visible()
        filters = dict(view="QUEUE", offset=0, q="p1", kind="COMPLAINT", state="OPEN", assignment="MINE")
        assert calls[-1] == filters
        ticket.click()
        expect(body).to_be_visible()
        assert calls[-1] == dict(view="CARD", tenant_id="p1", ticket_id="t1")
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
