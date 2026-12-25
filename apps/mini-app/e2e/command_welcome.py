"""Run from mini-app after npm ci. Isolated command editor with local fixtures only."""
from pathlib import Path
from shutil import copytree, copy2, which
from subprocess import run
from tempfile import TemporaryDirectory
from urllib.parse import urlparse
from playwright.sync_api import expect, sync_playwright


def check(page, dist):
    target = dict(project_id="project", resource_id="group", binding_id="binding")
    name = "event:new_chat_members"
    calls, history, errors = [], [], []

    def append(key, version, op, reply, buttons):
        history.append(dict(name=key, version=version, op=op, actor="fixture", reply=reply,
                            buttons=buttons, enabled=op == "enable" or version == 3,
                            operation_id=str(len(history)), at=1750000000+len(history)))

    append("/help", 1, "save", "Help", [])
    append("/help", 2, "enable", "Help", [])
    append("/off", 1, "save", "Off", [])

    def serve(route):
        path = urlparse(route.request.url).path
        if path.startswith("/app/"):
            return route.fulfill(path=dist / (path[5:] or "index.html"))
        assert path == "/v2/contracts/FT.commands.v1"
        assert route.request.headers["x-csrf-token"] == "fixture"
        q = route.request.post_data_json
        op = q["op"]
        calls.append(op)
        expected = dict(**target, op=op)
        if op != "list":
            base = len(history)-3
            expected.update(name=name, expected_version=base)
            if op == "save":
                expected.update(reply="Добро пожаловать!")
                if not base:
                    expected.update(buttons=["/help"])
            append(name, base+1, op, "Добро пожаловать!", ["/help"] if base < 2 else [])
        assert q == expected
        log = [dict(status="SUCCESS", **{k: v for k, v in row.items()
                    if k not in ("reply", "buttons", "enabled")}) for row in history]
        current = list({row["name"]: row for row in history}.values())
        route.fulfill(json=dict(correlation_id="fixture", result=dict(
            **target, commands=current, history=history, operations=log)))

    page.set_default_timeout(4000)
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.context.add_cookies([dict(name="genezis_csrf", value="fixture", url="https://local.invalid")])
    page.route("**/*", serve)
    page.goto("https://local.invalid/app/")
    page.get_by_label("Условие ответа").select_option("welcome")
    page.get_by_label("Ответ бота").fill("Добро пожаловать!")
    expect(page.get_by_role("checkbox")).to_have_count(1)
    page.get_by_role("checkbox", name="/help").check()
    expect(page.get_by_role("button", name="/help", exact=True)).to_be_disabled()
    save = page.get_by_role("button", name="Сохранить приветствие")
    save.click()
    card = page.locator("article").filter(has_text="Приветствие новых участников")
    expect(card).to_contain_text("Кнопки · /help")
    card.get_by_text("Включить", exact=True).click()
    expect(card).to_contain_text("v2")
    card.get_by_text("Изменить ответ").click()
    page.get_by_role("checkbox", name="/help").uncheck()
    save.click()
    expect(card).to_contain_text("v3")
    expect(card).not_to_contain_text("/help")
    assert not errors and calls == ["list", "save", "list", "enable", "list", "save", "list"]
    print("PASS welcome + scoped button, preview, enable, button-only edit, readback, no polling")


with TemporaryDirectory(dir=Path.cwd()) as tmp:
    app = Path(tmp)
    copytree("src", app / "src")
    for file in ("tsconfig.json", "vite.config.ts", "package.json"):
        copy2(file, app / file)
    with (app / "src/components/CommandGroups.tsx").open("a") as f:
        f.write("\nexport { Editor };\n")
    with (app / "src/state/sessionContext.tsx").open("a") as f:
        f.write("\nexport { SessionContext };\n")
    (app / "index.html").write_text('<div id="root"></div><script type="module" src="/src/check.tsx"></script>')
    (app / "src/check.tsx").write_text("""
import {createRoot} from "react-dom/client";
import {Editor} from "./components/CommandGroups";
import {SessionContext, type SessionContextValue} from "./state/sessionContext";
createRoot(document.getElementById("root")!).render(
  <SessionContext.Provider value={{subjectId:"fixture"} as SessionContextValue}>
    <Editor target={{project_id:"project", resource_id:"group", binding_id:"binding"}}
      groupLabel="Fixture" bot="bot" scope="fixture" observable={false}/>
  </SessionContext.Provider>);
""")
    run(["npm", "run", "build"], cwd=app, check=True)
    with sync_playwright() as api:
        browser = api.chromium.launch(executable_path=which("chromium"))
        check(browser.new_page(viewport=dict(width=320, height=720)), app / "dist")
        browser.close()
