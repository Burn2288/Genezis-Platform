"""FUNCTIONAL_TEST against local dist. Use the native device flow from operator_device_confirmation."""
import os
from pathlib import Path
from time import time
from urllib.parse import urlparse

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
from playwright.sync_api import expect, sync_playwright
from r4_root import capture, viewport

DIST = Path(__file__).resolve().parents[1] / "dist"
BASE = "https://local.invalid/app/"
tenant, community, form = "ft-project-78", "fixture-community", "fixture-form"
FORM = "CR-04.form.publish.v1"
ADD = "CR-14.assurance.factor.enrollment.begin.v1"
REVOKE = "CR-14.assurance.factor.revoke.v1"
FIRST, SECOND = "fixture-only-factor-a", "fixture-only-factor-b"


def check(browser):
    context = browser.new_context(viewport=viewport, locale="ru-RU", offline=True, service_workers="block")
    context.add_init_script("Object.defineProperty(navigator, 'onLine', {get: () => true})")
    context.add_cookies([dict(name="genezis_csrf", value="fixture", url=BASE)])
    page = context.new_page()
    page.set_default_timeout(6000)
    errors, challenges, proofs, changes = [], [], [], []
    page.on("pageerror", lambda error: errors.append(str(error)))

    def serve(route):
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

        def ok(**result):
            return route.fulfill(json=dict(request_id="test", correlation_id="fixture", result=result))

        if 'session.read' in path:
            return ok(subject_id='actor', session_id='session', role='member', purpose='STANDARD',
                      version=1, capability_version=1)
        if 'preferences.read' in path:
            return ok(locale='ru', reduced_motion=True, version=1)
        if 'FT.platform.admin' in path:
            return ok(subject_id='actor', global_owner=False, rights=[], spaces=[dict(kind='personal')])
        if 'FT.projects' in path:
            return ok(version=1, selected_project_id=tenant, projects=[
                dict(project_id=tenant, community_id=community, name='Клуб', state='ACTIVE',
                     version=1, step='resource', resource_id=None, binding_id=None, links_stale=False)])
        if 'home.context' in path:
            project = dict(project_id=tenant, name='Клуб', state='ACTIVE', version=1,
                           community_id=community, presentation_role='OWNER', default_locale='ru')
            return ok(subject_id='actor', projects=[project], active_project_id=tenant,
                      active_community_id=community)
        if 'home.read' in path:
            return ok(community_id=community, name='Клуб', description='', publication_state='UNCONFIGURED',
                      grant=dict(state='NONE'), actions=[], observation='UNKNOWN',
                      permitted_actions=[dict(command_id='CR-04.form.versions.list.v1', resource_id=None)])
        if 'onboarding.projection' in path:
            return ok(view='EDITOR', editor=dict(community_id=community, community_version=1,
                      active_form_id=form, active_draft_version=4, current_published_version=None,
                      current_rules_version=None, capabilities=dict(can_draft=True, can_preview=True,
                      can_list_versions=True, can_publish=True)))
        if 'form.versions.list' in path:
            return ok(form_id=form, next_after_version=None,
                      versions=[dict(version=4, state='DRAFT', published_at=None)])
        if 'form.preview' in path:
            return ok(form_id=form, version=4, locale='ru', locale_fallback=False,
                      choices=[dict(choice_id='choice', label='Друзья', kind='KNOWN')],
                      rules_text='Правила', rules_i18n=dict(ru='Правила', en='Rules'))
        if path not in ("/v2/contracts/FT.connection.v1", "/v2/contracts/FT.commands.v1"):
            if "form.publish" in path:
                errors.append("unexpected publication")
            return route.fulfill(status=403, json={})
        assert req.method == "POST" and req.headers["x-csrf-token"] == "fixture"
        q = req.post_data_json
        expires = int(time()) + 120
        if path.endswith("FT.connection.v1"):
            i = len(proofs)
            command = (FORM, ADD, REVOKE)[i]
            assert q["command_id"] == command
            request = q["request"]
            challenge = f"challenge-{i}"
            if q["op"] == "confirm":
                assert len(challenges) == i
                if command == FORM:
                    assert request["scope"]["tenant_id"] == tenant and request["expected_version"] == 4
                    assert request["input"]["form_id"] == form and request["input"]["community_id"] == community
                else:
                    assert q["public_key"] == challenges[0]["public_key"]
                    assert request["request_id"] and request["project_id"] == tenant
                    assert request["expected_version"] == 1 and request["confirming_factor"] == "first"
                    expected = (dict(admission=dict(kind="ADDITIONAL"), factor_kind="STRONG_MFA")
                                if command == ADD else dict(factor_id="second", reason="REPLACED"))
                    assert request["input"] == expected
                challenges.append(q)
                return ok(challenge_id=challenge, enrolling=i == 0, expires_at=expires)
            assert q["op"] == "prove" and q["challenge_id"] == challenge
            assert request == challenges[i]["request"] and q["public_key"] == challenges[0]["public_key"]
            key = Ed25519PublicKey.from_public_bytes(bytes.fromhex(q["public_key"]))
            key.verify(bytes.fromhex(q["signature"]), ("GENEZIS-FT-CONNECTION-V1\n" + challenge).encode())
            proofs.append(f"ftc-fixture-{i}")
            return ok(proof_id=proofs[i], expires_at=expires)

        if q["op"] == "factor_list":
            assert q == dict(op="factor_list", project_id=tenant)
            names = ["first", "second"] if changes == ["begin", "complete"] else ["first"]
            return ok(project_id=tenant, factors=[dict(factor_id=name, version=1) for name in names])
        if q["op"] == "factor_complete":
            assert changes == ["begin"]
            assert q == dict(op="factor_complete", project_id=tenant, enrollment_id="fixture-enrollment",
                             challenge_response="fixture-response", credential=SECOND)
            changes.append("complete")
            return ok(enrollment_id="fixture-enrollment", reference_id="second",
                      state="ACTIVE", version=1, enrollment_version=2)
        assert q["op"] == "factor_apply" and changes in ([], ["begin", "complete"])
        i = 2 if changes else 1
        assert len(proofs) == i + 1 and q["proof_id"] == proofs[i]
        assert q["command_id"] == challenges[i]["command_id"] and q["request"] == challenges[i]["request"]
        assert q["credential"] == FIRST
        request_id = q["request"]["request_id"]
        if i == 1:
            changes.append("begin")
            return ok(request_id=request_id, state="PENDING", version=1, enrollment_id="fixture-enrollment",
                      challenge="fixture-response", expires_at=expires)
        changes.append("revoke")
        return ok(request_id=request_id, reference_id="second", version=2, state="REVOKED")

    context.route("**/*", serve)
    # Bind once via the normal form confirmation, cancel publication, then reuse the stored key.
    page.goto(BASE + "forms")
    panel = page.get_by_test_id("form-publish-stepup-panel")
    page.get_by_role("button", name="Версии и публикация", exact=True).click()
    page.get_by_test_id("form-publish-stepup-start-btn").click()
    panel.get_by_text("Привязать устройство и подтвердить").click()
    expect(page.get_by_test_id("form-publish-confirm-btn")).to_be_enabled()
    panel.get_by_text("Отменить подтверждение").click()
    expect(page.get_by_test_id("form-publish-confirm-btn")).to_be_disabled()

    page.goto(BASE + "profile")
    page.get_by_role("button", name="Настройки", exact=True).click()
    page.get_by_role("button", name="Безопасность и сеансы", exact=True).click()
    summary = page.locator("summary").filter(has_text="Факторы подтверждения")
    summary.click()
    factors = summary.locator("..")

    def click(name):
        factors.get_by_role("button", name=name, exact=True).click()

    for revoke in (False, True):
        click("Показать действующие факторы")
        target = factors.locator('select[name="target"]')
        target.select_option("second" if revoke else "")
        if revoke:
            factors.locator('select[name="reason"]').select_option("REPLACED")
            capture(page, "031")
        expect(factors.locator('select[name="confirming"]')).to_have_value("first")
        click("Продолжить")
        expect(factors.get_by_text("Отозвать фактор second · REPLACED" if revoke else
                                   "Подключить дополнительный фактор", exact=True)).to_be_visible()
        assert len(proofs) == (2 if revoke else 1)
        credential = factors.locator('input[name="credential"]')
        credential.fill(FIRST)
        click("Подтвердить")
        if not revoke:
            repeat = factors.locator('input[name="repeat"]')
            expect(repeat).to_be_visible()
            capture(page, "032")
            credential.fill(SECOND)
            repeat.fill(FIRST)
            click("Подключить")
            expect(factors.get_by_text("Секреты не совпадают.", exact=False)).to_be_visible()
            expect(credential).to_have_value("")
            expect(repeat).to_have_value("")
            assert changes == ["begin"]
            credential.fill(SECOND)
            repeat.fill(SECOND)
            click("Подключить")
        status = "Фактор отозван · second" if revoke else "Фактор подключён · second"
        expect(factors.get_by_text(status, exact=True)).to_be_visible()
    assert changes == ["begin", "complete", "revoke"] and not errors
    context.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=os.environ["FT_BROWSER"])
        try:
            check(browser)
            print("PASS local factor enrollment and revocation with signed device proofs")
        finally:
            browser.close()
