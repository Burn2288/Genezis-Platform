"""Recent audit events. Run after npm run build. No external requests."""
from shutil import which
from urllib.parse import urlparse
from playwright.sync_api import expect, sync_playwright


rights = ["registry.read"]
calls = []
events = [dict(seq=i, actor='owner', target=f'user-{i}', operation='grant',
               occurred_at='2026-01-03T17:04:05Z',
               result=dict(subject_id=f'user-{i}', rights=['registry.read'], status='active', version=1))
          for i in range(6, 0, -1)]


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
        'context': dict(subject_id='reader', global_owner=False, rights=rights,
                        spaces=[dict(kind='personal'), dict(kind='platform')]),
        'list': dict(owner_id='owner', admins=[]),
        'overview': dict(verified_users=12, active_admins=1, suspended_admins=0,
                         revoked_admins=0, active_projects=1, staged_projects=0,
                         resources=1, operations=3),
        'audit': events,
    }[op]
    return route.fulfill(json=dict(request_id=body['request_id'], result=result))


with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=which('chromium'))
    def enter():
        page = browser.new_page(locale='ru-RU', viewport={'width': 320, 'height': 700})
        page.set_default_timeout(4000)
        page.route('**/*', serve)
        page.context.add_cookies([dict(name='genezis_csrf', value='fixture', url='https://local.invalid')])
        page.goto('https://local.invalid/app/')
        page.get_by_text('Платформа администратора').click()
        page.get_by_role('button', name='Обзор платформы', exact=True).click()
        overview = page.get_by_role('region', name='Обзор платформы')
        return page, overview

    page, overview = enter()
    expect(overview.get_by_text('Текущие показатели')).to_be_visible()
    recent = overview.get_by_role('region', name='Последние события')
    expect(recent).to_have_count(0)
    assert 'audit' not in calls
    rights.append('audit.read')
    page.context.close()
    page, overview = enter()
    recent = overview.get_by_role('region', name='Последние события')
    buttons = recent.get_by_role('button')
    expect(buttons).to_have_count(5)
    expect(buttons.first).to_contain_text('user-6')
    buttons.nth(2).click()
    expect(overview.get_by_text('Номер события — 4', exact=True)).to_be_visible()
    expect(overview.get_by_text('Получатель — user-4', exact=True)).to_be_visible()
    overview.get_by_text('← К последним событиям').click()
    expect(buttons).to_have_count(5)
    assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
    events.clear()
    overview.get_by_text('Обновить обзор').click()
    expect(recent.get_by_text('Действий пока нет.')).to_be_visible()
    assert calls.count('audit') == 2
    browser.close()
    print('PASS audit permission, newest five, selected event, back, empty refresh, 320px')
