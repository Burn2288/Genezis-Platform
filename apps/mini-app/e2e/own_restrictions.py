"""Local member projection test. Run from apps/mini-app."""
import shutil
import subprocess

from playwright.sync_api import expect, sync_playwright


def main():
    bundle = subprocess.run([
        "node_modules/.bin/esbuild", "--bundle", "--loader=tsx", "--jsx=automatic",
        "--format=iife", "--log-level=error",
    ], input="""
        import { createRoot } from "react-dom/client";
        import { OwnRestrictions } from "./src/screens/OwnRestrictions";
        const root = createRoot(document.querySelector("main"));
        window.show = snapshot => root.render(<OwnRestrictions locale="ru"
          subject="member" tenant="project" community="club" snapshot={snapshot}/>);
    """, text=True, stdout=subprocess.PIPE, check=True).stdout
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=shutil.which("chromium"))
        page = browser.new_page(viewport=dict(width=320, height=740))
        page.set_default_timeout(3000)
        page.set_content("<main></main>")
        page.add_script_tag(content=bundle)
        item = dict(resource="group-" + "a" * 90, until=1700000600, join_blocked=False,
                    messages_blocked=True, media_blocked=False, reason="private-record")
        view = dict(subject_id="member", tenant_id="project", community_id="club",
                    checked_at=1700000000, items=[item])
        show = lambda value: page.evaluate("value => window.show(value)", value)
        show(view)
        page.get_by_text("Мои ограничения").click()
        expect(page.locator("li")).to_have_text("Отправка сообщений")
        expect(page.locator("article")).to_contain_text("UTC")
        expect(page.locator("body")).not_to_contain_text("private-record")
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
        for field in ("subject_id", "tenant_id", "community_id"):
            show({**view, field: "other"})
            expect(page.get_by_role("status")).to_be_visible()
            expect(page.locator("article")).to_have_count(0)
        show(dict(view, items=[]))
        expect(page.get_by_text("Действующих ограничений нет")).to_be_visible()
        show(None)
        expect(page.get_by_role("status")).to_be_visible()
        expect(page.locator("button,form,input")).to_have_count(0)
        browser.close()


if __name__ == "__main__":
    main()
