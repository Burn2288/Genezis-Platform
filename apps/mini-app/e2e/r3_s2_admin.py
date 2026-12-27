"""Run after npm run build with Python Playwright and Chromium. All responses are local fixtures."""
from shutil import which
from playwright.sync_api import expect, sync_playwright
from urllib.parse import urlparse
with sync_playwright() as p:
    b = p.chromium.launch(executable_path=which('chromium'))
    page = b.new_page(locale='ru-RU')
    page.set_default_timeout(5000)
    errors = []
    page.on('pageerror', lambda e: errors.append(str(e)))

    settings = dict(version=1, presentation=dict(name='GENEZIS', description='', greeting='Привет',
                                                launch_label='Открыть GENEZIS', default_locale='ru'))
    activity="settings_changes rule_publications operations failed_operations ticket_history".split()
    history="registrations project_creations appointments rights_changes connections".split()
    ticket = dict(ticket_id="t1", tenant_id="p1", project="Клуб", title="Проверка",
               kind="COMPLAINT", state="OPEN", assignment="UNASSIGNED",
               created=1700000000, updated=1700000100)

    extra = dict(version=1, assignees=["a", "b"], can_reply=True, messages=[], notes=[],
                 can_note=True, can_close=True, can_reopen=False, resolution=None)
    extra["messages"] = [dict(body="Первое уточнение", customer=True, created=1700000010),
                         dict(body="Первый ответ", customer=False, created=1700000020)]
    window_response = 'match'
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
            rights = ["registry.read", "registry.manage", "audit.read"]
            result = dict(subject_id=subject, global_owner=owner, support_available=True, rights=rights,
                          spaces=[dict(kind='personal'), dict(kind='platform')])
        elif op == 'list':
            result = dict(owner_id='owner', admins=list(admins.values()))
        elif op=="support":
            result=dict(subject_id=subject)
            if body["input"]["view"]=="QUEUE":
                result.update(items=[ticket],total=1,offset=0,limit=20)
            else:
                result.update(card=dict(ticket,body="Текст обращения",**extra))
        elif op in ("bots","resource_registry"):
            assert body in (dict(offset=0),dict(offset=0,resource_type="GROUP"),dict(offset=0,resource_type="CHANNEL"))
            result=dict(items=[],total=0,limit=25,offset=0,next_offset=None)
        elif op in activity+history:
            assert body==dict(offset=0)
            result=[] if op in history else dict(items=[],total=0,offset=0,limit=20 if op=="ticket_history" else 25)
        elif op in ("settings_read","settings_update"):
            if op=="settings_update":
                assert body==dict(expected_version=1,input=dict(name='Клуб',description='Команда',greeting='Привет, клуб!',launch_label='Войти',default_locale='en'))
                settings.update(version=2,presentation=body['input'])
            result=dict(subject_id="owner",can_edit=True,settings=settings)
        elif op == 'overview':
            assert body in ({},{"period_days":30},{"period_days":1})
            result = dict(period_days=body.get("period_days",7),active_users=4,new_users=2,groups=1,channels=2,known_members=5,open_tickets=1,bots=3,active_rules=7,problem_bindings=2,verified_users=len(ids), active_admins=1, suspended_admins=0,
                          revoked_admins=1, active_projects=4, staged_projects=3,
                          resources=8, operations=42)
        elif op == 'users':
            window = body.get("user_window")
            if window:
                assert set(body) == {"period_days", "user_window", "limit", "offset"}
                assert window in ("active", "new") and body["period_days"] in (1,7,30)
                if window_response == "reject":
                    return r.fulfill(status=400, json=dict(code="INVALID_INPUT"))
            else:
                assert set(body) <= {"q","limit","offset"}
            offset, limit = body['offset'], body['limit']
            assert limit == 10
            users = [dict(subject_id=i, global_owner=i == 'owner',
                          admin_status=admins.get(i, {}).get('status'),
                          version=admins.get(i, {}).get('version', 0))
                     for i in ids if body.get('q', '').lower() in i.lower()]
            end = offset + limit
            result = dict(items=users[offset:end], offset=offset, limit=limit,
                          total=len(users), next_offset=end if end < len(users) else None)
            if window and window_response != "missing":
                result.update(period_days=body["period_days"],user_window=window)
                if window_response == "days":
                    result["period_days"] = 30
                if window_response == "kind":
                    result["user_window"] = "active"
        elif op == 'audit':
            assert role in ('owner', 'both', 'audit')
            assert body in ({}, {'before':3})
            result = []
        elif op == 'projects':
            assert body == dict(limit=25, offset=0, **({"q":"Клуб"} if "q" in body else {}))
            result = dict(items=[], total=int("q" in body), offset=0, limit=25, next_offset=None)
        else:
            raise AssertionError(op)
        return r.fulfill(json=dict(request_id=request_id, result=result))

    page.route('**/*', serve)
    page.context.add_cookies([dict(name='genezis_csrf', value='fixture', url='https://local.invalid')])
    page.set_viewport_size(dict(width=320, height=680))
    ids = ['owner','reader','revoked','u'*120] + ['user-%02d' % i for i in range(10)]
    admins = {i:dict(subject_id=i, status=state, rights=['registry.read'], version=7)
              for i,state in [('reader','active'),('revoked','revoked')]}
    calls = []

    def button(label):
        return page.get_by_role('button', name=label, exact=True)

    def click(label):
        button(label).click()

    def shown(label):
        page.get_by_text(label, exact=False).first.wait_for()

    def fits():
        assert page.evaluate('document.documentElement.scrollWidth<=innerWidth')

    def card(subject):
        page.locator('button.at-link').filter(has_text=subject).first.click()
        shown('Карточка пользователя')
        fits()

    role = 'owner'
    page.goto('https://local.invalid/app/')
    page.get_by_text('Админ').first.click(); fits()
    def press(label):
        page.get_by_text(label,exact=True).first.click()
    def requested(op):
        return page.expect_response(lambda res: res.request.post_data_json.get("operation") == op)

    for value in ["30", "1", "7"]:
        with page.expect_response(lambda res: res.request.post_data_json.get("operation") == "overview" and res.request.post_data_json.get("period_days", 7) == int(value)) as response:
            page.locator("select").first.select_option(value)
        assert response.value.request.post_data_json.get("period_days", 7) == int(value)
    period = page.get_by_label("Период по всему реестру")
    press("Активные пользователи")
    shown("reader")
    expect(period).to_have_value("active")
    with requested("users") as response:
        click("Следующая страница")
    payload = response.value.request.post_data_json
    assert payload["offset"] == 10 and payload["period_days"] == 7 and payload["user_window"] == "active"
    with requested("users") as response:
        period.select_option("new")
    assert response.value.request.post_data_json["offset"] == 0
    shown("reader")
    search = page.get_by_role("searchbox").first
    search.fill("reader")
    with requested("users") as response:
        click("Найти")
    assert response.value.request.post_data_json["q"] == "reader"
    expect(period).to_have_value("")
    period.select_option("active")
    expect(search).to_have_value("")
    shown("owner")
    click("← Назад")
    for window_response in ["missing", "days", "kind", "reject"]:
        press("Новые пользователи")
        shown("Сервер не подтвердил фильтр периода")
        expect(page.locator("button.at-link").filter(has_text="reader")).to_have_count(0)
        period.select_option("")
        shown("reader")
        click("← Назад")
    window_response = "match"
    press('Текущие показатели'); press('Подтверждённые пользователи'); shown('reader'); fits()
    card('reader'); click('← К списку пользователей'); click('← Назад')
    for label,op in [('Боты','bots'),('Группы','resource_registry'),('Каналы','resource_registry'),('Проблемные подключения','bots'),('Открытые обращения','support')]:
        with requested(op):
            press(label)
        if op=='support':
            press('Проверка'); shown('Первое уточнение'); fits(); click('К очереди')
        fits(); click('← Назад')
    press("Проекты")
    shown("Записей нет")
    page.locator('input[name=q]').fill("Клуб")
    click("Найти")
    shown("Не удалось подтвердить результат")
    click("← Назад")
    for label,op in [('Проекты','projects'),('Боты и группы',None),('Администраторы','list'),('Журнал действий','audit')]:
        if op:
            with requested(op):
                press(label)
        else:
            press(label)
            shown("Группы и каналы")
        fits()
        if label=='Журнал действий':
            for key in activity+history:
                with requested(key):
                    page.locator("select").first.select_option(key)
                assert calls[-1]==key
                fits()
        click('← Назад')
    press('Настройки платформы'); press('Основная информация')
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
    assert calls[-3:] == ["settings_read", "settings_update", "settings_read"]
    assert not errors, errors
