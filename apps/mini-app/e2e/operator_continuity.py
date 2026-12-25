"""Run after npm run build. Virtual time, local responses, no Telegram traffic."""
from contextlib import ExitStack
from datetime import datetime, timedelta, timezone
from shutil import which
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright

BASE = 'https://local.invalid/app/'
START = datetime(2026, 1, 2, 10, tzinfo=timezone.utc)
SESSION = 'fixture-session'
PROJECT, COMMUNITY = 'ft-project-club', 'ft-community-club'
SCOPE = dict(kind='TENANT', tenant_id=PROJECT)
REFRESH = '/v2/contracts/CR-02.session.refresh.v1'


def iso(seconds):
    return (START + timedelta(seconds=seconds)).isoformat().replace('+00:00', 'Z')


def check(browser, mode):
    errors, refreshes = [], []
    expires, version = 900, 1
    with ExitStack() as cleanup:
        page = browser.new_page(locale='ru-RU', viewport=dict(width=384, height=590))
        cleanup.callback(page.context.close)
        page.set_default_timeout(5000)
        page.context.add_cookies([dict(name='genezis_csrf', value='fixture', url=BASE)])
        page.on('pageerror', lambda error: errors.append(str(error)))
        page.add_init_script("window.Telegram = {WebApp: {initData: 'fixture'}}")
        page.clock.install(time=START - timedelta(seconds=1))
        page.clock.pause_at(START)

        def serve(route):
            nonlocal expires, version
            request = route.request
            url = urlparse(request.url)
            path = url.path
            if url.netloc != 'local.invalid':
                errors.append('Unexpected external request')
                return route.abort()
            if path.startswith('/app/assets/'):
                return route.fulfill(path='dist/' + path[5:])
            if path.startswith('/app/vendor'):
                return route.fulfill(body='', content_type='application/javascript')
            if path.startswith('/app/'):
                return route.fulfill(path='dist/index.html')
            if path == '/v2/runtime':
                return route.fulfill(json=dict(environment='pilot', ft_operator_profile=True,
                                               capabilities=dict(synthetic_personas=False)))

            q = request.post_data_json

            def ok(result):
                route.fulfill(json=dict(request_id=q.get('request_id', 'fixture'), result=result,
                                        correlation_id='fixture'))

            if path in ('/v2/contracts/CR-02.session.read.v1', REFRESH):
                now = (page.evaluate('Date.now()') - START.timestamp() * 1000) / 1000
                if path == REFRESH:
                    refreshes.append(now)
                if now >= expires:
                    return route.fulfill(status=401, json=dict(code='SESSION_EXPIRED'))
                if path == REFRESH:
                    assert request.method == 'POST' and request.headers['x-csrf-token'] == 'fixture'
                    assert q['scope'] == dict(kind='GLOBAL_OWNER')
                    assert q['input'] == dict(session_id=SESSION)
                    assert q['expected_version'] == version and q['idempotency_key']
                    version += 1
                    expires = int(now) + 900
                    return ok(dict(session_id=SESSION, state='ACTIVE', version=version,
                                   expires_at=iso(expires)))
                return ok(dict(subject_id='fixture-owner', session_id=SESSION, role='member',
                               purpose='STANDARD', scope_kind='GLOBAL_OWNER', tenant_id=None,
                               environment='pilot', telegram_user_id=101, owner_bootstrap_required=False,
                               csrf_token='fixture', audience_bot_id='fixture-bot', version=version,
                               capability_version=1, expires_at=iso(expires)))
            if 'FT.platform.admin' in path:
                return ok(dict(subject_id='fixture-owner', global_owner=False, rights=[],
                               spaces=[dict(kind='personal')]))
            if 'preferences.read' in path:
                return ok(dict(locale='ru', reduced_motion=True, version=1))
            if 'home.context' in path:
                summary = dict(project_id=PROJECT, community_id=COMMUNITY, name='Клуб читателей',
                               state='ACTIVE', version=1, presentation_role='OWNER', default_locale='ru')
                return ok(dict(subject_id='fixture-owner', projects=[summary],
                               active_project_id=PROJECT, active_community_id=COMMUNITY))
            if 'home.read' in path:
                assert q['scope'] == SCOPE and q['input']['community_id'] == COMMUNITY
                return ok(dict(community_id=COMMUNITY, name='Клуб читателей', description='',
                               publication_state='UNCONFIGURED', grant=dict(state='NONE'),
                               actions=[], observation='UNKNOWN', permitted_actions=[
                                   dict(command_id='CR-04.form.versions.list.v1', resource_id=None)]))
            if 'onboarding.projection' in path:
                assert q['scope'] == SCOPE and q['input'] == dict(community_id=COMMUNITY, view='EDITOR')
                return ok(dict(view='EDITOR', editor=dict(
                    community_id=COMMUNITY, community_version=1, active_form_id=None,
                    active_draft_version=None, current_published_version=None, current_rules_version=None,
                    capabilities=dict(can_draft=True, can_preview=True, can_list_versions=True, can_publish=True))))
            errors.append(path)
            route.fulfill(status=403, json={})

        page.route('**/*', serve)
        cleanup.callback(page.unroute_all, behavior='wait')
        page.goto(BASE + 'forms')
        page.get_by_role('button', name='Создать анкету', exact=True).click()
        heading = page.get_by_test_id('form-editor-heading-ru')
        draft = 'Book club'
        heading.press_sequentially(draft)

        def check_draft():
            expect(page).to_have_url(BASE + 'forms')
            expect(page.get_by_test_id('form-config-view')).to_contain_text('Клуб читателей')
            expect(heading).to_have_value(draft)
            expect(page.get_by_test_id('telegram-reopen')).to_have_count(0)

        check_draft()
        page.clock.run_for(779_000)
        if mode == 'hidden':
            # Recent trusted input before backgrounding isolates the visibility guard.
            page.keyboard.type('!')
            expect(heading).to_have_value(draft + '!')
            page.evaluate("""() => {
                Object.defineProperty(document, 'hidden', {value: true});
                Object.defineProperty(document, 'visibilityState', {value: 'hidden'});
                document.dispatchEvent(new Event('visibilitychange'));
            }""")
        assert page.evaluate('document.hidden') == (mode == 'hidden')
        page.clock.run_for(1_000)
        assert not refreshes, (mode, refreshes)
        if mode == 'active':
            expect(heading).to_be_focused()
            # Keep typing across the renewal window, including after the response.
            for _ in range(12):
                page.keyboard.type('ab')
                draft += 'ab'
                page.clock.run_for(10_000)
                if refreshes:
                    page.wait_for_load_state('networkidle')
                check_draft()
            page.wait_for_load_state('networkidle')
            assert len(refreshes) == 1 and 780 <= refreshes[0] < 900, ('active refreshes', refreshes)
            assert version == 2 and expires > 905
        else:
            page.clock.run_for(120_000)
        page.clock.run_for(5_000)
        page.wait_for_load_state('networkidle')
        assert page.evaluate('Date.now()') == START.timestamp() * 1000 + 905_000
        if mode == 'active':
            check_draft()
            page.keyboard.type('!')
            draft += '!'
            check_draft()

    assert not errors, (mode, errors)
    assert len(refreshes) == (1 if mode == 'active' else 0), (mode, refreshes)
    print('PASS continuity', mode, 'refresh seconds', refreshes)


if __name__ == '__main__':
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=which('chromium'))
        try:
            for scenario in ('idle', 'hidden', 'active'):
                check(browser, scenario)
        finally:
            browser.close()
