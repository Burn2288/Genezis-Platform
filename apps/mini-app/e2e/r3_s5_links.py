"""R3 ADMIN F-04.01–21. From apps/mini-app run python3 e2e/r3_s5_links.py. Run after npm run build. No external requests."""
from shutil import which
from urllib.parse import urlparse
from playwright.sync_api import expect, sync_playwright


project = dict(project_id='club', name='Клуб', status='ACTIVE', version=4,
               created_at=1700000000, activated_at=1700000300, owner_subject_id='subj-tg-123')
bot = dict(project_id='club', resource_id='group', binding_id='link', bot_id='12345',
           status='ACTIVE', version=2)
group = dict(project_id='club', project_name='Клуб', name='Группа клуба',
             resource_id='group', resource_type='GROUP', state='ACTIVE', created_at=1700000350,
             facts=dict(binding='ACTIVE', observed_at=1700000350, bot=bot,
                        rights=dict(admin=True, invite=True, restrict=False, delete=False, post=False)))
rows = {key: dict(event_id=key, project_id='club', resource_id='group',
                  command_id='CR-04.entry.action.v1', state=state, created_at=1700000000)
        for key, state in [('queued', 'QUEUED'), ('uncertain', 'UNKNOWN'), ('readonly', 'UNKNOWN')]}
controls = dict(queued=dict(action='cancel', version=3), uncertain=dict(action='reconcile', version=7))
writes = []
channel = dict(group, name='Новости', resource_type='CHANNEL', resource_id='channel',
               facts=dict(group['facts'], expired=True, bot=dict(bot, resource_id='channel', binding_id='old')))
denied = False
calls = []
user = dict(subject_id='subj-tg-123', global_owner=False, admin_status=None, version=0)
links = [dict(kind='GROUP', id='group', name='Группа клуба', project_id='club', project='Клуб', owner=True),
         dict(kind='BOT', id='12345', binding_id='link', resource_id='group', version=2,
              project_id='club', project='Клуб', owner=True)]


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
    if path == '/v2/contracts/CR-10.diagnostics.read.v1':
        body = route.request.post_data_json
        assert body['scope'] == dict(kind='TENANT', tenant_id='club') and not body['input']
        result = dict(status='DIAGNOSTICS_READY', scope=body['scope'],
                      diagnostic_entries=[dict(entry_id='note', recorded_at='2025-01-01T00:00:00Z',
                                               safe_summary='Проверка завершена')])
        return route.fulfill(json=dict(request_id=body['request_id'], result=result))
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
        if key == 'queued':
            controls.pop(key)
            rows[key]['state'] = 'CANCELLED'
            result = dict(operation_id=key, state='CANCELLED', version=4, reason_code='CANCELLED_UNSENT')
        else:
            control['version'] += 1
            result = dict(operation_id=key, state='UNKNOWN', reason_code='RECONCILED_STILL_UNKNOWN')
        return route.fulfill(json=dict(request_id=body['request_id'], result=result))
    if path != '/v2/contracts/FT.platform.admin.v1':
        return route.fulfill(status=403, json={})
    body = route.request.post_data_json
    op = body['operation']
    calls.append(op)
    params = {k:v for k,v in body.items() if k not in ('operation', 'request_id')}
    if op == 'context':
        result = dict(subject_id='reader', global_owner=False, rights=['registry.read', 'audit.read'],
                      spaces=[dict(kind='personal'), dict(kind='platform')])
    elif op == 'list':
        result = dict(owner_id='owner', admins=[])
    elif op == 'overview':
        result = dict(period_days=7, active_users=1, new_users=1, groups=1, channels=1, known_members=1,
                      open_tickets=0, bots=1, active_rules=0, problem_bindings=0, verified_users=1,
                      active_admins=1, suspended_admins=0, revoked_admins=0, active_projects=1,
                      staged_projects=0, resources=2, operations=3)
    elif op == 'audit' and not params:
        result = []
    elif op == 'audit':
        assert params.get('audit_actor') == user['subject_id']
        assert params.get('before', 9) == 9
        result = [dict(seq=8, actor=user['subject_id'], target='subj-tg-456', operation='grant',
                       occurred_at='2026-01-03T17:04:05Z',
                       result=dict(subject_id='subj-tg-456', rights=['registry.read'], status='active', version=1))]
    else:
        if op == 'users':
            q = params.get('q', '123')
            assert q in ('123', '456')
            items = [dict(user, subject_id='subj-tg-'+q)]
            if 'links_offset' in params:
                items[0]['links'] = dict(items=links, offset=0, next_offset=None)
        elif op == 'resource_registry':
            assert params in (dict(resource_id='group', offset=0, resource_type='GROUP'), dict(offset=0))
            items = [group] if 'resource_id' in params else [group, channel]
        elif op == 'bots':
            assert params in (dict(binding_id='link'), dict(offset=0))
            if denied:
                return route.fulfill(status=403, json={})
            items = [dict(bot, observation='OBSERVED_ONLY',
                          history=dict(created_at=1700000000, activated_at=1700000010,
                                       updated_at=1700000020, checked_at=1700000015))] if 'binding_id' in params else [bot]
        elif op == 'projects':
            items = [project]
            if 'team_offset' in params:
                assert params['project_id'] == 'club' and params['owner_subject_id'] == user['subject_id']
                items = [dict(project, team=dict(offset=0, next_offset=None,
                                                 items=[dict(subject_id='staff', role='MODERATOR')]))]
            elif 'q' in params:
                assert params['q'] == 'Клуб' and params['owner_subject_id'] == user['subject_id']
            elif 'project_id' in params:
                assert params['project_id'] == 'club'
            else:
                items.append(dict(project, project_id='second', name='Другой проект'))
        elif op == 'operations':
            key = body.get('operation_id')
            items = list(rows.values())
            if key:
                assert body['project_id'] == 'club'
                items = [dict(rows[key], control=controls.get(key))]
        else:
            assert op in ('resources', 'timeline') and params['project_id'] == 'club'
            items = [group] if op == 'resources' else [rows['queued']]
        result = dict(items=items, total=len(items), limit=params.get('limit',25), offset=0, next_offset=None)
        if op == 'resources':
            result['diagnostics_project'] = 'club'
    return route.fulfill(json=dict(request_id=body['request_id'], result=result))


with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=which('chromium'))
    page = browser.new_page(locale='ru-RU', viewport={'width': 320, 'height': 700})
    page.set_default_timeout(4000)
    page.route('**/*', serve)
    page.context.add_cookies([dict(name='genezis_csrf', value='fixture', url='https://local.invalid')])

    errors = []
    page.on('pageerror', lambda error: errors.append(str(error)))

    def press(label):
        page.get_by_text(label, exact=True).first.click()

    def enter(label):
        page.goto('https://local.invalid/app/')
        page.get_by_text('Админ').first.click()
        press(label)

    def shown(label):
        page.get_by_text(label, exact=False).first.wait_for()

    def click(label):
        page.get_by_role('button', name=label, exact=True).click()

    enter('Проекты')
    shown('Другой проект')
    page.locator('input[name=q]').fill('Клуб')
    page.get_by_label('Владелец проекта (точный идентификатор)').fill(user['subject_id'])
    click('Найти')
    expect(page.get_by_text('Другой проект')).to_have_count(0)
    click('Открыть проект')
    for label in ('Код проекта — club', 'Владелец — subj-tg-123', 'Группа клуба', 'Статус привязки бота — Активен'):
        shown(label)
    click('Открыть владельца')
    owner_card = page.get_by_role('dialog')
    expect(owner_card.get_by_text('Telegram ID · 123')).to_be_visible()
    owner_card.get_by_role('button', name='← Назад', exact=True).click()
    click('Команда проекта')
    shown('staff · Модератор')
    click('Диагностика проекта')
    shown('Проверка завершена')
    click('Журнал')
    shown('Код операции — queued')
    press('Команды на этой странице')
    expect(page.locator('details li').filter(has_text='CR-04.entry.action.v1')).to_be_visible()

    enter('Боты и группы')
    press('Боты')
    click('Открыть карточку бота')
    shown('Сохранённый результат проверки — Только наблюдение')
    shown('История привязки')
    shown('Статус привязки бота — Активен')
    shown('Код бота — 12345')
    expect(page.locator('article time')).to_have_count(4)
    enter('Боты и группы')
    press('Группы и каналы')
    articles = page.locator('article')
    expect(articles.first).to_contain_text('права администратора, приглашение участников')
    expect(articles.last).to_contain_text('Срок проверки истёк')

    enter('Пользователи')
    page.locator('button.at-link').filter(has_text='subj-tg-123').click()
    click('Связанные боты и группы')
    shown('Группа клуба')
    click('Открыть группу')

    def top():
        return page.locator('dialog[open]').last

    def follow(label):
        top().get_by_role('button', name=label, exact=True).click()

    def close():
        count = page.locator('dialog[open]').count()
        follow('← Назад')
        expect(page.locator('dialog[open]')).to_have_count(count-1)

    expect(top().get_by_text('Группа клуба', exact=True)).to_be_visible()
    follow('Открыть карточку бота')
    expect(top().get_by_text('Код бота — 12345')).to_be_visible()
    follow('Открыть проект')
    expect(top().get_by_text('Код проекта — club', exact=True)).to_be_visible()
    follow('Открыть владельца')
    expect(top().get_by_text('Telegram ID · 123')).to_be_visible()
    for _ in range(4):
        close()
    page.get_by_role('button', name='Журнал проекта', exact=True).first.click()
    expect(top().get_by_text('Код операции — queued')).to_be_visible()
    close()
    denied = True
    click('Открыть карточку бота')
    expect(top().get_by_role('alert')).to_be_visible()
    expect(top().get_by_text('Код бота — 12345')).to_have_count(0)
    close()
    click('Действия пользователя в журнале')
    click('Карточка события')
    expect(top().get_by_text('Номер события — 8')).to_be_visible()
    follow('Открыть получателя')
    expect(top().get_by_text('Telegram ID · 456')).to_be_visible()
    close()
    close()
    expect(page.get_by_text('Telegram ID · 123')).to_be_visible()

    denied = False
    enter('Боты и группы')
    press('Операции платформы')
    card = page.get_by_role('dialog')

    def open_card(key):
        page.locator('article').filter(has_text='Код операции — ' + key).get_by_role('button').click()
        expect(card.get_by_text('Карточка операции', exact=True)).to_be_visible()

    def confirm():
        card.get_by_role('button', name='Подтвердить').evaluate('(b) => { b.click(); b.click(); }')

    open_card('readonly')
    expect(card.get_by_text('Сверить результат')).to_have_count(0)
    close()
    open_card('queued')
    click('Отменить операцию')
    assert not writes
    confirm()
    expect(card.get_by_text('Состояние — Отменена')).to_be_visible()
    expect(card.get_by_text('Отменить операцию')).to_have_count(0)
    close()
    expect(page.locator('article').filter(has_text='Код операции — queued')).to_contain_text('Отменена')
    open_card('uncertain')
    click('Сверить результат')
    confirm()
    expect(card.get_by_text('Результат остаётся неизвестным.', exact=False)).to_be_visible()
    assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
    assert writes == [('queued', 3), ('uncertain', 7)]
    assert 'unexpected-effect' not in calls and not errors, (calls, errors)
    browser.close()
    print('PASS R3 ADMIN projects, scoped links, denial, audit, rights and operation controls')
