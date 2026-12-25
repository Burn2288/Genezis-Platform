"""After npm run build. All browser traffic is intercepted on local fixtures."""
from shutil import which
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright

BASE = 'https://local.invalid/app/'
SESSION = 'fixture-current'
EXPIRY = '2099-04-11T10:35:00Z'


def check(browser, receipt):
    page = browser.new_page(locale='ru-RU', viewport=dict(width=320, height=590))
    page.set_default_timeout(5000)
    page.context.add_cookies([dict(name='genezis_csrf', value='fixture', url=BASE)])
    page.add_init_script("window.Telegram = {WebApp:{initData:'fixture'}}")
    calls, errors = [], []
    page.on('pageerror', lambda error: errors.append(str(error)))

    def serve(route):
        request = route.request
        url = urlparse(request.url)
        assert url.netloc == 'local.invalid'
        path = url.path
        if path.startswith('/app/assets/'):
            return route.fulfill(path='dist/' + path[5:])
        if path.startswith('/app/vendor'):
            return route.fulfill(body='', content_type='application/javascript')
        if path.startswith('/app/'):
            return route.fulfill(path='dist/index.html')
        if path == '/v2/runtime':
            return route.fulfill(json=dict(environment='pilot', ft_operator_profile=True,
                                           capabilities=dict(synthetic_personas=False)))

        def ok(result):
            return route.fulfill(json=dict(request_id='fixture', result=result))

        if 'session.read' in path:
            return ok(dict(subject_id='fixture-member', session_id=SESSION, role='member',
                           purpose='STANDARD', expires_at=EXPIRY, version=7, capability_version=1))
        if 'home.context' in path:
            return ok(dict(subject_id='fixture-member', projects=[]))
        if 'FT.platform.admin' in path:
            return ok(dict(subject_id='fixture-member', global_owner=False, rights=[], spaces=[dict(kind='personal')]))
        if 'FT.projects' in path:
            assert request.post_data_json == dict(op='list')
            return ok(dict(version=0, selected_project_id=None, projects=[]))
        if 'preferences.read' in path:
            return ok(dict(locale='ru', reduced_motion=True, version=1))
        if path.endswith('/CR-02.session.revoke.v1'):
            q = request.post_data_json
            assert request.method == 'POST' and request.headers['x-csrf-token'] == 'fixture'
            assert q['scope'] == dict(kind='GLOBAL_OWNER') and q['input'] == dict(session_id=SESSION)
            assert q['expected_version'] == 7 and q['idempotency_key']
            calls.append(path)
            if receipt is None:
                return route.fulfill(status=503, json={})
            return ok(dict(session_id=receipt, state='REVOKED', version=8, expires_at=EXPIRY))
        errors.append(path)
        return route.fulfill(status=403, json={})

    page.route('**/*', serve)
    test = page.get_by_test_id
    try:
        page.goto(BASE)
        page.get_by_role('button', name='Профиль', exact=True).click()
        page.get_by_role('button', name='Настройки', exact=True).click()
        panel = test('current-session')
        expect(panel).to_contain_text('Сеанс активен')
        expect(panel.locator('time')).to_have_attribute('datetime', EXPIRY)
        assert SESSION not in panel.inner_text()
        test('session-end').click()
        dialog = test('session-end-dialog')
        dialog.get_by_role('button', name='Отмена', exact=True).click()
        expect(dialog).to_have_count(0)
        assert not calls
        test('session-end').click()
        assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
        test('session-end-confirm').click()
        expect(test('telegram-logout')).to_contain_text(
            'Вы вышли из GENEZIS' if receipt == SESSION else 'Сервер не подтвердил выход')
        expect(panel).to_have_count(0)
        expect(page.get_by_role('navigation')).to_have_count(0)
        assert len(calls) == 1 and not errors, (calls, errors)
    finally:
        page.unroute_all(behavior='wait')
        page.context.close()


with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=which('chromium'))
    try:
        for result in [SESSION, 'other', None]:
            check(browser, result)
        print('PASS session status, cancel, own revoke, mismatched receipt and unavailable server')
    finally:
        browser.close()
