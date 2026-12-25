"""Audit history only. Run after npm run build. No external requests."""
from shutil import which
from urllib.parse import urlparse
from playwright.sync_api import expect, sync_playwright


queries = []


denied = False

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
        result = dict(subject_id='reader', global_owner=False, rights=['audit.read','registry.read'],
                      spaces=[dict(kind='personal'), dict(kind='platform')])
    elif op == 'list':
        result = dict(admins=[], owner_id='owner')
    elif op == 'audit':
        result = []
    else:
        queries.append(op)
        if denied:
            return route.fulfill(status=403, json={})
        detail = 'operation_id' in body
        if detail:
            assert op == 'operations' and body['project_id'] == 'proj1' and body['operation_id'] == 'failed1'
        else:
            assert body['offset'] == 0
        failed = op == 'failed_operations' or detail
        operation = dict(event_id='failed1' if failed else 'op1', resource_id=None, project_id='proj1',
                         state='FAILED' if failed else 'SUCCEEDED', command_id='fixture', created_at=1700000000)
        if op == 'failed_operations' and queries.count(op) == 2:
            operation['state'] = 'UNKNOWN'
        row = dict(at_secs=1700000000, project='proj1')
        items = {
            'settings_changes': dict(row, id='community', actor='reader', status='COMMITTED'),
            'rule_publications': dict(row, id='rule1', actor='editor', status='PUBLISHED', version=3),
            'operations': operation,
            'failed_operations': operation,
            'ticket_history': dict(row, id='ticket1', created=1699999999, status='ASSIGNED'),
        }
        result = dict(items=[items[op]], total=1, offset=0, limit=20 if op == 'ticket_history' else 25)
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

    click('История')
    select = page.get_by_label('Раздел журнала')
    panel = page.get_by_test_id('activity-history')
    for source, label in [('settings_changes','COMMITTED'), ('rule_publications','rule1 · v3'),
                          ('operations','Выполнено'), ('failed_operations','Ошибка')]:
        select.select_option(source)
        expect(panel.locator('article')).to_contain_text(label)
        assert queries[-1] == source
    click('Открыть операцию')
    expect(page.get_by_role('dialog')).to_contain_text('failed1')
    page.keyboard.press('Escape')
    panel.get_by_text('Обновить', exact=True).click()
    expect(panel.get_by_role('alert')).to_be_visible()
    expect(panel.locator('article')).to_have_count(0)
    select.select_option('ticket_history')
    expect(panel.locator('article')).to_contain_text('ticket1')
    expect(panel.locator('time')).to_have_count(2)
    denied = True
    panel.get_by_text('Обновить', exact=True).click()
    expect(panel.get_by_role('alert')).to_be_visible()
    expect(panel.locator('article')).to_have_count(0)
    browser.close()
    print('PASS five activity sources, operation card, invalid failure status, revoked access')
