"""Platform OP workspace. Run after npm run build. No external requests."""
from shutil import which
from urllib.parse import urlparse
from playwright.sync_api import expect, sync_playwright


project = dict(project_id='club', name='Клуб', status='ACTIVE', version=4,
               created_at=1700000000, activated_at=1700000300, owner_subject_id='founder')
bot = dict(project_id='club', resource_id='group', binding_id='link', bot_id='12345',
           status='ACTIVE', version=2)
group = dict(project_id='club', project_name='Клуб', name='Группа клуба',
             resource_id='group', resource_type='GROUP', state='ACTIVE', created_at=1700000350,
             facts=dict(binding='ACTIVE', observed_at=1700000350, bot=bot,
                        rights=dict(admin=True, invite=True, restrict=False, delete=False, post=False)))
channel = dict(group, name='Новости', resource_type='CHANNEL', resource_id='channel',
               facts=dict(group['facts'], expired=True))
denied = False
calls = []
cases, grants, writes = [], [], []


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
    body = route.request.post_data_json
    if path.startswith('/v2/contracts/CR-14.op.'):
        cmd = path.split('/')[-1]
        writes.append(cmd)
        assert body['scope']['tenant_id'] == 'club' and body['idempotency_key']
        data = body['input']
        if cmd == 'CR-14.op.case.open.v1':
            assert body['expected_version'] == 7
            assert data == dict(ticket_id='t1', reason='Проверка', target_resource_id='group', duration_seconds=300)
            cases.append(dict(data, tenant_id='club', requester_id='reader', state='OPEN', version=2, case_id='c1'))
            result = dict(op_case=cases[0])
        elif cmd == 'CR-14.op.jit.request.v1':
            assert body['expected_version'] == 2
            assert data == dict(case_id='c1', expected_case_version=2, actions=['diagnostics.read'], duration_seconds=300)
            grants.append(dict(data, jit_id='j1', tenant_id='club', requester_id='reader', state='PENDING', version=1))
            result = dict(jit_grant=grants[0])
        else:
            assert cmd == 'CR-14.op.jit.decide.v1'
            assert body['expected_version'] == 3
            assert data == dict(jit_id='j2', decision='DENY', expected_version=3)
            grants[1].update(state='DENIED', approver_id='reader', version=4)
            result = dict(jit_grant=grants[1])
    elif path == '/v2/contracts/FT.platform.admin.v1':
        op = body['operation']
        calls.append(op)
        if op == 'op_workspace':
            assert body['resource_id'] == 'group'
            if denied:
                return route.fulfill(status=403, json={})
            result = dict(subject='reader', project='club', resource='group', version=7, can_request=True,
                          can_review=True, tickets=['t1'], cases=cases, grants=grants)
        else:
            result = {
                'context': dict(subject_id='reader', global_owner=False, rights=['registry.read'],
                                spaces=[dict(kind='personal'),dict(kind='platform')]),
                'list': dict(owner_id='owner', admins=[]),
                'resource_registry': dict(items=[group], total=1, limit=25, offset=0, next_offset=None),
            }[op]
    else:
        return route.fulfill(status=403, json={})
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

    click('Группы и каналы')
    click('Диагностические случаи OP')
    page.get_by_label('Обращение проекта').select_option('t1')
    page.get_by_label('Причина диагностики').fill('Проверка')
    assert not writes
    click('Открыть случай')
    page.get_by_role('button', name='Запросить временный доступ').click()
    expect(page.get_by_text('Решение принимает другой сотрудник')).to_be_visible()
    expect(page.get_by_role('button', name='Одобрить')).to_have_count(0)
    grants.append(dict(grants[0], jit_id='j2', requester_id='other', version=3))
    grants.append(dict(grants[1], jit_id='j3', actions=['other.action']))
    click('Обновить случаи OP')
    click('Одобрить')
    click('Отмена')
    click('Отклонить')
    assert len(writes) == 2
    click('Подтвердить отказ')
    expect(page.get_by_text('j2 · other · DENIED')).to_be_visible()
    denied = True
    click('Обновить случаи OP')
    expect(page.get_by_role('alert').filter(has_text='Доступ OP не подтверждён')).to_be_visible()
    expect(page.get_by_label('Причина диагностики')).to_have_count(0)
    expect(page.get_by_role('button', name='Открыть случай')).to_have_count(0)
    expect(page.get_by_role('button', name='Одобрить')).to_have_count(0)
    expect(page.get_by_text('j2 · other · DENIED')).to_have_count(0)
    assert len(writes) == 3
    browser.close()
    print('PASS case, scoped JIT, self-review blocked, independent denial, revoked read')
