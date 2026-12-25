"""Platform settings. Run after npm run build. No external requests."""
from shutil import which
from urllib.parse import urlparse
from playwright.sync_api import expect, sync_playwright


staff = dict(subject_id='subj-tg-123', status='active', version=3, rights=['registry.read'])
calls = []
editable = True
settings = dict(version=1, presentation=dict(name='GENEZIS', description='', greeting='Привет',
                                            launch_label='Открыть GENEZIS', default_locale='ru'))


settings['access'] = dict(registration_open=True, closed_testing=False, allowed_ids=[],
                          maintenance=False, maintenance_message='')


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
    else:
        assert op in ('settings_read', 'settings_update')
        assert route.request.headers['x-contract-version'] == '1'
        assert route.request.headers['x-csrf-token'] == 'fixture'
        if op == 'settings_update':
            assert editable
            if body['expected_version'] != settings['version']:
                return route.fulfill(status=409, json={'code':'PLATFORM_SETTINGS_CONFLICT'})
            assert body['input'] == settings['presentation']
            assert body['access'] == dict(registration_open=False, closed_testing=True,
                allowed_ids=['9007199254740993','42'], maintenance=True, maintenance_message='До 12 UTC')
            settings.update(version=2, access=body['access'])
        result = dict(subject_id='owner', can_edit=editable, settings=settings if editable else
                      {k:v for k,v in settings.items() if k != 'access'})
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

    page.get_by_role('button', name='Настройки платформы').click()
    panel = page.get_by_test_id('platform-settings')
    save = panel.get_by_role('button', name='Сохранить настройки')
    expect(save).to_be_disabled()
    panel.get_by_label('Разрешить регистрацию').uncheck()
    panel.get_by_label('Закрытое тестирование').check()
    expect(panel.get_by_text('Войти сможет только владелец.')).to_be_visible()
    ids = panel.get_by_label('Допущенные Telegram ID')
    ids.fill('42\n42')
    expect(panel.get_by_role('alert')).to_contain_text('разных')
    ids.fill('9007199254740993\n42')
    panel.get_by_label('Техническое обслуживание').check()
    expect(panel.get_by_role('alert')).to_contain_text('сообщение')
    panel.get_by_label('Сообщение о технических работах').fill('До 12 UTC')
    expect(save).to_be_disabled()
    panel.get_by_label('Подтверждаю изменение условий доступа').check()
    save.click()
    expect(panel.get_by_text('Настройки сохранены')).to_be_visible()
    click('Обновить настройки')
    expect(panel.get_by_text('Настройки сохранены')).to_have_count(0)
    expect(ids).to_have_value('9007199254740993\n42')
    assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
    editable = False
    click('Обновить настройки')
    expect(panel.get_by_text('Только просмотр')).to_be_visible()
    expect(ids).to_have_count(0)
    assert calls.count('settings_update') == 1
    browser.close()
    print('PASS registration, closed testing, ID validation, maintenance, confirmation, read-only, 320px')
