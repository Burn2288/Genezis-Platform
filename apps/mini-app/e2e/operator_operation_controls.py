"""CR-10 platform controls. Run after npm run build. No external requests."""
from shutil import which
from urllib.parse import urlparse
from playwright.sync_api import expect, sync_playwright


rows = {key: dict(event_id=key, project_id='club', resource_id='group',
                  command_id='CR-04.entry.action.v1', state=state, created_at=1700000000)
        for key, state in [('queued', 'QUEUED'), ('uncertain', 'UNKNOWN'), ('readonly', 'UNKNOWN')]}
controls = dict(queued=dict(action='cancel', version=3), uncertain=dict(action='reconcile', version=7))
writes = []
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
    command = path.rsplit('/', 1)[-1]
    if command not in ('FT.platform.admin.v1', 'CR-10.operation.cancel.v1', 'CR-10.operation.reconcile.v1'):
        if command.startswith(('CR-04.', 'CR-08.', 'CR-10.')):
            calls.append('unexpected-effect')
        return route.fulfill(status=403, json={})
    body = route.request.post_data_json
    if command in ('CR-10.operation.cancel.v1', 'CR-10.operation.reconcile.v1'):
        key = body['input']['operation_id']
        control = controls[key]
        assert command == 'CR-10.operation.' + control['action'] + '.v1'
        assert body['scope'] == dict(kind='TENANT', tenant_id='club', resource_id='group')
        assert body['input'] == dict(operation_id=key)
        assert body['expected_version'] == control['version']
        assert body['idempotency_key'] and route.request.headers['x-csrf-token'] == 'fixture'
        writes.append((key, body['expected_version']))
        if len(writes) == 3:
            controls.pop(key)
            return route.fulfill(status=409, json=dict(code='VERSION_CONFLICT'))
        if key == 'queued':
            controls.pop(key)
            rows[key]['state'] = 'CANCELLED'
            result = dict(operation_id=key, state='CANCELLED', version=4, reason_code='CANCELLED_UNSENT')
        else:
            control['version'] += 1
            result = dict(operation_id=key, state='UNKNOWN', reason_code='RECONCILED_STILL_UNKNOWN')
    else:
        assert command == 'FT.platform.admin.v1'
        op = body['operation']
        calls.append(op)
        if op == 'operations':
            key = body.get('operation_id')
            items = list(rows.values())
            if key:
                assert body['project_id'] == 'club'
                items = [dict(rows[key], control=controls.get(key))]
            result = dict(items=items, total=len(items), offset=0, limit=25, next_offset=None)
        elif op == 'context':
            result = dict(subject_id='reader', global_owner=False, rights=['registry.read', 'audit.read'],
                          spaces=[dict(kind='personal'), dict(kind='platform')])
        else:
            assert op == 'list'
            result = dict(owner_id='owner', admins=[])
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

    click('Операции платформы')
    card = page.get_by_role('dialog')

    def open_card(key):
        page.locator('article').filter(has_text='Код операции — ' + key).get_by_role('button').click()
        expect(card.get_by_text('Карточка операции', exact=True)).to_be_visible()

    def confirm():
        card.get_by_role('button', name='Подтвердить').evaluate('(b) => { b.click(); b.click(); }')

    open_card('readonly')
    expect(card.get_by_text('Сверить результат')).to_have_count(0)
    click('← Назад')
    open_card('queued')
    click('Отменить операцию')
    assert not writes
    confirm()
    expect(card.get_by_text('Состояние — Отменена')).to_be_visible()
    expect(card.get_by_text('Отменить операцию')).to_have_count(0)
    click('← Назад')
    open_card('uncertain')
    click('Сверить результат')
    confirm()
    expect(card.get_by_text('Результат остаётся неизвестным.', exact=False)).to_be_visible()
    assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
    click('Сверить результат')
    confirm()
    expect(card.get_by_role('alert')).to_be_visible()
    expect(card.get_by_text('Сверить результат')).to_have_count(0)
    card.get_by_role('button', name='Обновить').click()
    expect(card.get_by_text('Состояние — Результат неизвестен')).to_be_visible()
    expect(card.get_by_text('Сверить результат')).to_have_count(0)
    assert 'unexpected-effect' not in calls
    assert writes == [('queued', 3), ('uncertain', 7), ('uncertain', 8)], writes
    browser.close()
    print('PASS CR-10, scoped CAS, confirmation, duplicate click, UNKNOWN, 409, read-only refresh')
