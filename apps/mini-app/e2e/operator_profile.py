"""Run after npm run build. Local Chromium fixtures only, no Telegram traffic."""
from contextlib import ExitStack
from shutil import which
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright

BASE = 'https://local.invalid/app/'
OWNER = 'fixture-owner'
PROJECT = 'ft-project-club'
COMMUNITY = 'ft-community-club'
SCOPE = dict(kind='TENANT', tenant_id=PROJECT)
SUMMARY = 'Данные профиля и имя'
NOW = '2026-01-02T10:00:00Z'


def check(browser, allowed, resume=False):
    rights = ['portal.profile.self', 'portal.handle.self'] if allowed and not resume else []
    activations = []
    project = dict(project_id=PROJECT, community_id=COMMUNITY, name='Клуб', state='ACTIVE', version=2)
    errors, portal_calls, writes = [], [], []
    projected_versions = []
    profile = None
    state_version = 9
    mine = dict(reservation_id='mine', normalized_handle='my_club', owner_subject_id=OWNER,
                state='CLAIMED', version=4, generation=2)
    handles = [mine, dict(mine, reservation_id='foreign', normalized_handle='fixture_foreign',
                          owner_subject_id='other'),
               dict(mine, reservation_id='old', normalized_handle='fixture_old', state='QUARANTINED')]
    releases = []

    def serve(route):
        nonlocal profile, state_version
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
            personal = dict(project, step='resource', resource_id=None, binding_id=None, links_stale=False)
            if resume:
                personal.update(connection_assurance='DEVICE_ED25519_V1', authority_version=1)
            if q != dict(op='list'):
                assert resume and q == dict(op='activate', project_id=PROJECT, expected_version=2)
                activations.append(q)
                rights.extend(['portal.profile.self', 'portal.handle.self'])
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
        portal_calls.append(command)
        if not allowed:
            return route.fulfill(status=403, json={})
        if command == 'CR-19.portal.projection.v1':
            # community_id routes the request to personal support instead.
            assert data == {}, data
            projected_versions.append(profile['version'] if profile else None)
            return ok(dict(tenant_id=PROJECT, community_id=COMMUNITY, subject_id=OWNER,
                           uid_active=True, op_eligible=False, state_version=state_version,
                           deleted_watermark=0, cache_ack_generation=0, own_profile=profile,
                           handle_records=handles, permitted_actions=rights))
        if command == 'CR-16.handle.claim.v1':
            assert data == dict(handle='book_club') and q['expected_version'] == state_version
            assert 'portal.handle.self' in rights and q['idempotency_key']
            claimed = dict(mine, reservation_id='new', normalized_handle='book_club',
                           state='CLAIMED', owner_subject_id=OWNER, generation=1, version=1)
            handles.append(claimed)
            state_version += 1
            writes.append(command)
            return ok(dict(handle=claimed, state_version=state_version))
        if command == 'CR-16.handle.release.v1':
            assert 'portal.handle.self' in rights and request.headers['x-csrf-token'] == 'fixture'
            assert data == dict(handle='my_club', generation=mine['generation'])
            assert q['expected_version'] == mine['version'] and q['idempotency_key']
            assert q['idempotency_key'] not in releases
            releases.append(q['idempotency_key'])
            if len(releases) == 1:
                mine.update(version=5, generation=3)
                state_version += 1
                return route.fulfill(status=409, json=dict(code='STALE_HANDLE_GENERATION'))
            assert len(releases) == 2
            mine.update(owner_subject_id=None, state='QUARANTINED', version=6)
            writes.append(command)
            state_version += 1
            return ok(dict(handle=mine, state_version=state_version))
        if command in ('CR-15.profile.create.v1', 'CR-15.profile.update.v1'):
            assert q['idempotency_key']
            if command == 'CR-15.profile.create.v1':
                assert profile is None and q['expected_version'] == state_version
                assert data == dict(display_name='Лиса', bio='Читаю', opt_in=True, notice_version='2026-12-08')
                profile = dict(**data, profile_id='fixture-profile', subject_id=OWNER, tenant_id=PROJECT,
                               visibility='PRIVATE', published_fields=[], preferred_badge=None,
                               deleted=False, generation=1, version=1, created_at=NOW,
                               updated_at=NOW, deleted_at=None)
            else:
                assert profile and q['expected_version'] == profile['version']
                assert data == dict(display_name='Лиса', bio='Читаю романы')
                profile.update(**data, version=profile['version'] + 1)
            writes.append(command)
            state_version += 1
            return ok(dict(profile=profile, uid_active=True, state_version=state_version))
        if command == 'CR-16.handle.availability.v1':
            handle = data['handle']
            status = {'my_club': mine['state'], 'book_club': 'AVAILABLE', 'other_club': 'CLAIMED', 'old_club': 'QUARANTINED'}[handle]
            return ok(dict(normalized_handle=handle, available=status == 'AVAILABLE', status_code=status,
                           lookups_used=portal_calls.count(command), lookups_limit=25))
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
        assert not activations
        if resume:
            expect(summary).to_have_count(0)
            assert not portal_calls
            with page.expect_response(lambda r: r.url.endswith('/CR-19.portal.projection.v1')):
                test('profile-resume-project').click()
            expect(summary).to_be_visible()
            expect(summary.locator('..')).to_have_js_property('open', True)
            expect(test('profile-privacy-panel')).to_be_visible()
            expect(test('handle-registry-panel')).to_be_visible()
            assert len(activations) == 1 and portal_calls == ['CR-19.portal.projection.v1']
        else:
            expect(test('profile-resume-project')).to_have_count(0)

        def open_editor(previous_calls):
            expect(summary).to_be_visible()
            expect(summary.locator('..')).to_have_js_property('open', False)
            expect(test('profile-view')).to_have_count(0)
            assert portal_calls == previous_calls, portal_calls
            with page.expect_response(lambda r: r.url.endswith('/CR-19.portal.projection.v1')):
                summary.click()
            expect(summary.locator('..')).to_have_js_property('open', True)
            expect(test('profile-privacy-panel')).to_be_visible()
            expect(test('handle-registry-panel')).to_be_visible()

        if not allowed:
            expect(summary).to_have_count(0)
            for panel in ('profile-view', 'profile-privacy-panel', 'handle-registry-panel'):
                expect(test(panel)).to_have_count(0)
            fits()
        else:
            if not resume:
                open_editor([])
            expect(test('profile-name-input')).to_be_in_viewport(ratio=1)
            assert projected_versions == [None]
            privacy = test('profile-privacy-panel')
            fits()
            name, bio = test('profile-name-input'), test('profile-bio-input')
            name.fill('Лиса')
            bio.fill('Читаю')
            test('profile-create-btn').click()
            visibility = test('profile-visibility')
            expect(visibility).to_have_text('Видно только вам')
            expect(test('profile-create-btn')).to_have_count(0)
            expect(test('profile-save-btn')).to_be_disabled()
            assert projected_versions[-1] == 1
            assert profile['visibility'] == 'PRIVATE' and not profile['published_fields']
            bio.fill('Читаю романы')
            # Collapsing the editor must not discard unsaved changes or fetch them again.
            before_collapse = portal_calls.copy()
            summary.click()
            expect(privacy).to_be_hidden()
            summary.click()
            expect(privacy).to_be_visible()
            expect(bio).to_have_value('Читаю романы')
            assert portal_calls == before_collapse, portal_calls
            test('profile-save-btn').click()
            expect(test('profile-feedback')).to_have_text('Изменения сохранены.')
            expect(bio).to_be_enabled()
            expect(test('profile-save-btn')).to_be_disabled()
            expect(visibility).to_have_text('Видно только вам')
            assert projected_versions[-1] == 2
            before_reload = portal_calls.copy()
            page.reload()
            expect(page.get_by_role('button', name='Настройки', exact=True)).to_be_visible()
            page.wait_for_load_state('networkidle')
            open_editor(before_reload)
            assert projected_versions[-1] == 2
            expect(visibility).to_have_text('Видно только вам')
            expect(name).to_have_value('Лиса')
            expect(bio).to_have_value('Читаю романы')

            share_name = test('profile-share-name')
            share_bio = test('profile-share-bio')
            publish = test('profile-publish-btn')
            expect(privacy.get_by_role('checkbox')).to_have_count(2)
            expect(share_name).not_to_be_checked()
            expect(share_bio).not_to_be_checked()
            expect(publish).to_be_disabled()
            share_name.check()
            expect(publish).to_be_enabled()
            share_name.uncheck()
            expect(publish).to_be_disabled()
            share_bio.check()
            expect(publish).to_be_enabled()
            share_name.check()
            test('profile-audience-select').select_option('PUBLIC')
            expect(share_name).not_to_be_checked()
            expect(share_bio).not_to_be_checked()
            expect(publish).to_be_disabled()
            expect(test('publish-hint')).to_contain_text('выберите поля заново')
            share_name.check()
            expect(publish).to_be_enabled()
            expect(test('publish-hint')).to_contain_text('Проверьте предпросмотр')
            share_name.uncheck()
            publish.evaluate('button => button.click()')
            expect(visibility).to_have_text('Видно только вам')
            query = test('handle-query-input')
            expect(test('handle-check-btn')).to_be_disabled()
            before_check = portal_calls.copy()
            query.fill('@My_CLUB')
            expect(test('handle-owned')).to_have_text('Это ваше имя в GENEZIS')
            expect(test('handle-check-btn')).to_have_count(0)
            expect(test('handle-claim-btn')).to_have_count(0)
            assert portal_calls == before_check
            for item, label in [('other_club', 'Занято'), ('old_club', 'Временно недоступно')]:
                query.fill(item)
                test('handle-check-btn').click()
                expect(test('handle-availability-badge')).to_have_text('@' + item + ' · ' + label)
                expect(test('handle-claim-btn')).to_have_count(0)
            query.fill('@Book_Club')
            expect(test('handle-claim-btn')).to_have_count(0)
            test('handle-check-btn').click()
            expect(test('handle-availability-badge')).to_have_text('@book_club · Свободно')
            expect(test('handle-remaining')).to_have_text('Осталось проверок: 22')
            expect(test('handle-claim-btn')).to_be_enabled()
            fits()
            query.fill('another_name')
            expect(test('handle-remaining')).to_have_count(0)
            expect(test('handle-availability-badge')).to_have_count(0)
            expect(test('handle-claim-btn')).to_have_count(0)
            expect(test('handle-check-btn')).to_be_enabled()
            fits()

            panel = test('handle-registry-panel')
            release = test('handle-release-btn')
            confirm = test('handle-release-confirm')
            expect(release).to_have_count(1)
            assert 'fixture_foreign' not in panel.inner_text() and 'fixture_old' not in panel.inner_text()
            release.click()
            panel.get_by_role('button', name='Отмена', exact=True).click()
            expect(confirm).to_have_count(0)
            assert not releases
            release.click()
            confirm.click()
            expect(test('profile-error')).to_contain_text('Данные изменились')
            expect(release).to_be_enabled()
            expect(confirm).to_have_count(0)
            assert len(releases) == 1
            release.click()
            fits()
            confirm.click()
            expect(test('profile-feedback')).to_contain_text('Имя освобождено')
            expect(release).to_have_count(0)
            expect(confirm).to_have_count(0)
            query.fill('my_club')
            test('handle-check-btn').click()
            expect(test('handle-availability-badge')).to_have_text('@my_club · Временно недоступно')
            expect(test('handle-claim-btn')).to_have_count(0)
            expect(name).to_have_value('Лиса')
            assert len(releases) == 2
            query.fill('book_club')
            test('handle-check-btn').click()
            test('handle-claim-btn').click()
            expect(test('release-hint')).to_contain_text('затем подтвердите')
            expect(release).to_be_enabled()
            release.click()
            expect(confirm).to_be_enabled()
            assert len(releases) == 2
            rights.remove('portal.handle.self')
            test('profile-refresh-btn').click()
            expect(panel).to_have_count(0)
            expect(privacy).to_be_visible()
            fits()

    assert not errors, errors
    if allowed:
        assert writes == ['CR-15.profile.create.v1', 'CR-15.profile.update.v1',
                          'CR-16.handle.release.v1', 'CR-16.handle.claim.v1'], writes
        assert 'CR-15.profile.publish.v1' not in portal_calls
        assert profile['visibility'] == 'PRIVATE' and not profile['published_fields']
    else:
        assert not portal_calls, portal_calls
    print('PASS operator profile 320px', 'self' if allowed else 'no rights')


if __name__ == '__main__':
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=which('chromium'))
        try:
            check(browser, False)
            check(browser, True)
            check(browser, True, resume=True)
        finally:
            browser.close()
