"""F-03.19 isolation regression. Run after npm run build. All requests intercepted."""
from shutil import which
from urllib.parse import urlparse
from playwright.sync_api import expect, sync_playwright


subject = 'subj-tg-12345'
calls = []
markers = ['fixture-profile', 'fixture-ticket-note', 'fixture-public', 'fixture-custody']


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
    if op == 'context':
        result = dict(subject_id='reader', global_owner=False, support_available=True,
                      rights=['registry.read', 'audit.read', 'audit.review'],
                      spaces=[dict(kind='personal'), dict(kind='platform')])
    elif op == 'list':
        result = dict(owner_id='owner', admins=[])
    elif op == 'users':
        # Unexpected extra fields must never become user-level notes.
        row = dict(subject_id=subject, global_owner=False, admin_status=None, version=0,
                   profile=dict(bio=markers[0]), internal_custody_note=markers[3])
        if 'tickets_offset' in body:
            assert body['q'] == '12345' and body['tickets_offset'] == 0
            ticket = dict(id='t1', project='club', title='Помощь', state='OPEN',
                          updated=1700000000, notes=[markers[1]], body=markers[2], can_note=True)
            row['tickets'] = dict(offset=0, next_offset=None, items=[ticket])
        result = dict(items=[row], total=1, limit=body['limit'], offset=0, next_offset=None)
    else:
        return route.fulfill(status=403, json={})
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
    page.locator('button.at-link').filter(has_text=subject).first.click()
    expect(page.get_by_text('Карточка пользователя', exact=True)).to_be_visible()
    page.get_by_role('button', name='История обращений', exact=True).click()
    expect(page.get_by_text('club · t1 · Открыто')).to_be_visible()
    for marker in markers:
        expect(page.get_by_text(marker, exact=False)).to_have_count(0)
    expect(page.locator('textarea, [contenteditable="true"]')).to_have_count(0)
    expect(page.get_by_text('Добавить заметку')).to_have_count(0)
    assert set(calls) == {'context', 'list', 'users'}
    browser.close()
    print('PASS user card isolates profile, ticket and custody fields at 320px')
