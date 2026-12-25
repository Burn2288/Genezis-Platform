"""Scoped overview counts. Run after npm run build. No external requests."""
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
            result.update(known_members=13, active_rules=0, problem_bindings=2, open_tickets=7)
        else:
            result.update(active_rules=-1, problem_bindings=None, open_tickets="0")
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
    labels = ['Известные участники', 'Активные правила', 'Проблемные подключения', 'Открытые обращения']
    for label, count in zip(labels, [13, 0, 2, 7]):
        expect(overview.get_by_text(f'{label} — {count}', exact=True)).to_be_visible()
    assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
    legacy = True
    overview.get_by_role('combobox').select_option('30')
    for label in labels:
        expect(overview.get_by_text(f'{label} — нет данных', exact=True)).to_be_visible()
    assert set(calls) == {'context', 'list', 'overview'}
    browser.close()
    print('PASS scoped counts, zero, missing and invalid values, 320px')
