"""Local CR-15 publication and visibility isolation. Run after npm run build."""
from contextlib import ExitStack
from shutil import which
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright
from operator_profile import BASE, OWNER, PROJECT, COMMUNITY, SCOPE, SUMMARY


def check(browser):
    rights = ['portal.profile.self', 'portal.profile.visible']
    errors, writes = [], []
    mode = 'ok'
    profile = dict(profile_id='prof-one', subject_id=OWNER, tenant_id=PROJECT, generation=1,
                   version=1, visibility='PRIVATE', published_fields=[], deleted=False,
                   display_name='Лиса', bio='Закрытая биография', preferred_badge=None)
    project = dict(project_id=PROJECT, community_id=COMMUNITY, name='Клуб', state='ACTIVE', version=2)

    def serve(route):
        nonlocal profile
        request = route.request
        url = urlparse(request.url)
        path = url.path
        if url.netloc != 'local.invalid':
            errors.append('External request')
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

        def ok(result):
            route.fulfill(json=dict(request_id='test', result=result, correlation_id='fixture'))

        if 'session.read' in path:
            return ok(dict(subject_id=OWNER, session_id='fixture-session', role='member',
                           purpose='STANDARD', version=1, capability_version=1))
        if 'FT.platform.admin' in path:
            return ok(dict(subject_id=OWNER, global_owner=False, rights=[], spaces=[dict(kind='personal')]))
        if 'preferences.read' in path:
            return ok(dict(locale='ru', reduced_motion=True, version=1))
        q = request.post_data_json
        if 'FT.projects' in path:
            assert q == dict(op='list')
            personal = dict(project, step='resource', resource_id=None, binding_id=None, links_stale=False)
            return ok(dict(version=2, selected_project_id=PROJECT, projects=[personal]))
        if 'home.context' in path:
            return ok(dict(subject_id=OWNER, active_project_id=PROJECT, active_community_id=COMMUNITY,
                           projects=[dict(project, presentation_role='OWNER', default_locale='ru')]))
        assert q['scope'] == SCOPE, path
        data = q['input']
        if 'home.read' in path:
            assert data == dict(community_id=COMMUNITY)
            return ok(dict(community_id=COMMUNITY, name=project['name'], description='',
                           publication_state='UNCONFIGURED', grant=dict(state='NONE'), actions=[],
                           observation='UNKNOWN', permitted_actions=[
                               dict(command_id=right, resource_id=None) for right in rights]))

        command = path.rsplit('/', 1)[-1]
        if command == 'CR-19.portal.projection.v1':
            assert data == {}
            return ok(dict(tenant_id=PROJECT, subject_id=OWNER, state_version=10 + profile['version'],
                           permitted_actions=rights, own_profile=profile, handle_records=[]))
        if command == 'CR-15.profile.lookup.v1':
            assert 'portal.profile.visible' in rights
            assert data == dict(profile_id='prof-one', expected_generation=1, caller_audience='COMMUNITY')
            if mode == 'denied' or profile['visibility'] == 'PRIVATE':
                return route.fulfill(status=404, json={})
            return ok(dict(profile_id='wrong' if mode == 'id' else 'prof-one',
                           visibility='PUBLIC' if mode == 'audience' else 'COMMUNITY',
                           generation=2 if mode == 'generation' else 1,
                           version=1 if mode == 'version' else profile['version'], uid_active=True,
                           published_fields=['display_name'], fields=dict(display_name='Лиса',
                           bio='Лишнее поле', subject_id=OWNER), state_version=12))
        if command in ('CR-15.profile.publish.v1', 'CR-15.profile.unpublish.v1'):
            assert 'portal.profile.self' in rights and request.headers['x-csrf-token'] == 'fixture'
            assert q['expected_version'] == profile['version'] and q['idempotency_key']
            if command == 'CR-15.profile.publish.v1':
                assert data == dict(published_fields=['display_name'], visibility='COMMUNITY')
                profile.update(data)
            else:
                assert data == {}
                profile.update(published_fields=[], visibility='PRIVATE')
            writes.append(command)
            profile['version'] += 1
            return ok(dict(profile=profile, uid_active=True, state_version=10 + profile['version']))
        errors.append(command)
        route.fulfill(status=403, json={})

    with ExitStack() as cleanup:
        page = browser.new_page(locale='ru-RU', viewport=dict(width=320, height=740))
        cleanup.callback(page.context.close)
        page.context.add_cookies([dict(name='genezis_csrf', value='fixture', url=BASE)])
        page.set_default_timeout(5000)
        page.on('pageerror', lambda error: errors.append(str(error)))
        page.route('**/*', serve)
        cleanup.callback(page.unroute_all, behavior='wait')
        test = page.get_by_test_id

        def fits():
            assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')

        page.goto(BASE)
        page.locator('.ft-project-name').wait_for()
        page.get_by_role('button', name='Профиль', exact=True).click()
        expect(page).to_have_url(BASE + 'profile')
        expect(page.get_by_role('button', name='Настройки', exact=True)).to_be_visible()
        page.wait_for_load_state('networkidle')
        summary = page.locator('main summary').filter(has_text=SUMMARY)
        page.context.grant_permissions(['clipboard-read', 'clipboard-write'], origin='https://local.invalid')
        summary.click()
        expect(test('profile-share-name')).to_be_visible()
        expect(test('profile-view-published')).to_have_count(0)
        test('profile-share-name').check()
        expect(test('profile-preview').locator('dd')).to_have_text(['Лиса'])
        test('profile-publish-btn').click()
        test('profile-view-published').click()
        result = test('publication-result')
        expect(result.locator('dd')).to_have_text(['Лиса'])
        assert 'биография' not in result.inner_html() and 'Лишнее' not in result.inner_html()
        test('publication-copy').click()
        expect(test('publication-message')).to_contain_text('Код скопирован')
        code = page.evaluate('navigator.clipboard.readText()')
        assert code == 'GENEZIS:COMMUNITY:prof-one:1:2'
        fits()

        def open_code():
            test('published-profile').locator('summary').click()
            test('publication-code').fill(code)
            test('publication-open').click()

        # The viewer has no self capability and must never receive the editor.
        rights.remove('portal.profile.self')
        test('profile-refresh-btn').click()
        open_code()
        expect(test('profile-privacy-panel')).to_have_count(0)
        expect(result.locator('dd')).to_have_text(['Лиса'])
        assert 'Лишнее' not in result.inner_html() and OWNER not in result.inner_html()
        expect(test('publication-copy')).to_have_count(0)
        for mode in ('denied', 'generation', 'version', 'id', 'audience'):
            test('publication-open').click()
            expect(test('publication-message')).to_contain_text('недоступна')
            expect(result).to_have_count(0)
        rights.append('portal.profile.self')
        mode = 'ok'
        test('profile-refresh-btn').click()
        test('profile-view-published').click()
        expect(result).to_be_visible()
        test('profile-withdraw-btn').click()
        expect(test('profile-visibility')).to_have_text('Видно только вам')
        expect(result).to_have_count(0)
        expect(test('profile-bio-input')).to_have_value('Закрытая биография')
        open_code()
        expect(test('publication-message')).to_contain_text('недоступна')
        expect(result).to_have_count(0)
        rights.remove('portal.profile.visible')
        test('profile-refresh-btn').click()
        expect(test('published-profile')).to_have_count(0)
        expect(test('profile-privacy-panel')).to_be_visible()
        assert writes == ['CR-15.profile.publish.v1', 'CR-15.profile.unpublish.v1']
        assert not errors, errors
        print('PASS publication, visible-only lookup, isolation and withdrawal at 320px')


if __name__ == '__main__':
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=which('chromium'))
        try:
            check(browser)
        finally:
            browser.close()
