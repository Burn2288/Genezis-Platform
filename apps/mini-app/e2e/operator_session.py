"""Run after npm run build with Python Playwright and Chromium. All responses are local fixtures."""
from shutil import which
from playwright.sync_api import sync_playwright
from urllib.parse import urlparse
with sync_playwright() as p:
    b = p.chromium.launch(executable_path=which('chromium'))
    page = b.new_page(locale='ru-RU')
    page.set_default_timeout(5000)
    errors = []
    page.on('pageerror', lambda e: errors.append(str(e)))

    def serve(r):
        path = urlparse(r.request.url).path
        if path.startswith('/app/assets/'):
            return r.fulfill(path='dist/' + path[5:])
        if path.startswith('/app/vendor'):
            return r.fulfill(body='', content_type='application/javascript')
        if path.startswith('/app/'):
            return r.fulfill(path='dist/index.html')
        if path == '/v2/runtime':
            return r.fulfill(json=dict(environment='pilot', ft_operator_profile=True, capabilities=dict(synthetic_personas=False)))
        if 'FT.projects' in path:
            q = r.request.post_data_json
            op = q['op']
            calls.append(op)
            assert r.request.headers['x-csrf-token'] == 'fixture' and r.request.headers['x-contract-version'] == '1' and (r.request.headers['x-contract-manifest'] == '2')
            if op != 'list':
                if fault:
                    return r.fulfill(status=fault, json={})
            return r.fulfill(json=dict(result=ws, correlation_id='fixture'))
        if 'FT.platform.admin' in path:
            q = r.request.post_data_json
            op = q['operation']
            calls.append(op)
            assert r.request.headers.get('x-csrf-token') == 'fixture' and r.request.headers.get('x-contract-version') == '1'
            if op == 'grant':
                return r.fulfill(status=503, json={})
            if op == 'context':
                rights = ['registry.read', 'audit.read', 'registry.manage'] if role == 'owner' else ['registry.read'] if role == 'admin' else []
                result = dict(subject_id=subject, global_owner=role == 'owner', rights=rights, spaces=[dict(kind='personal')] + ([dict(kind='platform')] if rights else []))
            elif op == 'list':
                result = dict(owner_id='test', admins=rows[:])
            elif op == 'audit':
                result = []
            else:
                raise AssertionError(op)
            return r.fulfill(json=dict(request_id=q['request_id'], result=result))
        if 'session.revoke' in path:
            q = r.request.post_data_json
            assert q['input'] == {'session_id': 'test'}
            assert r.request.headers['x-csrf-token'] == 'fixture'
            calls.append('revoke')
            if revoke_status != 200:
                return r.fulfill(status=revoke_status, json={})
            return r.fulfill(json=dict(request_id=q['request_id'], result=dict(
                session_id=receipt_session, state='REVOKED', version=2, expires_at='2026-12-25T12:00:00Z')))
        if 'session.read' in path:
            if role == 'out':
                return r.fulfill(status=401, json={})
            if role == '503':
                return r.fulfill(status=503, json={})
            return r.fulfill(json=dict(request_id='test', result=dict(subject_id=subject, session_id='test', role=role, purpose='STANDARD', version=1, capability_version=1)))
        if 'home.context' in path:
            return r.fulfill(json=dict(request_id='test', result=dict(projects=[])))
        return r.fulfill(status=403, json={'code': 'FORBIDDEN'})
    page.route('**/*', serve)
    calls = []
    rows = []
    page.context.add_cookies([dict(name='genezis_csrf', value='fixture', url='https://local.invalid')])

    def click(t):
        page.get_by_role('button', name=t, exact=True).click()
    role = 'member'
    ws = dict(version=0, selected_project_id=None, projects=[])
    fault = 503
    subject = 'test'
    page.goto('https://local.invalid/app/')
    page.get_by_text('＋ Создать проект').click()
    field = page.locator('[name=name]')
    field.fill('Новый проект')
    click('Создать проект')

    def blocked():
        page.get_by_text('Сервис временно недоступен', exact=True).wait_for()
        assert not page.get_by_text('Главная', exact=True).count()
    blocked()
    role = '503'
    click('Повторить попытку')
    blocked()
    role = 'out'
    click('Повторить попытку')
    page.get_by_text('Войти снова').wait_for()
    role = 'member'
    click('Войти снова')
    assert field.input_value() == 'Новый проект'
    assert calls.count('create') == 1
    fault = 401
    click('Создать проект')
    page.get_by_text('Войти снова').wait_for()
    click('Войти снова')
    assert field.input_value() == 'Новый проект'
    fault = 503
    click('Создать проект')
    blocked()
    click('Повторить попытку')
    assert field.input_value() == 'Новый проект'
    assert calls.count('create') == 3 and (not errors), (calls, errors)
    print('PASS', calls)
    role = 'out'
    page.evaluate("document.dispatchEvent(new Event('visibilitychange'))")
    page.get_by_text('Войти снова').wait_for()
    subject = 'other'
    role = 'member'
    click('Войти снова')
    assert field.input_value() == ''
    subject = 'test'
    role = 'owner'
    page.goto('https://local.invalid/app/')
    page.get_by_text('Платформа владельца').click()
    click('Назначить администратора')
    page.locator('input[required]').fill('fixture-user')
    page.get_by_label('Просмотр реестра').check()
    click('Подтвердить')
    blocked()
    click('Повторить попытку')
    click('Назначить администратора')
    assert page.get_by_label('Просмотр реестра').is_checked()
    assert page.locator('input[required]').input_value() == 'fixture-user'
    assert calls.count('grant') == 1 and (not errors), (calls, errors)
    print('PASS return, account switch, grant', calls)
    role = 'member'
    page.add_init_script("window.Telegram = {WebApp:{initData:'fixture',close(){window.closedByUser=true}}}")
    page.goto('https://local.invalid/app/')
    page.get_by_role('button', name='Профиль', exact=True).wait_for()
    role = 'out'
    page.evaluate("document.dispatchEvent(new Event('visibilitychange'))")
    page.get_by_test_id('telegram-reopen').wait_for()
    assert not page.get_by_text('Войти снова').count()
    assert not page.evaluate('!!window.closedByUser')
    click('Закрыть окно')
    assert page.evaluate('window.closedByUser') and not errors, errors
    print('PASS expired Telegram session')
    role = 'member'
    for revoke_status, receipt_session in [(200, 'test'), (503, 'test'), (200, 'other')]:
        before = calls.count('revoke')
        page.goto('https://local.invalid/app/')
        click('Профиль')
        click('Выйти')
        notice = page.get_by_test_id('telegram-logout')
        expected = 'Вы вышли из GENEZIS' if revoke_status == 200 and receipt_session == 'test' else 'Сервер не подтвердил выход'
        notice.get_by_role('heading', name=expected, exact=True).wait_for()
        assert not page.get_by_role('button', name='Войти снова', exact=True).count()
        assert not page.get_by_role('navigation').count()
        assert not page.evaluate('!!window.closedByUser')
        click('Закрыть окно')
        assert page.evaluate('window.closedByUser') and calls.count('revoke') == before + 1 and not errors
    print('PASS explicit Telegram sign-out, unavailable server and mismatched receipt')
