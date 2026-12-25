"""Run after npm run build. Chromium uses only intercepted local responses."""
from shutil import which
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright


def project():
    return dict(project_id='p4', community_id='c4', name='Клуб',
                state='ACTIVE', step='bot',
                version=1, resource_id=None, binding_id=None, links_stale=False)


with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=which('chromium'))
    page = browser.new_page(locale='ru-RU', viewport=dict(width=320, height=740))
    page.set_default_timeout(5000)
    errors, calls = [], []
    page.on('pageerror', lambda error: errors.append(str(error)))
    page.context.add_cookies([dict(name='genezis_csrf', value='fixture', url='https://local.invalid')])
    portal = show_history = False
    base = 'https://local.invalid/app/'

    def serve(route):
        path = urlparse(route.request.url).path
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
            return ok(dict(subject_id='private-user', session_id='private-session',
                           role='member', purpose='STANDARD', version=1, capability_version=1))
        if 'FT.platform.admin' in path:
            return ok(dict(subject_id='private-user', global_owner=False,
                           rights=['registry.read'] if portal else [],
                           spaces=[dict(kind='personal'), dict(kind='platform')]))
        if 'FT.projects' in path:
            assert route.request.post_data_json == dict(op='list')
            return ok(dict(version=1, selected_project_id='p4', projects=[project()]))
        if 'home.context' in path:
            return ok(dict(subject_id='private-user', active_project_id='p4', active_community_id='c4',
                           projects=[dict(project_id='p4', community_id='c4', name='Читатели',
                                          presentation_role='MEMBER', state='ACTIVE', version=1, default_locale='ru')]))
        if 'home.read' in path:
            return ok(dict(community_id='c4', name='Читатели', description='', publication_state='PUBLISHED',
                           actions=[], grant=dict(state='NONE'), observation='UNKNOWN',
                           permitted_actions=[dict(command_id='portal.read', resource_id=None)] if portal else []))
        if portal and 'portal.projection' in path and show_history:
            return ok(dict(permitted_actions=[], diagnostic_refs=[], redacted_diagnostics=[],
                           hours=dict(available_now=False, schedule_label='Пн', timezone='UTC', response_sla_minutes=60),
                           tickets=[dict(ticket_id='past', subject_title='Помощь с группой', kind='SUPPORT',
                                         state='CLOSED', version=1, messages=[])],
                           appealable_restrictions=[], op_cases=[], jit_grants=[]))
        if 'preferences.read' not in path:
            calls.append(path)
        route.fulfill(status=403, json={})

    def click(name):
        page.get_by_role('button', name=name, exact=True).click()

    page.route('**/*', serve)
    page.goto(base)
    page.locator('.ft-project-name').wait_for()
    click('Поддержка')
    main = page.locator('main')
    expect(main).to_contain_text('просмотр истории сейчас недоступны')
    topics = main.locator('summary')
    expect(topics).to_have_count(6)
    for topic in topics.all():
        topic.click()
        assert topic.bounding_box()['height'] >= 48
        expect(main.locator('details[open] p')).to_be_visible()
        assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
        topic.click()
    click('К проектам')
    page.locator('.ft-project-name').wait_for()
    click('Назад')
    expect(topics).to_have_count(6)
    click('Профиль')
    expect(main).to_contain_text('Вы вошли через Telegram')
    expect(main).to_contain_text('Читатели')
    assert all(word not in main.inner_text() for word in ('private-', 'Платформа', 'p4', 'c4'))
    assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
    click('Читатели')
    expect(main.locator('h1')).to_have_text('Читатели')
    click('Профиль')
    click('Личное пространство')
    page.locator('.ft-project-name').wait_for()
    assert not calls, calls

    portal = True
    page.goto(base)
    click('Профиль')
    page.get_by_test_id('profile-view').wait_for()
    expect(main).to_contain_text('Платформа администратора')
    show_history = True
    click('Поддержка')
    page.get_by_test_id('support-view').wait_for()
    expect(page.get_by_test_id('ticket-row-past')).to_contain_text('Помощь с группой')
    expect(topics).to_have_count(0)
    assert not errors, errors
    print('PASS help, profile, navigation and portal permissions at 320px')
