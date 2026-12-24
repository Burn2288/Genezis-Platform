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
        owner = role == 'owner'
        subject = 'owner' if owner else 'reader'
        if 'session.read' in path:
            return r.fulfill(json=dict(request_id='session', result=dict(
                subject_id=subject, session_id='session', role=role,
                purpose='STANDARD', version=1, capability_version=1)))
        if 'home.context' in path:
            return r.fulfill(json=dict(request_id='home', result=dict(projects=[])))
        if path != '/v2/contracts/FT.platform.admin.v1':
            return r.fulfill(status=403, json={})
        assert r.request.headers['x-csrf-token'] == 'fixture'
        assert r.request.headers['x-contract-version'] == '1'
        body = r.request.post_data_json
        request_id = body.pop('request_id')
        op = body.pop('operation')
        calls.append(op)
        if op == 'context':
            rights = ['registry.read', 'registry.manage', 'audit.read'] if owner else (
                ['audit.read'] if role == 'audit' else ['registry.read'])
            result = dict(subject_id=subject, global_owner=owner, rights=rights,
                          spaces=[dict(kind='personal'), dict(kind='platform')])
        elif op == 'list':
            result = dict(owner_id='owner', admins=list(admins.values()))
        elif op == 'overview':
            assert not body
            result = dict(verified_users=len(ids), active_admins=1, suspended_admins=0,
                          revoked_admins=1, active_projects=4, staged_projects=3,
                          resources=8, operations=42)
            if invalid:
                result.pop('operations')
        elif op == 'users':
            assert set(body) <= {'q','limit','offset'}
            offset, limit = body['offset'], body['limit']
            assert limit == 10
            users = [dict(subject_id=i, global_owner=i == 'owner',
                          admin_status=admins.get(i, {}).get('status'),
                          version=admins.get(i, {}).get('version', 0))
                     for i in ids if body.get('q', '').lower() in i.lower()]
            end = offset + limit
            result = dict(items=users[offset:end], offset=offset, limit=limit,
                          total=len(users), next_offset=end if end < len(users) else None)
            if invalid:
                result['items'][0]['version'] = -1
        elif op == 'grant':
            target = body['target_id']
            assert owner and target in ('user-09','revoked')
            assert body == dict(target_id=target, expected_version=admins.get(target, {}).get('version', 0),
                                rights=['registry.read'])
            writes.append(target)
            if conflict:
                return r.fulfill(status=409, json={'code':'CONFLICT'})
            result = dict(subject_id=target, version=body['expected_version']+1,
                          rights=body['rights'], status='active')
            admins[target] = result
        elif op == 'audit':
            result = []
        elif op == 'projects':
            result = dict(items=[], total=0, offset=0, limit=25, next_offset=None)
        else:
            raise AssertionError(op)
        return r.fulfill(json=dict(request_id=request_id, result=result))

    page.route('**/*', serve)
    page.context.add_cookies([dict(name='genezis_csrf', value='fixture', url='https://local.invalid')])
    page.set_viewport_size(dict(width=320, height=680))
    ids = ['owner','reader','revoked','u'*120] + ['user-%02d' % i for i in range(10)]
    admins = {i:dict(subject_id=i, status=state, rights=['registry.read'], version=7)
              for i,state in [('reader','active'),('revoked','revoked')]}
    invalid = conflict = False
    calls, writes = [], []

    def button(label):
        return page.get_by_role('button', name=label, exact=True)

    def click(label):
        button(label).click()

    def shown(label):
        page.get_by_text(label, exact=False).first.wait_for()

    def fits():
        assert page.evaluate('document.documentElement.scrollWidth<=innerWidth')

    def enter():
        page.goto('https://local.invalid/app/')
        page.get_by_text('Платформа владельца' if role=='owner' else 'Платформа администратора').click()
        shown('История действий' if role=='audit' else 'Администраторы')

    def card(subject):
        page.locator('button.at-link').filter(has_text=subject).first.click()
        shown('Карточка пользователя')
        fits()

    role = 'owner'
    enter()
    click('Обзор платформы')
    page.locator('dd').first.wait_for()
    assert page.locator('dd').all_text_contents()==['14','1','0','1','4','3','8','42']
    fits()
    invalid = True
    click('Обновить обзор')
    shown('Не удалось загрузить обзор')
    assert not page.locator('dd').count()
    invalid = False
    click('Пользователи платформы')
    shown('Показаны 1–10 из 14')
    fits()
    assign = 'Назначить администратором'
    for subject in ['owner','reader','u'*120]:
        card(subject)
        if subject!='u'*120:
            assert not button(assign).count()
        click('← К списку пользователей')
    click('Следующая страница')
    shown('Показаны 11–14 из 14')
    click('Предыдущая страница')
    shown('Показаны 1–10 из 14')
    search = page.get_by_role('searchbox')
    search.fill('missing')
    click('Найти')
    shown('По запросу ничего не найдено')
    click('Сбросить поиск')
    shown('Показаны 1–10 из 14')
    search.fill('USER-09')
    click('Найти')
    shown('Показаны 1–1 из 1')
    card('user-09')
    click(assign)
    assert button('Подтвердить').is_disabled() and not writes
    assert not page.locator('.at-admin input:not([type=checkbox])').count()
    page.get_by_label('Просмотр реестра').check()
    fits()
    assert not writes
    page.locator('form.at-admin').evaluate('(f)=>{f.requestSubmit();f.requestSubmit()}')
    shown('Изменения сохранены')
    assert writes==['user-09']
    click('Пользователи платформы')
    card('revoked')
    click(assign)
    page.get_by_label('Просмотр реестра').check()
    conflict = True
    click('Подтвердить')
    shown('Запись уже изменилась')
    assert writes==['user-09','revoked']
    click('Реестр')
    shown('Администраторы')
    conflict = False
    click('Назначить администратора')
    click('Выбрать из подтверждённых пользователей')
    card('revoked')
    click(assign)
    click('Подтвердить')
    shown('Изменения сохранены')
    assert admins['revoked']['version']==8
    click('Пользователи платформы')
    card('revoked')
    assert not button(assign).count()
    click('← К списку пользователей')
    click('← Управление платформой')
    shown('Администраторы')
    click('История')
    shown('Действий пока нет')
    click('Проекты платформы')
    shown('Записей нет')
    role = 'admin'
    enter()
    assert not button('Назначить администратора').count() and not button('История').count()
    invalid = True
    click('Пользователи платформы')
    shown('Не удалось подтвердить результат')
    invalid = False
    click('Повторить')
    card('user-01')
    assert not button(assign).count()
    click('← К списку пользователей')
    ids.clear()
    click('Обновить список')
    shown('Подтверждённых пользователей пока нет')
    role = 'audit'
    calls.clear()
    enter()
    assert not button('Пользователи платформы').count() and not button('Обзор платформы').count()
    assert set(calls)=={'context','audit'}, calls
    assert not errors and writes==['user-09','revoked','revoked'], (errors,writes)
    print('PASS 320px: 8 counts, 14 users, search, pagination, empty/error, owner, reader, audit, grant, 409')
