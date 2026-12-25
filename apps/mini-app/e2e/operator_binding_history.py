"""Bot registry and binding history. Run after npm run build. No external requests."""
from shutil import which
from urllib.parse import urlparse
from playwright.sync_api import expect, sync_playwright


bot = '9007199254740993'
rows = [dict(bot_id=bot, binding_id='link-'+status, project_id='club',
             resource_id='group', status=status, version=2) for status in ('ACTIVE', 'DISABLED')]
rows.append(dict(rows[0], bot_id=bot+'1', binding_id='other', status='UNKNOWN'))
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
        'bots': {},
    }[op]
    if op == 'bots':
        params = {k:v for k,v in body.items() if k not in ('operation', 'request_id')}
        if 'binding_id' in params:
            assert params == dict(binding_id='link-ACTIVE')
            items = [dict(rows[0], observation='OBSERVED_ONLY',
                          history=dict(created_at=1700000000, activated_at=1700000010,
                                       updated_at=1700000020, checked_at=1700000015))]
        else:
            assert params in [dict(offset=0), dict(offset=0, bot_id=bot)]
            items = rows[:2] if 'bot_id' in params else rows
        result = dict(items=items, offset=0, limit=25, total=len(items), next_offset=None)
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

        click('Боты платформы')
        expect(page.locator('article')).to_have_count(3)
        field = page.get_by_label('Поиск по точному ID бота')
        field.fill('123:invalid')
        expect(page.get_by_role('button', name='Найти', exact=True)).to_be_disabled()
        field.fill(bot)
        click('Найти')
        expect(page.locator('article')).to_have_count(2)
        expect(page.get_by_text('Статус привязки бота — Отключён')).to_be_visible()
        page.get_by_role('button', name='Открыть карточку бота').first.click()
        expect(page.get_by_text('Сохранённый результат проверки — Только наблюдение')).to_be_visible()
        expect(page.get_by_text('История привязки', exact=True)).to_have_count(int(audit))
        expect(page.locator('article time')).to_have_count(4 if audit else 0)
        if audit:
            expect(page.locator('article time').nth(2)).to_have_attribute('datetime', '2023-11-14T22:13:35.000Z')
        assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
        click('Все доступные привязки этого бота')
        expect(page.locator('article')).to_have_count(2)
        click('Сбросить поиск')
        expect(page.locator('article')).to_have_count(3)
        page.context.close()
    assert set(calls) == {'context', 'list', 'bots'}
    browser.close()
    print('PASS exact bot ID, card, observation, history rights, reset, 320px')
