"""Overview links to authorized registries. Run after npm run build. No external requests."""
from shutil import which
from urllib.parse import urlparse
from playwright.sync_api import expect, sync_playwright


periods = []
legacy = False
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
    if path != '/v2/contracts/FT.platform.admin.v1':
        return route.fulfill(status=403, json={})
    body = route.request.post_data_json
    op = body['operation']
    calls.append(op)
    result = {
        'context': dict(subject_id='reader', global_owner=False, rights=['registry.read'],
                        spaces=[dict(kind='personal'), dict(kind='platform')]),
        'list': dict(owner_id='owner', admins=[]),
        'overview': dict(verified_users=12, active_admins=1, suspended_admins=0,
                         revoked_admins=0, active_projects=1, staged_projects=0,
                         resources=1, operations=3),
        'bots': {}, 'resource_registry': {},
    }[op]
    params = {k:v for k,v in body.items() if k not in ('operation','request_id')}
    if op == 'overview':
        periods.append(params.get('period_days', 7))
        if not legacy:
            result.update(bots=1, bot_bindings=2, groups=1, channels=0)
    elif op == 'bots':
        assert params == dict(offset=0)
        items = [dict(bot_id='12345', binding_id='link-'+status, project_id='club',
                      resource_id='group', status=status, version=2)
                 for status in ('ACTIVE', 'DISABLED')]
        result = dict(items=items, total=2, offset=0, limit=25, next_offset=None)
    elif op == 'resource_registry':
        assert params in (dict(offset=0, resource_type='GROUP'), dict(offset=0, resource_type='CHANNEL'))
        items = [dict(project_id='club', project_name='Клуб', resource_id='group',
                      resource_type='GROUP', name='Группа клуба')] if params['resource_type']=='GROUP' else []
        result = dict(items=items, total=len(items), offset=0, limit=25, next_offset=None)
    return route.fulfill(json=dict(request_id=body['request_id'], result=result))


with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=which('chromium'))
    page = browser.new_page(locale='ru-RU', viewport={'width': 320, 'height': 700})
    page.set_default_timeout(4000)
    page.route('**/*', serve)
    page.context.add_cookies([dict(name='genezis_csrf', value='fixture', url='https://local.invalid')])
    page.goto('https://local.invalid/app/')
    page.get_by_text('Платформа администратора').click()
    page.get_by_role('button', name='Обзор платформы', exact=True).click()
    overview = page.get_by_role('region', name='Обзор платформы')
    def click(label):
        page.get_by_role('button', name=label, exact=True).click()

    period = overview.get_by_role('combobox')
    period.select_option('30')
    expect(period).to_have_value('30')
    assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
    click('Боты — 1 · Привязки — 2')
    expect(page.locator('article')).to_have_count(2)
    click('← Управление платформой')
    expect(period).to_have_value('30')
    click('Группы — 1')
    expect(page.get_by_label('Тип ресурса')).to_have_value('GROUP')
    expect(page.get_by_text('Группа клуба', exact=True)).to_be_visible()
    click('← Управление платформой')
    click('Каналы — 0')
    expect(page.get_by_label('Тип ресурса')).to_have_value('CHANNEL')
    expect(page.get_by_text('Записей нет', exact=True)).to_be_visible()
    legacy = True
    click('← Управление платформой')
    expect(overview.get_by_text('Группы — нет данных')).to_be_visible()
    expect(overview.locator('dd')).to_have_count(8)
    assert periods == [7,30,30,30,30]
    assert set(calls)=={'context','list','overview','bots','resource_registry'}
    browser.close()
    print('PASS 320px: distinct bot vs bindings, group/channel filters, zero, period, legacy')
