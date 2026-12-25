"""Platform project registry only. Run after npm run build. No external requests."""
from shutil import which
from urllib.parse import urlparse
from playwright.sync_api import expect, sync_playwright


project = dict(project_id='club', name='Клуб', status='ACTIVE', version=4,
               created_at=1700000000, activated_at=1700000300, owner_subject_id='founder')
draft = dict(project_id='draft', name='Черновик', status='STAGED', version=1,
             created_at=None, owner_subject_id=None)
mismatch = False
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
        'projects': {}, 'resources': {},
    }[op]
    if op in ('projects', 'resources'):
        params = {k:v for k,v in body.items() if k not in ('operation','request_id')}
        if op == 'resources':
            assert params == dict(project_id='club', offset=0, limit=25)
            items = [dict(project_id='club', name='Группа клуба', resource_id='group',
                          resource_type='GROUP', state='ACTIVE', created_at=1700000350)]
        elif 'team_offset' in params:
            assert params == dict(project_id='club', owner_subject_id='founder',
                                  offset=0, limit=1, team_offset=0)
            member = dict(subject_id='other-user' if mismatch else 'staff', role='MODERATOR')
            items = [dict(project, project_id='other' if mismatch else 'club',
                          team=dict(offset=0, next_offset=None, items=[member]))]
        elif 'owner_subject_id' in params:
            assert params == dict(q='Клуб', owner_subject_id='founder', offset=0, limit=25)
            items = [project]
        else:
            items = [project, draft]
        result = dict(items=items, total=len(items), limit=params['limit'], offset=0, next_offset=None)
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

    click('Проекты платформы')
    expect(page.locator('article')).to_have_count(2)
    expect(page.get_by_text('Дата создания не указана')).to_be_visible()
    owner = page.get_by_label('Владелец проекта (точный идентификатор)')
    owner.fill('founder')
    page.get_by_role('searchbox').fill('Клуб')
    click('Найти')
    expect(page.locator('article')).to_have_count(1)
    click('Открыть проект')
    expect(page.get_by_text('Группа клуба')).to_be_visible()
    for text in ('Карточка проекта', 'Код проекта — club', 'Владелец — founder', 'Версия записи — 4'):
        expect(page.get_by_text(text, exact=True)).to_be_visible()
    assert not page.get_by_role('button', name='Журнал').count()
    click('Команда проекта')
    expect(page.get_by_text('staff · Модератор')).to_be_visible()
    assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
    click('Скрыть команду')
    mismatch = True
    click('Команда проекта')
    expect(page.locator('section.at-box p[role=alert]')).to_contain_text('нет данных')
    assert 'other-user' not in page.locator('body').inner_text()
    click('← Все проекты')
    expect(page.locator('article')).to_have_count(1)
    expect(owner).to_have_value('founder')
    expect(page.get_by_role('searchbox')).to_have_value('Клуб')
    assert set(calls) == {'context', 'list', 'projects', 'resources'}
    browser.close()
    print('PASS registry.read: list, filters, card, owner, team, foreign row rejected, back')
