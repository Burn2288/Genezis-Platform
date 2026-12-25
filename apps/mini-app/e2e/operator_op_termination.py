"""Platform OP termination. Run after npm run build. No external requests."""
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
cases = [dict(case_id='c1', tenant_id='club', ticket_id='t1', target_resource_id='group',
              requester_id='reader', reason='Проверка', state='OPEN', version=2, duration_seconds=300)]
grant = dict(case_id='c1', tenant_id='club', requester_id='reader', actions=['diagnostics.read'],
             version=3, duration_seconds=300, approved_at='2023-11-14T22:10:00Z',
             expires_at='2023-11-14T22:15:00Z', state='ACTIVE', can_revoke=True)
grants = [dict(grant, jit_id='j1'), dict(grant, jit_id='j2', requester_id='other'),
          dict(grant, jit_id='j3', state='EXPIRED', expires_at='2023-11-14T22:10:00Z', can_revoke=False)]
writes = []
readonly = True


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
        assert path.endswith('CR-14.op.jit.revoke.v1') and not readonly
        assert body['scope']['tenant_id'] == 'club' and body['idempotency_key']
        assert body['expected_version'] == 3
        close = bool(writes)
        target = grants[len(writes)]
        assert body['input'] == dict(jit_id=target['jit_id'], expected_version=3,
                                     close_case=close, reason='POLICY_CHANGED')
        writes.append(body['input'])
        target.update(version=4, state='REVOKED', can_revoke=False, revoked_at='2023-11-14T22:13:20Z')
        closed = dict(cases.pop(), state='CLOSED', closed_at='2023-11-14T22:13:20Z') if close else None
        result = dict(jit_grant=target, case_closed=close, case=closed, state_version=9)
    elif path == '/v2/contracts/FT.platform.admin.v1':
        op = body['operation']
        calls.append(op)
        if op == 'op_workspace':
            assert body['resource_id'] == 'group'
            if denied:
                return route.fulfill(status=403, json={})
            result = dict(subject='reader', project='club', resource='group', version=7, server_secs=1700000000, can_request=not readonly,
                          can_review=not readonly, tickets=[], cases=cases, grants=grants if cases else [])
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
    revoke = page.get_by_role('button', name='Отозвать доступ', exact=True)
    close = page.get_by_role('button', name='Отозвать и закрыть случай', exact=True)
    expect(page.get_by_text('Осталось около')).to_have_count(2)
    expect(page.get_by_text('Срок истёк')).to_be_visible()
    expect(revoke).to_have_count(0)
    expect(close).to_have_count(0)
    readonly = False
    click('Обновить случаи OP')
    expect(revoke).to_have_count(2)
    expect(close).to_have_count(0)
    revoke.first.click()
    click('Отмена')
    assert not writes
    revoke.first.click()
    page.get_by_label('Причина отзыва').select_option('POLICY_CHANGED')
    click('Подтвердить отзыв')
    expect(page.get_by_text('Доступ отозван · j1')).to_be_visible()
    expect(close).to_have_count(1)
    close.click()
    page.get_by_label('Причина отзыва').select_option('POLICY_CHANGED')
    click('Подтвердить закрытие')
    expect(page.get_by_text('Доступ отозван, случай закрыт · c1')).to_be_visible()
    expect(page.get_by_text('Нет открытых случаев')).to_be_visible()
    assert len(writes) == 2
    browser.close()
    print('PASS server expiry, read-only, cancel, sibling guard, revoke and close')
