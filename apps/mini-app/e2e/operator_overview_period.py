"""Overview period only. Run after npm run build. No external requests."""
from shutil import which
from urllib.parse import urlparse
from playwright.sync_api import expect, sync_playwright


periods = []
responses = [
    dict(period_days=7, new_users=3, active_users=9),
    dict(period_days=1, new_users=0, active_users=None),
    dict(period_days=30, new_users=8, active_users=10),
    dict(period_days=7, new_users=3, active_users=9),
    {},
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
        'overview': dict(verified_users=12, active_admins=1, suspended_admins=0,
                         revoked_admins=0, active_projects=1, staged_projects=0,
                         resources=2, operations=3),
    }[op]
    if op == 'overview':
        periods.append(body.get('period_days', 7))
        result.update(responses.pop(0))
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
    values = overview.locator('[aria-live] strong')
    period = overview.get_by_role('combobox')
    expect(values).to_have_text(['3', '9'])
    period.select_option('1')
    expect(values).to_have_text(['0', 'нет данных'])
    period.select_option('30')
    expect(values).to_have_text(['8', '10'])
    for _ in range(2):
        overview.get_by_text('Обновить обзор').click()
        expect(values).to_have_text(['нет данных', 'нет данных'])
        expect(overview.locator('dd')).to_have_count(8)
    assert periods == [7, 1, 30, 30, 30]
    assert set(calls) == {'context', 'list', 'overview'}
    assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
    browser.close()
    print('PASS overview: periods, zero vs unavailable, mismatched and legacy replies, 320px')
