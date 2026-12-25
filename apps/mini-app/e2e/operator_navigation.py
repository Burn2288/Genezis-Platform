"""Authorized related object navigation. Run after npm run build. No external requests."""
from shutil import which
from urllib.parse import urlparse
from playwright.sync_api import expect, sync_playwright


project = dict(project_id='club', name='Клуб', status='ACTIVE', version=4,
               created_at=1700000000, activated_at=1700000300, owner_subject_id='subj-tg-123')
bot = dict(project_id='club', resource_id='group', binding_id='link', bot_id='12345',
           status='ACTIVE', version=2)
group = dict(project_id='club', project_name='Клуб', name='Группа клуба',
             resource_id='group', resource_type='GROUP', state='ACTIVE', created_at=1700000350,
             facts=dict(binding='ACTIVE', observed_at=1700000350, bot=bot,
                        rights=dict(admin=True, invite=True, restrict=False, delete=False, post=False)))
denied = False
calls = []
user = dict(subject_id='subj-tg-123', global_owner=False, admin_status=None, version=0)
links = [dict(kind='GROUP', id='group', name='Группа клуба', project_id='club', project='Клуб', owner=True),
         dict(kind='BOT', id='12345', binding_id='link', resource_id='group', version=2,
              project_id='club', project='Клуб', owner=True)]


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
    params = {k:v for k,v in body.items() if k not in ('operation', 'request_id')}
    if op == 'context':
        result = dict(subject_id='reader', global_owner=False, rights=['registry.read', 'audit.read'],
                      spaces=[dict(kind='personal'), dict(kind='platform')])
    elif op == 'list':
        result = dict(owner_id='owner', admins=[])
    elif op == 'audit':
        assert params.get('audit_actor') == user['subject_id']
        assert params.get('before', 9) == 9
        result = [dict(seq=8, actor=user['subject_id'], target='subj-tg-456', operation='grant',
                       occurred_at='2026-01-03T17:04:05Z',
                       result=dict(subject_id='subj-tg-456', rights=['registry.read'], status='active', version=1))]
    else:
        if op == 'users':
            q = params.get('q', '123')
            assert q in ('123', '456')
            items = [dict(user, subject_id='subj-tg-'+q)]
            if 'links_offset' in params:
                items[0]['links'] = dict(items=links, offset=0, next_offset=None)
        elif op == 'resource_registry':
            assert params['resource_id'] == 'group'
            items = [group]
        elif op == 'bots':
            assert params == dict(binding_id='link')
            if denied:
                return route.fulfill(status=403, json={})
            items = [bot]
        elif op == 'projects':
            assert params['project_id'] == 'club'
            items = [project]
        else:
            assert op == 'resources' and params['project_id'] == 'club'
            items = [group]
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

    click('Пользователи платформы')
    page.locator('button.at-link').filter(has_text='subj-tg-123').click()
    click('Связанные боты и группы')
    click('Открыть ресурс')

    def top():
        return page.locator('dialog[open]').last

    def follow(label):
        top().get_by_role('button', name=label, exact=True).click()

    def close():
        count = page.locator('dialog[open]').count()
        follow('← Назад')
        expect(page.locator('dialog[open]')).to_have_count(count-1)

    expect(top().get_by_text('Группа клуба', exact=True)).to_be_visible()
    follow('Открыть карточку бота')
    expect(top().get_by_text('Код бота — 12345')).to_be_visible()
    follow('Открыть проект')
    expect(top().get_by_text('Карточка проекта', exact=True)).to_be_visible()
    follow('Открыть владельца')
    expect(top().get_by_text('Telegram ID · 123')).to_be_visible()
    for _ in range(4):
        close()
    denied = True
    click('Открыть карточку бота')
    expect(top().get_by_role('alert')).to_be_visible()
    expect(top().get_by_text('Код бота — 12345')).to_have_count(0)
    close()
    click('Действия пользователя в журнале')
    click('Карточка события')
    expect(top().get_by_text('Номер события — 8')).to_be_visible()
    follow('Открыть получателя')
    expect(top().get_by_text('Telegram ID · 456')).to_be_visible()
    close()
    close()
    expect(page.get_by_text('Telegram ID · 123')).to_be_visible()
    assert calls.count('audit') == 2 and calls.count('bots') == 2
    assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
    browser.close()
    print('PASS user/group/bot/project/owner, denial, event/recipient, return, 320px')
