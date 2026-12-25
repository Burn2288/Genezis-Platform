"""Run after npm run build. Chromium uses only intercepted local responses."""
from shutil import which
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright


def project(n):
    return dict(project_id=f'p{n}', community_id=f'c{n}', name=f'Клуб {n}',
                state='ACTIVE' if n == 4 else 'STAGED', step='bot' if n == 4 else 'project',
                version=1, resource_id=None, binding_id=None, links_stale=False)


with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=which('chromium'))
    page = browser.new_page(locale='ru-RU', viewport=dict(width=320, height=740))
    page.set_default_timeout(5000)
    errors, calls, pending = [], [], []
    page.on('pageerror', lambda error: errors.append(str(error)))
    page.context.add_cookies([dict(name='genezis_csrf', value='fixture', url='https://local.invalid')])
    actor = 'alice'
    ws = dict(version=0, selected_project_id=None, projects=[])
    fault = None

    shared = []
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
            return ok(dict(subject_id=actor, session_id='session-' + actor,
                           role='member', purpose='STANDARD', version=1, capability_version=1))
        if 'preferences.read' in path:
            return route.fulfill(status=403, json={})
        if 'home.context' in path:
            return ok(dict(subject_id=actor, projects=shared))
        if 'FT.platform.admin' in path:
            return ok(dict(subject_id=actor, global_owner=False, rights=[], spaces=[dict(kind='personal')]))
        if 'FT.projects' in path:
            cmd = route.request.post_data_json
            calls.append(cmd)
            if cmd == dict(op='list'):
                if fault == 'temporary':
                    return route.fulfill(status=503, json={})
                if fault == 'read':
                    return route.fulfill(status=403, json={})
                return ok(ws)
            assert cmd == dict(op='switch', project_id='p2', expected_version=ws['version']), cmd
            if fault == 'conflict':
                return route.fulfill(status=409, json={})
            if fault == 'version':
                return ok({**ws, 'version': ws['version'] + 2})
            if fault == 'community':
                return ok({**ws, 'version': ws['version'] + 1, 'projects': [
                    {**p, 'community_id': 'other'} if p['project_id'] == 'p2' else p
                    for p in ws['projects']]})
            if fault == 'wrong':
                return ok({**ws, 'version': ws['version'] + 1, 'selected_project_id': 'p1'})
            if fault == 'delay':
                pending.append(route)
                return
            ws.update(selected_project_id='p2', version=ws['version'] + 1)
            return ok(ws)
        errors.append(path)
        route.fulfill(status=403, json={})

    def click(name):
        page.get_by_role('button', name=name, exact=True).click()

    page.route('**/*', serve)
    page.goto('https://local.invalid/app/')
    rows = page.locator('.ft-project-name')
    click('＋ Создать проект')
    page.get_by_label('Название проекта').wait_for()
    assert calls == [dict(op='list')]
    ws.update(version=7, selected_project_id='p4', projects=[project(n) for n in range(1, 5)])
    click('Главная')
    expect(rows).to_have_count(3)
    last = page.get_by_test_id('last-opened-project')
    expect(last).to_have_count(1)
    expect(rows.first).to_contain_text('Последний открытый проект')
    expect(rows.first).to_contain_text('Клуб 4')
    expect(rows.first).to_contain_text('Активен')
    expect(rows.last).to_contain_text('Клуб 2')
    expect(rows.last).to_contain_text('Черновик')
    assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
    click('Все проекты')
    expect(rows).to_have_count(4)
    assert len(calls) == 2
    click('Главная')
    expect(rows).to_have_count(3)
    rows.last.evaluate('(node) => {node.click(); node.click()}')
    page.get_by_role('heading', name='Клуб 2', exact=True).wait_for()
    expect(page.get_by_role('button', name='Активировать проект')).to_be_visible()
    assert urlparse(page.url).path == '/app/projects'
    assert [q['op'] for q in calls] == ['list', 'list', 'list', 'switch']
    page.go_back()
    expect(rows.first.get_by_test_id('last-opened-project')).to_be_visible()
    expect(rows.first).to_contain_text('Клуб 2')
    for fault in ('conflict', 'wrong', 'version', 'community'):
        rows.first.click()
        expect(rows).to_have_count(0)
        click('Проверить список')
        expect(rows.first).to_contain_text('Клуб 2')
        assert [q['op'] for q in calls[-2:]] == ['switch', 'list']
    fault = 'read'
    page.reload()
    page.get_by_text('Нет доступа', exact=False).wait_for()
    expect(rows).to_have_count(0)
    fault = 'delay'
    click('Проверить список')
    with page.expect_request(lambda r: 'FT.projects' in r.url and r.post_data_json['op'] == 'switch'):
        rows.first.click()
    old = {**ws, 'version': ws['version'] + 1}
    fault = 'temporary'
    actor = 'bob'
    ws = dict(version=0, selected_project_id=None, projects=[])
    page.evaluate("document.dispatchEvent(new Event('visibilitychange'))")
    expect(page.get_by_role('heading', name='Сервис временно недоступен')).to_be_visible()
    fault = None
    click('Повторить попытку')
    expect(page.get_by_test_id('personal-roles')).to_contain_text('пока нет ролей')
    assert len(pending) == 1
    pending[0].fulfill(json=dict(result=old, correlation_id='fixture'))
    expect(rows).to_have_count(0)
    expect(page.get_by_role('heading', name='Главная')).to_be_visible()
    assert not page.get_by_text('Клуб 2', exact=False).count()
    assert [q['op'] for q in calls[-3:]] == ['switch', 'list', 'list']
    expect(last).to_have_count(0)
    # A nonempty list is not a selection. Bob's server preference survives reload.
    ws.update(version=1, projects=[project(8), project(9)])
    page.reload()
    expect(rows).to_have_count(2)
    expect(last).to_have_count(0)
    ws.update(version=2, selected_project_id='p9')
    page.reload()
    expect(rows.first.get_by_test_id('last-opened-project')).to_be_visible()
    expect(rows.first).to_contain_text('Клуб 9')
    expect(last).to_have_count(1)
    expect(page.locator('main')).not_to_contain_text('Клуб 2')
    assert calls[-2:] == [dict(op='list'), dict(op='list')]
    shared.extend(dict(project_id='team-'+role, name=role, version=1,
                       community_id='community-'+role, presentation_role=role,
                       state=state, default_locale='ru')
                  for role, state in [('ADMIN','ACTIVE'), ('MODERATOR','ACTIVE'),
                                      ('MEMBER','ACTIVE'), ('APPLICANT','ACTIVE'),
                                      ('OWNER','SUSPENDED')])
    shared.append({**shared[2], 'project_id':'former', 'name':'Бывшее', 'state':'SUSPENDED'})
    page.reload()
    staff = page.get_by_role('region', name='Я в команде')
    expect(staff.get_by_role('button')).to_have_count(2)
    expect(staff).to_contain_text('ADMIN')
    expect(staff).to_contain_text('MODERATOR')
    communities = page.get_by_role('region', name='Доступные сообщества')
    expect(communities.get_by_role('button')).to_have_count(2)
    expect(communities).to_contain_text('MEMBER')
    expect(communities).to_contain_text('APPLICANT')
    expect(communities).not_to_contain_text('Бывшее')
    assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
    page.goto('https://local.invalid/app/old-link-fixture')
    expect(page.get_by_role('heading', name='Страница не найдена')).to_be_visible()
    expect(page.locator('main')).not_to_contain_text('old-link-fixture')
    page.locator('main').get_by_text('На главную', exact=False).click()
    expect(page.get_by_role('heading', name='Главная')).to_be_visible()
    page.goto('https://local.invalid/app/unavailable/team_management')
    expect(page.locator('main')).not_to_contain_text('DEV-26')
    page.locator('main').get_by_text('К проектам', exact=False).click()
    expect(page).to_have_url('https://local.invalid/app/projects')
    assert not errors, errors
    print('PASS operator home', [q['op'] for q in calls])
    browser.close()
