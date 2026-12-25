"""Audit history only. Run after npm run build. No external requests."""
from shutil import which
from urllib.parse import urlparse
from playwright.sync_api import expect, sync_playwright


queries = []


def event(seq):
    row = dict(subject_id='employee', version=2, status='active', rights=['audit.read'])
    return dict(seq=seq, actor='owner', target='employee', operation='change',
                occurred_at='2025-01-01T23:59:59.500Z', result=row,
                previous=dict(row, version=1, rights=['registry.read']))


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
    if op == 'context':
        result = dict(subject_id='reader', global_owner=False, rights=['audit.read'],
                      spaces=[dict(kind='personal'), dict(kind='platform')])
    else:
        assert op == 'audit'
        params = {k:v for k,v in body.items() if k not in ('operation','request_id')}
        queries.append(params)
        if not params:
            result = [event(105)]
        elif params.get('audit_actor') == 'employee':
            result = []
        else:
            result = [event(1)] if 'before' in params else [event(n) for n in range(101,1,-1)]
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

    def actor():
        return page.get_by_label('Автор (точный идентификатор)')

    page.get_by_label('С даты (UTC)').fill('2025-01-01')
    page.get_by_label('По дату включительно (UTC)').fill('2025-01-01')
    actor().fill('owner')
    page.get_by_label('Получатель (точный идентификатор)').fill('employee')
    click('Применить фильтры')
    expect(page.locator('article')).to_have_count(100)
    click('Показать более ранние')
    expect(page.locator('article')).to_have_count(101)
    expected = dict(audit_actor='owner', audit_target='employee',
                    from_secs=1735689600, until_secs=1735776000)
    assert queries == [{}, expected, dict(expected, before=2)]
    page.get_by_role('button', name='Карточка события').last.click()
    card = page.locator('article')
    expect(card).to_contain_text('Номер события — 1')
    expect(card).to_contain_text('До изменения — Действует · Просмотр реестра')
    expect(card).to_contain_text('После изменения — Действует · Просмотр истории')
    assert not page.get_by_text('Текущая карточка администратора').count()
    click('← К истории действий')
    expect(actor()).to_have_value('owner')
    actor().fill('employee')
    click('Применить фильтры')
    expect(page.get_by_text('Событий по запросу нет.')).to_be_visible()
    click('Сбросить поиск по истории')
    expect(page.locator('article')).to_have_count(1)
    assert queries[-2:] == [dict(expected, audit_actor='employee'), {}]
    assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
    browser.close()
    print('PASS audit.read: UTC period, actor and target, cursor, card, back, empty, reset')
