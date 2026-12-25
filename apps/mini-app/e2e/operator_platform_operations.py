"""Platform operations read-only. Run after npm run build. No external requests."""
from shutil import which
from urllib.parse import urlparse
from playwright.sync_api import expect, sync_playwright


rows = [dict(event_id=f'op-{i}', project_id='club', resource_id='group',
             command_id='CR-01.binding.stage.v1', state='SUCCEEDED',
             created_at=1700000000+i, scoped_reason='private-marker')
        for i in range(26, 0, -1)]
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
        'context': dict(subject_id='reader', global_owner=False, rights=['registry.read'] + (['audit.read'] if audit else []),
                        spaces=[dict(kind='personal'), dict(kind='platform')]),
        'list': dict(owner_id='owner', admins=[]),
        'operations': {},
    }[op]
    if op == 'operations':
        assert audit
        params = {k:v for k,v in body.items() if k not in ('operation', 'request_id')}
        offset = params.get('offset', 0)
        if 'operation_id' in params:
            assert params == dict(operation_id='op-26', project_id='club')
            if denied:
                return route.fulfill(status=403, json={})
            items = [dict(rows[0], state='COMPLETED')]
        else:
            assert set(params) <= {'offset', 'q'}
            items = [row for row in rows if params.get('q', '') in row['event_id']]
        result = dict(items=items[offset:offset+25], total=len(items), offset=offset, limit=25,
                      next_offset=offset+25 if offset+25 < len(items) else None)
    return route.fulfill(json=dict(request_id=body['request_id'], result=result))


with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=which('chromium'))
    for audit in (False, True):
        page = browser.new_page(locale='ru-RU', viewport={'width': 320, 'height': 700})
        page.set_default_timeout(4000)
        page.route('**/*', serve)
        page.context.add_cookies([dict(name='genezis_csrf', value='fixture', url='https://local.invalid')])
        page.goto('https://local.invalid/app/')
        page.get_by_text('Платформа администратора').click()
        def click(label):
            page.get_by_role('button', name=label, exact=True).click()

        expect(page.get_by_text('Администраторы', exact=True)).to_be_visible()
        entry = page.get_by_role('button', name='Операции платформы', exact=True)
        if not audit:
            expect(entry).to_have_count(0)
            assert 'operations' not in calls
            page.context.close()
            continue
        entry.click()
        expect(page.locator('article')).to_have_count(25)
        click('Следующая страница')
        expect(page.get_by_text('Код операции — op-1', exact=True)).to_be_visible()
        page.get_by_role('searchbox').fill('op-26')
        click('Найти')
        expect(page.get_by_text('Код операции — op-26', exact=True)).to_be_visible()
        click('Открыть операцию')
        card = page.get_by_role('dialog')
        expect(card.get_by_text('Состояние — Завершено')).to_be_visible()
        expect(card.get_by_text('Ресурс — group')).to_be_visible()
        expect(page.get_by_text('private-marker')).to_have_count(0)
        assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
        click('← Назад')
        expect(page.get_by_role('searchbox')).to_have_value('op-26')
        denied = True
        click('Открыть операцию')
        expect(card.get_by_role('alert')).to_be_visible()
        expect(card.get_by_text('Состояние — Завершено')).to_have_count(0)
        page.context.close()
    assert set(calls) == {'context', 'list', 'operations'}
    browser.close()
    print('PASS registry-only hidden, paging, search, fresh detail, denial, 320px')
