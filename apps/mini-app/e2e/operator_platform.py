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
            if not legacy:
                for n, user in enumerate(users):
                    user.update(registered_at=1700000000+n*86400,
                                owned_projects=26 if user['subject_id'] in ('user-09','user-01') else 0)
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
            assert set(body) <= {'q','limit','offset','owner_subject_id'}
            subject_filter = body.get('owner_subject_id')
            assert body['limit']==25
            rows = []
            if subject_filter in ('user-09','user-01'):
                rows = [dict(project_id='p'+str(i), owner_subject_id=subject_filter,
                             name='Клуб '+str(i), status='ACTIVE', created_at=1700000000,
                             activated_at=1700000100) for i in range(26)]
                rows[0].update(status='STAGED', created_at=None, activated_at=None)
                if mismatch:
                    rows[1].update(name='Чужой проект', owner_subject_id='other')
                if missing:
                    del rows[1]['owner_subject_id']
            elif subject_filter is not None:
                assert subject_filter=='user-02'
            filtered = [i for i in rows if body.get('q','') in i['name']]
            offset=body['offset']
            result=dict(items=filtered[offset:offset+25], offset=offset, limit=25,
                        total=len(filtered), next_offset=offset+25 if offset+25<len(filtered) else None)
        elif op in ('resources','timeline'):
            assert body['project_id']=='p25' and 'owner_subject_id' not in body
            row=dict(project_id='p25',state='ACTIVE',created_at=1700000000)
            if op=='resources':
                row.update(resource_id='r',name='Группа клуба',resource_type='GROUP')
            else:
                assert owner
                row.update(event_id='event',command_id='Проверка группы')
            result=dict(items=[row], total=1, offset=0, limit=25, next_offset=None)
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
    legacy = True
    mismatch = missing = False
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
        assert not button('Проекты пользователя').count()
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
    legacy = False
    search.fill('e')
    click('Найти')
    shown('Показаны 1–10 из 13')
    shown('только на текущей странице')
    role_filter = page.get_by_role('combobox', name='Роль')
    sorting = page.get_by_role('combobox', name='Сортировка')
    role_filter.select_option(label='Администратор')
    shown('Видно 1 из 10')
    click('Следующая страница')
    shown('На этой странице нет пользователей выбранной роли')
    role_filter.select_option(label='Пользователь')
    sorting.select_option(label='Сначала новые')
    assert 'user-09' in page.locator('.ft-project-name').first.inner_text()
    sorting.select_option(label='Больше проектов')
    fits()
    card('user-09')
    shown('Регистрация —')
    shown('Проектов во владении — 26')
    for mismatch, missing in [(True,False),(False,True)]:
        click('Проекты пользователя')
        shown('Не удалось проверить принадлежность проектов')
        assert 'Чужой проект' not in page.locator('body').inner_text()
        assert not button('Открыть проект').count()
        click('← К карточке пользователя')
    mismatch = missing = False
    click('Проекты пользователя')
    shown('Дата создания не указана')
    assert '1970' not in page.locator('body').inner_text()
    search.fill('Клуб')
    click('Найти')
    shown('Найдено записей — 26')
    click('Следующая страница')
    shown('Клуб 25')
    click('Открыть проект')
    shown('Группа клуба')
    assert search.input_value()==''
    search.fill('Группа')
    click('Найти')
    shown('Группа клуба')
    click('Журнал')
    shown('Проверка группы')
    fits()
    click('Ресурсы')
    shown('Группа клуба')
    assert search.input_value()=='Группа'
    click('← Проекты пользователя')
    shown('Клуб 25')
    assert search.input_value()=='Клуб' and button('Предыдущая страница').count()==1
    click('← К карточке пользователя')
    shown('Карточка пользователя')
    click('← К списку пользователей')
    shown('Показаны 11–13 из 13')
    assert search.input_value()=='e' and role_filter.input_value()=='Пользователь'
    assert sorting.input_value()=='projects'
    role_filter.select_option(label='Все роли')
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
    click('Проекты пользователя')
    click('Следующая страница')
    click('Открыть проект')
    shown('Группа клуба')
    assert not button('Журнал').count()
    click('← Проекты пользователя')
    click('← К карточке пользователя')
    click('← К списку пользователей')
    card('user-02')
    click('Проекты пользователя')
    shown('Записей нет')
    click('← К карточке пользователя')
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
    print('PASS owner isolation, legacy contract, null dates, role filter, sort, back navigation')
    print('PASS 320px: 8 counts, 14 users, search, pagination, empty/error, owner, reader, audit, grant, 409')
