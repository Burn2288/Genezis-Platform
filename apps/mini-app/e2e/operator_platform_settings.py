"""Platform settings. Run after npm run build. No external requests."""
from shutil import which
from urllib.parse import urlparse
from playwright.sync_api import expect, sync_playwright


staff = dict(subject_id='subj-tg-123', status='active', version=3, rights=['registry.read'])
calls = []
editable = True
settings = dict(version=1, presentation=dict(name='GENEZIS', description='', greeting='Привет',
                                            launch_label='Открыть GENEZIS', default_locale='ru'))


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
            assert body['input'] == dict(name='Клуб', description='Команда', greeting='Привет, клуб!',
                                         launch_label='Войти', default_locale='en')
            settings.update(version=2, presentation=body['input'])
        result = dict(subject_id='owner', can_edit=editable, settings=settings)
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
    panel.get_by_label('Название платформы').fill('Клуб')
    panel.get_by_label('Описание').fill('Команда')
    panel.get_by_label('Приветствие').fill('<b>нет</b>')
    expect(save).to_be_disabled()
    panel.get_by_label('Приветствие').fill('Привет, клуб!')
    panel.get_by_label('Текст кнопки запуска').fill('Войти')
    panel.get_by_label('Язык по умолчанию').select_option('en')
    expect(page.get_by_test_id('launch-preview')).to_contain_text('Войти')
    save.click()
    expect(panel.get_by_text('Настройки сохранены')).to_be_visible()
    click('Обновить настройки')
    expect(panel.get_by_label('Приветствие')).to_have_value('Привет, клуб!')
    expect(panel.get_by_label('Язык по умолчанию')).to_have_value('en')
    assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
    panel.get_by_label('Описание').fill('Другое')
    settings['version'] = 3
    save.click()
    expect(panel.get_by_role('alert')).to_contain_text('уже изменились')
    editable = False
    click('Обновить настройки')
    expect(panel.get_by_label('Описание')).to_be_disabled()
    expect(save).to_have_count(0)
    assert calls.count('settings_update') == 2
    browser.close()
    print('PASS settings preview, validation, save, refresh, conflict, read-only, 320px')
