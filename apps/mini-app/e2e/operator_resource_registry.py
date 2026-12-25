"""Platform resource registry only. Run after npm run build. No external requests."""
from shutil import which
from urllib.parse import urlparse
from playwright.sync_api import expect, sync_playwright


project = dict(project_id='club', name='Клуб', status='ACTIVE', version=4,
               created_at=1700000000, activated_at=1700000300, owner_subject_id='founder')
bot = dict(project_id='club', resource_id='group', binding_id='link', bot_id='12345',
           status='ACTIVE', version=2)
group = dict(project_id='club', project_name='Клуб', name='Группа клуба',
             resource_id='group', resource_type='GROUP', state='ACTIVE', created_at=1700000350,
             facts=dict(binding='ACTIVE', observed_at=1700000350, bot=bot,
                        rights=dict(admin=True, invite=True, restrict=False, delete=False, post=False)))
channel = dict(group, name='Новости', resource_type='CHANNEL', resource_id='channel',
               facts=dict(group['facts'], expired=True))
denied = False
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
        'projects': {}, 'resources': {}, 'bots': {}, 'resource_registry': {},
    }[op]
    params = {k:v for k,v in body.items() if k not in ('operation','request_id')}
    if op == 'resource_registry':
        assert params in ({'offset':0}, {'offset':0,'resource_type':'GROUP'},
                          {'offset':0,'resource_type':'CHANNEL'})
        if denied:
            return route.fulfill(status=403, json={'code':'DENIED'})
        items = [r for r in [group, channel] if params.get('resource_type',r['resource_type'])==r['resource_type']]
    elif op == 'projects':
        assert params == dict(project_id='club', limit=1, offset=0)
        items = [project]
    elif op == 'resources':
        assert params == dict(project_id='club', limit=25, offset=0)
        items = [group]
    elif op == 'bots':
        assert params == dict(binding_id='link')
        items = [bot]
    if op not in ('context','list'):
        result = dict(items=items, total=len(items), limit=params.get('limit',25), offset=0, next_offset=None)
    return route.fulfill(json=dict(request_id=body['request_id'], result=result))


with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=which('chromium'))
    page = browser.new_page(locale='ru-RU', viewport={'width': 320, 'height': 700})
    page.set_default_timeout(4000)
    page.route('**/*', serve)
    page.context.add_cookies([dict(name='genezis_csrf', value='fixture', url='https://local.invalid')])
    page.goto('https://local.invalid/app/')
    page.get_by_text('Платформа администратора').click()
    def click(label):
        page.get_by_role('button', name=label, exact=True).click()

    click('Группы и каналы')
    rows = page.locator('article')
    expect(rows).to_have_count(2)
    expect(rows.first).to_contain_text('права администратора, приглашение участников')
    expect(rows.last).to_contain_text('Срок проверки истёк')
    assert 'приглашение участников' not in rows.last.inner_text()
    assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
    kind = page.get_by_role('combobox',name='Тип ресурса')
    kind.select_option('CHANNEL')
    expect(rows).to_have_count(1)
    expect(rows).to_contain_text('Новости')
    assert not page.get_by_text('Открыть карточку бота').count()
    kind.select_option('GROUP')
    click('Открыть карточку бота')
    expect(page.get_by_text('Код бота — 12345')).to_be_visible()
    click('← К группам и каналам')
    expect(kind).to_have_value('GROUP')
    click('Открыть проект')
    expect(page.get_by_text('Карточка проекта')).to_be_visible()
    expect(rows).to_contain_text('Группа клуба')
    assert not page.get_by_role('button',name='Журнал').count()
    click('← К группам и каналам')
    expect(rows).to_have_count(1)
    denied = True
    click('Обновить')
    expect(page.get_by_text('Доступ не подтверждён',exact=False)).to_be_visible()
    expect(rows).to_have_count(0)
    assert set(calls)=={'context','list','projects','resources','resource_registry','bots'}
    browser.close()
    print('PASS groups/channels, rights and expiry, mismatched link, bot/project navigation, 403, 320px')
