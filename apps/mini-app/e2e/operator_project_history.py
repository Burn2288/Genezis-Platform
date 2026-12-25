"""Project history only. Run after npm run build. No external requests."""
from shutil import which
from urllib.parse import urlparse
from playwright.sync_api import expect, sync_playwright


project = dict(project_id='club', name='Клуб', status='ACTIVE', version=4,
               created_at=1700000000, activated_at=1700000300, owner_subject_id='founder')
allow = False
diagnostics = []
calls = []


def serve(route):
    path = urlparse(route.request.url).path
    if path.startswith('/app/assets/'):
        return route.fulfill(path='dist/' + path[5:])
    if path.startswith('/app/vendor'):
        return route.fulfill(body='', content_type='application/javascript')
    if path == '/app/':
        return route.fulfill(path='dist/index.html')
    if path == '/v2/runtime':
        return route.fulfill(json=dict(environment='pilot', ft_operator_profile=True,
                                       capabilities=dict(synthetic_personas=False)))
    if 'session.read' in path:
        return route.fulfill(json=dict(request_id='session', result=dict(
            subject_id='reader', session_id='session', role='admin',
            purpose='STANDARD', version=1, capability_version=1)))
    if 'home.context' in path:
        return route.fulfill(json=dict(request_id='home', result=dict(projects=[])))
    if path == '/v2/contracts/CR-10.diagnostics.read.v1':
        body = route.request.post_data_json
        assert body['scope'] == dict(kind='TENANT', tenant_id='club')
        diagnostics.append(body['input'])
        if len(diagnostics) == 3:
            return route.fulfill(status=403, json={'code':'FORBIDDEN'})
        result = dict(status='DIAGNOSTICS_READY', scope=body['scope'],
                      diagnostic_entries=[dict(entry_id='note', recorded_at='2025-01-01T00:00:00Z',
                                               safe_summary='Проверка завершена')])
        if body['input']:
            result['operation'] = dict(operation_id='operation-1', command_id='CR-01.binding.stage.v1',
                                       local_state='STAGED', external_state='UNVERIFIED')
        if len(diagnostics) == 4:
            result['scope']['tenant_id'] = 'other'
            result['operation']['local_state'] = 'FOREIGN'
        return route.fulfill(json=dict(request_id=body['request_id'], result=result))
    if path != '/v2/contracts/FT.platform.admin.v1':
        return route.fulfill(status=403, json={})
    body = route.request.post_data_json
    op = body['operation']
    calls.append(op)
    result = {
        'context': dict(subject_id='reader', global_owner=False,
                        rights=['registry.read', 'audit.read'] if allow else ['registry.read'],
                        spaces=[dict(kind='personal'), dict(kind='platform')]),
        'list': dict(owner_id='owner', admins=[]),
        'projects': dict(items=[project], total=1, offset=0, limit=25, next_offset=None),
        'resources': dict(items=[], total=0, offset=0, limit=25, next_offset=None),
        'timeline': dict(items=[dict(project_id='club', resource_id='group', event_id='operation-1',
                                     state='SUCCEEDED', command_id='CR-01.binding.stage.v1',
                                     created_at=1700000900)], total=1, offset=0, limit=25, next_offset=None),
    }[op]
    if op in ('resources', 'timeline'):
        assert body['project_id'] == 'club'
        if allow:
            result['diagnostics_project'] = 'club'
    return route.fulfill(json=dict(request_id=body['request_id'], result=result))


with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=which('chromium'))
    page = browser.new_page(locale='ru-RU', viewport={'width': 320, 'height': 700})
    page.set_default_timeout(4000)
    page.route('**/*', serve)
    page.context.add_cookies([dict(name='genezis_csrf', value='fixture', url='https://local.invalid')])
    def click(label):
        page.get_by_role('button', name=label, exact=True).click()

    def enter():
        page.goto('https://local.invalid/app/')
        page.get_by_text('Платформа администратора').click()
        click('Проекты платформы')
        click('Открыть проект')
        expect(page.get_by_text('Записей нет', exact=True)).to_be_visible()

    enter()
    assert not page.get_by_text('Журнал', exact=True).count()
    assert not page.get_by_text('Диагностика проекта').count()
    assert 'timeline' not in calls and not diagnostics
    allow = True
    enter()
    click('Диагностика проекта')
    expect(page.get_by_text('Проверка завершена')).to_be_visible()
    click('Журнал')
    expect(page.get_by_text('Код операции — operation-1')).to_be_visible()
    expect(page.get_by_text('Ресурс — group')).to_be_visible()
    assert not page.get_by_text('Проверка завершена').count()
    page.get_by_role('combobox', name='Диагностика операции').select_option('operation-1')
    click('Диагностика операции')
    expect(page.get_by_text('Внешнее состояние — UNVERIFIED')).to_be_visible()
    assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
    for attempt in (3, 4):
        click('Диагностика операции')
        expect(page.get_by_text('Диагностика недоступна.')).to_be_visible()
        assert len(diagnostics) == attempt
        assert not page.get_by_text('Внешнее состояние — UNVERIFIED').count()
        assert 'FOREIGN' not in page.locator('body').inner_text()
    assert diagnostics == [{}] + [dict(operation_id='operation-1')]*3
    browser.close()
    print('PASS: timeline, project and operation diagnostics, no grant, 403, foreign scope, 320px')
