"""Staff card. Run after npm run build. No external requests."""
from shutil import which
from urllib.parse import urlparse
from playwright.sync_api import expect, sync_playwright


staff = dict(subject_id='subj-tg-123', status='active', version=3, rights=['registry.read'])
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
            subject_id='owner', session_id='session', role='owner',
            purpose='STANDARD', version=1, capability_version=1)))
    if 'home.context' in path:
        return route.fulfill(json=dict(request_id='home', result=dict(projects=[])))
    if path != '/v2/contracts/FT.platform.admin.v1':
        return route.fulfill(status=403, json={})
    body = route.request.post_data_json
    op = body['operation']
    calls.append(op)
    if op == 'context':
        result = dict(subject_id='owner', global_owner=True,
                      rights=['registry.read', 'registry.manage', 'audit.read'],
                      spaces=[dict(kind='personal'), dict(kind='platform')])
    elif op == 'list':
        result = dict(owner_id='owner', admins=[staff])
    elif op == 'users':
        assert body['q'] == staff['subject_id']
        result = dict(items=[dict(subject_id=body['q'], admin_status='active', version=3,
                                  global_owner=False, last_activity_at=1700003600)],
                      total=1, limit=1, offset=0, next_offset=None)
    elif op == 'audit':
        if 'audit_actor' in body:
            assert body['audit_actor'] == staff['subject_id'] and 'audit_target' not in body
            result = []
        else:
            assert body['audit_target'] == staff['subject_id']
            result = [dict(seq=v, target=staff['subject_id'], operation=action,
                           occurred_at=at, result=dict(staff, version=v))
                      for v, action, at in [(3, 'change', '2023-11-14T22:20:00Z'),
                                            (2, 'grant', '2023-11-14T22:13:20Z')]]
    else:
        assert op in ('suspend', 'revoke')
        assert body['target_id'] == staff['subject_id'] and body['expected_version'] == staff['version']
        staff.update(version=staff['version']+1, status='suspended' if op == 'suspend' else 'revoked')
        result = staff
    return route.fulfill(json=dict(request_id=body['request_id'], result=result))


with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=which('chromium'))
    page = browser.new_page(locale='ru-RU', viewport={'width': 320, 'height': 700})
    page.set_default_timeout(4000)
    page.route('**/*', serve)
    page.context.add_cookies([dict(name='genezis_csrf', value='fixture', url='https://local.invalid')])
    page.goto('https://local.invalid/app/')
    page.get_by_text('Платформа владельца').click()
    def click(label):
        page.get_by_role('button', name=label, exact=True).click()

    page.get_by_text('Даты сотрудника', exact=True).click()
    dates = page.locator('details time')
    expect(dates.first).to_have_attribute('datetime', '2023-11-14T22:13:20.000Z')
    expect(dates.last).to_have_attribute('datetime', '2023-11-14T23:13:20.000Z')
    click('Действия сотрудника')
    expect(page.get_by_text('История действий', exact=True)).to_be_visible()
    assert calls.count('audit') == 2
    click('Реестр')
    for action, state in [('Приостановить', 'Приостановлен'), ('Отозвать', 'Отозван')]:
        click(action)
        click('Подтвердить')
        expect(page.get_by_text(state, exact=True)).to_be_visible()
    assert calls.count('suspend') == calls.count('revoke') == 1
    assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
    browser.close()
    print('PASS staff dates, actor history, suspend, revoke, 320px')
