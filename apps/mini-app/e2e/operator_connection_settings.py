"""Run after npm run build. Chromium uses only local assets and synthetic responses."""
from shutil import which
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright

URL = 'https://local.invalid/app/setup'
PROJECT, COMMUNITY = 'ft-project-club', 'ft-community-club'


def check(browser, width, case):
    project = dict(project_id=PROJECT, community_id=COMMUNITY, name='Книжный клуб',
                   state='ACTIVE', presentation_role='OWNER', default_locale='ru', version=2)
    entry = dict(project, connection_assurance='DEVICE_ED25519_V1', authority_version=9,
                 step='resource', resource_id=None, binding_id=None, links_stale=False)
    workspace = dict(version=12, selected_project_id=PROJECT, projects=[entry])
    if case == 'project':
        other = dict(entry, project_id='ft-project-other', community_id='ft-community-other', name='Театр')
        workspace['projects'].append(other)
        workspace['selected_project_id'] = other['project_id']
    elif case == 'community':
        entry['community_id'] = 'ft-community-other'

    errors, operations = [], []
    page = browser.new_page(locale='ru-RU', viewport=dict(width=width, height=740))
    page.context.add_cookies([dict(name='genezis_csrf', value='fixture', url=URL)])
    page.on('pageerror', lambda error: errors.append(str(error)))
    page.set_default_timeout(5000)

    def serve(route):
        request = route.request
        url = urlparse(request.url)
        path = url.path
        if url.netloc != 'local.invalid':
            errors.append('external request')
            return route.abort()
        if request.method == 'GET':
            if path.startswith('/app/assets/'):
                return route.fulfill(path='dist/' + path[5:])
            if path.startswith('/app/vendor'):
                return route.fulfill(body='', content_type='application/javascript')
            if path == '/app/setup':
                return route.fulfill(path='dist/index.html')
            if path == '/v2/runtime':
                return route.fulfill(json=dict(environment='pilot', ft_operator_profile=True,
                                               capabilities=dict(synthetic_personas=False)))

        def ok(result):
            return route.fulfill(json=dict(request_id='fixture', result=result, correlation_id='fixture'))

        if 'session.read' in path:
            return ok(dict(subject_id='owner', session_id='fixture', role='member',
                           purpose='STANDARD', version=1, capability_version=1))
        if 'FT.platform.admin' in path:
            assert request.post_data_json['operation'] == 'context'
            return ok(dict(subject_id='owner', global_owner=False, rights=[], spaces=[dict(kind='personal')]))
        if 'preferences.read' in path:
            return ok(dict(locale='ru', reduced_motion=True, version=1))
        if 'home.context' in path:
            return ok(dict(subject_id='owner', projects=[project], active_project_id=PROJECT,
                           active_community_id=COMMUNITY))
        if 'FT.projects' in path:
            q = request.post_data_json
            operations.append(q['op'])
            if q == dict(op='list'):
                return ok(workspace)
            assert case == 'match' and request.headers['x-csrf-token'] == 'fixture'
            assert q == dict(op='activate', project_id=PROJECT, expected_version=workspace['version'])
            return ok(dict(workspace, project_id=PROJECT, activation_operation_id='fixture'))
        if 'home.read' in path:
            return ok(dict(community_id=COMMUNITY, name=project['name'], description='',
                           publication_state='UNCONFIGURED', actions=[], grant=dict(state='NONE'),
                           observation='UNKNOWN', permitted_actions=[]))
        if 'project.read' in path:
            return ok(dict(project, resource_setup=None))
        if 'resource.read' in path or 'binding.list' in path:
            return ok(dict(items=[]))
        if 'custody.status' in path:
            return ok(dict(receipts=[]))
        errors.append(path)
        route.fulfill(status=403, json={})

    def settled():
        page.wait_for_load_state('networkidle')
        expect(page).to_have_url(URL)
        assert not errors, errors
        assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')

    page.route('**/*', serve)
    try:
        page.goto(URL)
        main = page.locator('main')
        button = main.get_by_test_id('setup-open-connection')
        wizard = main.get_by_role('heading', name='Зарегистрировать группу', exact=True)
        settled()
        expect(wizard).to_have_count(0)
        assert all(op == 'list' for op in operations), operations
        if case == 'match':
            expect(button).to_be_visible()
            assert operations and all(op == 'list' for op in operations), operations
            button.click()
            expect(wizard).to_be_visible()
            expect(main.get_by_label('Название группы')).to_be_visible()
            settled()
            assert operations.count('activate') == 1, operations
            summary = main.locator('details > summary').filter(has_text='Дополнительные настройки')
            expect(summary).to_be_visible()
            assert summary.bounding_box()['y'] > wizard.bounding_box()['y']
            details = summary.locator('..')
            expect(details).to_have_js_property('open', False)
            summary.click()
            expect(details.get_by_test_id('setup-view')).to_be_visible()
            expect(details.get_by_test_id('project-detail-card')).to_contain_text(project['name'])
        else:
            assert 'list' in operations, 'Expected FT.projects list before checking mismatch'
            expect(button).to_have_count(0)
        settled()
        assert [op for op in operations if op != 'list'] == (['activate'] if case == 'match' else [])
        print('PASS connection settings', width, case, operations)
    finally:
        page.context.close()


if __name__ == '__main__':
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=which('chromium'))
        try:
            for width in (320, 384):
                for case in ('match', 'project', 'community'):
                    check(browser, width, case)
        finally:
            browser.close()
