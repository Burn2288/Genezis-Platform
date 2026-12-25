"""Directory lookup. Run after npm run build. No external requests."""
from shutil import which
from urllib.parse import urlparse
from playwright.sync_api import expect, sync_playwright


def user(subject, **fields):
    return dict(subject_id=subject, global_owner=False, admin_status=None, version=0, **fields)


telegram_id = '9007199254740993'
rows = [user('subj-tg-' + telegram_id, participation=dict(
    items=[dict(id='other', name='Клуб', role='MODERATOR')], more=False)), user('legacy')]
calls = []
support = audit = False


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
    matches = rows if not body.get('q') else [
        row for row in rows if row['subject_id'] == 'subj-tg-' + body['q']]
    if 'tickets_offset' in body:
        assert support and body['q'] == telegram_id and body['tickets_offset'] == 0
        ticket = dict(id='t1', project='own', title='Помощь', state='CLOSED', updated=1700000000)
        matches = [dict(matches[0], tickets=dict(offset=0, next_offset=None, items=[ticket]))]
    if op == 'audit':
        assert audit and body['audit_actor'] == 'subj-tg-' + telegram_id
        event = dict(seq=8, actor=body['audit_actor'], target='staff', operation='grant',
                     occurred_at='2026-01-03T17:04:05Z',
                     result=dict(subject_id='staff', rights=['registry.read'], status='active', version=1))
        return route.fulfill(json=dict(request_id=body['request_id'], result=[event]))
    if 'plans_offset' in body:
        assert body['q'] == telegram_id and body['plans_offset'] == 0
        assert set(body) == {'request_id', 'operation', 'q', 'offset', 'limit', 'plans_offset'}
        items = [dict(project_id='own', name='Дом', tier='PRO', default_plan=False,
                      rules=[3, 20], resources=[0, 10], exports=[1, 20]),
                 dict(project_id='second', name='Сад', tier='FREE', default_plan=True,
                      rules=[4, 2], resources=[0, 2], exports=None)] if show_plans else []
        matches = [dict(matches[0], plans=dict(offset=0, next_offset=None, items=items))]
    if 'links_offset' in body:
        assert op == 'users' and body['q'] == telegram_id and body['links_offset'] == 0
        assert body['limit'] == 1 and body['offset'] == 0
        links = dict(offset=0, next_offset=None, items=[
            dict(kind='BOT', id='123456', project='Дом', project_id='own', owner=True),
            dict(kind='GROUP', id='group1', name='Чат', project='Клуб', project_id='other', owner=False)])
        matches = [dict(matches[0], links=links)]
    result = {
        'context': dict(subject_id='reader', global_owner=False, support_available=support,
                        rights=['registry.read'] + (['audit.read'] if audit else []), spaces=[dict(kind='personal'), dict(kind='platform')]),
        'list': dict(owner_id='owner', admins=[]),
        'users': dict(items=matches, total=len(matches), offset=0, limit=body.get("limit", 10), next_offset=None),
    }[op]
    return route.fulfill(json=dict(request_id=body['request_id'], result=result))


with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=which('chromium'))
    def enter(via_personal=False):
        page = browser.new_page(locale='ru-RU', viewport={'width': 320, 'height': 700})
        page.set_default_timeout(4000)
        page.route('**/*', serve)
        page.context.add_cookies([dict(name='genezis_csrf', value='fixture', url='https://local.invalid')])
        page.goto('https://local.invalid/app/')
        if via_personal:
            page.get_by_role('button', name='Личное пространство').click()
            page.get_by_test_id('workspace-choice').click()
            expect(page.get_by_role('heading', name='Выберите пространство')).to_be_visible()
        page.get_by_text('Платформа администратора').click()
        page.get_by_role('button', name='Пользователи платформы', exact=True).click()
        return page

    page = enter(via_personal=True)
    expect(page.get_by_text('Имя и username', exact=False)).to_be_visible()
    page.locator('button.at-link').filter(has_text='legacy').first.click()
    expect(page.get_by_text('Нет доступных сведений об участии')).to_be_visible()
    page.get_by_text('← К списку пользователей').click()
    page.locator('.at-user-search').fill(telegram_id)
    page.get_by_role('button', name='Найти', exact=True).click()
    expect(page.locator('button.at-link').filter(has_text='legacy')).to_have_count(0)
    page.locator('button.at-link').filter(has_text=telegram_id).first.click()
    expect(page.get_by_text('Telegram ID · ' + telegram_id)).to_be_visible()
    expect(page.get_by_text('Клуб · other · Модератор')).to_be_visible()
    show_plans = True
    plans = page.get_by_role('region', name='Тарифы и лимиты')
    plans.get_by_role('button').click()
    for label in ['Действующий тариф — PRO', 'Тариф по умолчанию — FREE', 'Правила — 3 / 20',
                  'Правила — 4 / 2', 'Ресурсы — 0 / 10', 'Экспорт за сутки — 1 / 20',
                  'Экспорт за сутки — нет данных']:
        expect(plans.get_by_text(label, exact=True)).to_be_visible()
    assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
    show_plans = False
    plans.get_by_role('button').click()
    expect(plans.get_by_text('Нет доступных сведений о тарифах.')).to_be_visible()
    expect(plans.locator('article')).to_have_count(0)
    page.get_by_role('button', name='Связанные боты и группы').click()
    links = page.get_by_role('region', name='Связанные боты и группы')
    expect(links.get_by_text('Бот · 123456')).to_be_visible()
    expect(links.get_by_text('Дом · own · Владелец')).to_be_visible()
    expect(links.get_by_text('Группа · Чат · group1')).to_be_visible()
    expect(links.get_by_text('Клуб · other · Участник')).to_be_visible()
    assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
    assert set(calls) == {'context', 'list', 'users'}
    for support, audit in [(False, False), (True, False), (False, True)]:
        if support or audit:
            page.context.close()
            page = enter()
            page.locator('button.at-link').filter(has_text=telegram_id).first.click()
            expect(page.get_by_text('Карточка пользователя', exact=True)).to_be_visible()
        tickets = page.get_by_role('button', name='История обращений', exact=True)
        actions = page.get_by_role('button', name='Действия пользователя в журнале', exact=True)
        expect(tickets).to_have_count(int(support))
        expect(actions).to_have_count(int(audit))
        if support:
            tickets.click()
            expect(page.get_by_text('own · t1 · Закрыто')).to_be_visible()
        if audit:
            actions.click()
            expect(page.get_by_text('Администратор назначен · #8')).to_be_visible()
        assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
    assert calls.count('audit') == 1
    browser.close()
    print('PASS separate ticket and audit rights, project plans, quotas, unavailable, linked bot and group, Telegram ID, membership, missing data, 320px')
