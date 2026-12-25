"""User card only. Run after npm run build. No external requests."""
from shutil import which
from urllib.parse import urlparse
from playwright.sync_api import expect, sync_playwright


def user(subject, **fields):
    return dict(subject_id=subject, global_owner=False, admin_status=None, version=0, **fields)


rows = [
    user('complete', registered_at=1700000000, last_activity_at=1700003600,
         identity_state='ESTABLISHED', owned_projects=0),
    user('partial', registered_at=1700000000, last_activity_at=None),
    user('legacy'),
    user('invalid', registered_at=0, last_activity_at='invalid', identity_state='UNKNOWN'),
]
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
        'users': dict(items=rows, total=len(rows), offset=0, limit=10, next_offset=None),
    }[op]
    return route.fulfill(json=dict(request_id=body['request_id'], result=result))


with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=which('chromium'))
    page = browser.new_page(locale='ru-RU', viewport={'width': 320, 'height': 700})
    page.set_default_timeout(4000)
    page.route('**/*', serve)
    page.context.add_cookies([dict(name='genezis_csrf', value='fixture', url='https://local.invalid')])
    page.goto('https://local.invalid/app/')
    page.get_by_text('Платформа администратора').click()
    page.get_by_role('button', name='Пользователи платформы', exact=True).click()
    for name, count in [('complete', 2), ('partial', 1), ('legacy', 0), ('invalid', 0)]:
        page.locator('button.at-link').filter(has_text=name).first.click()
        card = page.locator('section.at-box').filter(has=page.get_by_text('Карточка пользователя', exact=True)).last
        expect(card).to_be_visible()
        expect(card.locator('time')).to_have_count(count)
        expect(card.get_by_text('нет данных')).to_have_count(0 if count == 2 else 3-count)
        if count:
            expect(card.locator('time').first).to_have_attribute('datetime', '2023-11-14T22:13:20.000Z')
        if count == 2:
            expect(card.locator('time').last).to_have_attribute('datetime', '2023-11-14T23:13:20.000Z')
            expect(card).to_contain_text('Статус учётной записи — подтверждена')
        assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
        page.get_by_text('← К списку пользователей').click()
    assert set(calls) == {'context', 'list', 'users'}
    browser.close()
    print('PASS user card: exact timestamps, status, partial, legacy, malformed, 320px')
