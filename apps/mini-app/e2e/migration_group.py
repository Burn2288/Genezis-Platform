"""Run from mini-app after npm ci. Build the real screen in an isolated copy."""
from pathlib import Path
from shutil import copytree, copy2, which
from subprocess import run
from tempfile import TemporaryDirectory
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright


def check(browser, dist):
    page = browser.new_page(viewport=dict(width=320, height=700))
    page.set_default_timeout(3500)
    calls, errors = [], []
    page.on("pageerror", lambda error: errors.append(str(error)))
    project = "ft-project-test"
    groups = ["one", "two", "unbound", "channel"]

    def serve(route):
        path = urlparse(route.request.url).path
        if path.startswith("/app/assets/") or path == "/app/":
            return route.fulfill(path=dist / (path[5:] or "index.html"))
        body = route.request.post_data_json
        scope = dict(kind="TENANT", tenant_id=project)
        if path == "/v2/contracts/CR-01.resource.read.v1":
            result = dict(items=[dict(resource_id=g, community_id="community", name=g,
                                      resource_type="CHANNEL" if g == "channel" else "GROUP",
                                      state="VERIFIED", provider_chat_id="-1", is_administrator=True)
                                 for g in groups])
        elif path == "/v2/contracts/CR-01.binding.list.v1":
            result = dict(items=[dict(project_id=project, primary_resource_id=g, binding_state="ACTIVE",
                                      bot_id="bot", binding_id=g, custody_receipt_id="fixture",
                                      binding_epoch=1, credential_epoch=1) for g in groups if g != "unbound"])
        elif path == "/v2/contracts/CR-06.migration.projection.v1":
            group = body["input"]["resource_id"]
            calls.append(group)
            scope["resource_id"] = group
            assert body["input"] == dict(community_id="community", resource_id=group)
            common = dict(tenant_id=project, community_id="community", resource_id=group)
            states = ["UNVERIFIED_UNKNOWN"]
            if group == "one":
                states += ["VERIFIED_ELIGIBLE", "VERIFIED_ELIGIBLE", "EXCLUDED_OR_EXEMPT"]
            candidates = [dict(**common, candidate_id=str(i), subject_id="private-fixture-"+str(i),
                               verification=state, eligible=state == "VERIFIED_ELIGIBLE")
                          for i, state in enumerate(states)]
            if len(calls) == 3:
                candidates[0]["resource_id"] = "foreign"
            counts = dict(verified_count=states.count("VERIFIED_ELIGIBLE"), unverified_count=1,
                          excluded_count=states.count("EXCLUDED_OR_EXEMPT"))
            resource = dict(**common, resource_kind="SUPERGROUP", candidate_count=len(states), **counts)
            summary = dict(**counts, total_candidates=len(states),
                           coverage_state="PARTIAL" if group == "one" else "UNKNOWN")
            result = dict(tenant_id=project, community_id="community", candidates=candidates,
                          resources=[resource], coverage_summary=summary, plans=[], active_plan=None,
                          cohort_items=[], permitted_actions=["migration.read"])
        else:
            errors.append(path)
            return route.abort()
        assert body["scope"] == scope and "idempotency_key" not in body
        route.fulfill(json=dict(result=result, request_id=body["request_id"], correlation_id="test"))

    page.route("**/*", serve)
    page.goto("https://local.invalid/app/")
    select = page.get_by_test_id("migration-group")
    coverage = page.get_by_test_id("group-coverage")
    expect(select.locator("option")).to_have_count(3)
    assert not calls
    select.select_option("one")
    for text in ["Частичный охват", "Записей всего · 4", "Подтверждённых участников · 2",
                 "Исключено · 1", "Не проверено · 1"]:
        expect(coverage).to_contain_text(text)
    expect(coverage).not_to_contain_text("private-fixture")
    select.select_option("two")
    expect(coverage).to_contain_text("Охват неизвестен")
    expect(coverage).to_contain_text("Допущено · 0")
    select.select_option("one")
    expect(page.get_by_role("alert")).to_be_visible()
    expect(coverage).to_have_count(0)
    assert calls == ["one", "two", "one"] and not errors, (calls, errors)
    print("PASS verified group selection, partial/unknown coverage, rejected foreign record, no writes")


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
import {PersonalMigrationView} from "./screens/PersonalMigrationView";
createRoot(document.getElementById("root")!).render(<PersonalMigrationView
  locale="ru" subjectId="actor" project={{project_id:"ft-project-test", community_id:"community",
  name:"test", state:"ACTIVE", version:1, links_stale:false, resource_id:null, binding_id:null, step:"commands"}}/>);
""")
        run([which("npm") or "npm", "run", "build"], cwd=app, check=True)
        with sync_playwright() as api:
            chromium = api.chromium.launch(executable_path=which("chromium"))
            check(chromium, app / "dist")
            chromium.close()
