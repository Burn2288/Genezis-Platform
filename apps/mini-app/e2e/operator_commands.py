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
        def ok(result):
            return r.fulfill(json=dict(result=result, request_id='test', correlation_id='fixture'))

        if 'session.read' in path:
            return ok(dict(subject_id='test', session_id='test', role='member',
                           purpose='STANDARD', version=1, capability_version=1))
        if 'home.context' in path:
            return ok(dict(projects=[]))
        if 'FT.platform.admin' in path:
            return ok(dict(subject_id='test', global_owner=False, rights=[], spaces=[dict(kind='personal')]))
        if 'FT.projects' in path:
            project = dict(project_id='p', community_id='c', name='Проект', state='ACTIVE',
                           version=1, step='commands', resource_id=None, binding_id=None, links_stale=False)
            return ok(dict(version=1, selected_project_id='p', projects=[project]))
        if 'resource.read' in path:
            return ok(dict(items=[dict(resource_id='r'+i, community_id='c', name='Группа '+i,
                                       resource_type='CHANNEL' if i=='3' else 'GROUP', state='VERIFIED')
                                  for i in '1234']))
        if 'binding.list' in path:
            return ok(dict(items=[dict(primary_resource_id='r'+i, project_id='p', bot_id='bot'+i,
                                       binding_id='b'+i, binding_state='STAGED' if i=='4' else 'ACTIVE')
                                  for i in '1234']))
        if path != '/v2/contracts/FT.commands.v1':
            return r.fulfill(status=403, json={})
        headers = r.request.headers
        assert headers['x-csrf-token']=='fixture' and headers['x-contract-version']=='1'
        assert headers['x-contract-manifest']=='2' and r.request.method=='POST'
        q = r.request.post_data_json
        op = q['op']
        calls.append(op)
        group = q['binding_id'][-1]
        target = dict(project_id='p', resource_id='r'+group, binding_id='b'+group)
        rows = history[group]
        expected = dict(**target, op=op)
        if op != 'list':
            expected.update(name='/hello', expected_version=len(rows))
            if op == 'save':
                expected['reply'] = reply
        assert q == expected, q
        if fault == 'conflict':
            return r.fulfill(status=409, json={})
        if op != 'list' and not fault:
            enabled = op=='enable' or (op=='save' and bool(rows) and rows[-1]['enabled'])
            rows.append(dict(name='/hello', version=len(rows)+1, actor='test', op=op, reply=reply,
                             enabled=enabled, operation_id=str(len(rows)), at=1740000000+len(rows)))
        log = [dict(status='SUCCESS', **{k:v for k,v in row.items() if k not in ('reply','enabled')})
               for row in rows]
        if len(rows)>=3:
            for i, status in enumerate(['PENDING','UNKNOWN','SUCCESS']):
                log.append(dict(name='/hello', version=3, revision_id='2', operation_id='send'+str(i),
                                op='reply', at=1740000010+i, status=status,
                                finished_at=None if not i else 1740000020+i,
                                message_id=42 if i==2 and fault!='invalid' else None))
        if fault=='wrong':
            target['resource_id']='other'
        return ok(dict(**target, commands=rows[-1:], history=rows, operations=log))

    history = {'1':[], '2':[]}
    calls = []
    fault = None
    page.context.add_cookies([dict(name='genezis_csrf',value='fixture',url='https://local.invalid')])
    page.route('**/*', serve)
    page.set_viewport_size(dict(width=320, height=740))
    page.goto('https://local.invalid/app/')
    page.get_by_role('button', name='Проекты', exact=True).click()
    page.locator('.ft-project-name').click()
    page.get_by_role('button', name='Открыть проект', exact=True).click()
    select = page.get_by_label('Привязанная группа')
    select.select_option('b1')
    assert select.locator('option').count()==3

    def click(label):
        page.get_by_role('button', name=label, exact=True).click()

    def shown(label):
        page.get_by_text(label, exact=False).first.wait_for()

    reply = 'Привет'
    page.get_by_placeholder('/help').fill('/hello')
    page.locator('textarea').fill(reply)
    click('Сохранить команду')
    shown('Команда сохранена')
    click('Изменить ответ')
    reply = 'Новый ответ'
    page.locator('textarea').fill(reply)
    fault = 'conflict'
    click('Сохранить команду')
    shown('Версия изменилась')
    fault = None
    refresh = 'Обновить команды и историю'
    click(refresh)
    assert page.locator('textarea').input_value()==reply
    click('Сохранить команду')
    click('Включить')
    shown('Доставлено · сообщение №42')
    shown('Ожидаем подтверждения')
    shown('Доставка не подтверждена')
    assert page.locator('details').count()>=3
    assert page.evaluate('document.documentElement.scrollWidth<=innerWidth')
    click('Отключить')
    shown('Команда отключена')
    fault = 'unchanged'
    click('Включить')
    shown('Результат изменения неизвестен')
    assert not page.get_by_text('Команда включена.', exact=True).count()
    for fault in ('invalid','wrong'):
        click(refresh)
        shown('Не удалось проверить команды')
        assert not page.locator('[data-phase]').count()
    fault = None
    select.select_option('b2')
    shown('Команд пока нет')
    assert not page.locator('[data-phase]').count()
    assert not errors and calls==['list','save','save','list','save','enable','disable','enable','list','list','list'], (errors,calls)
    print('PASS FT.commands', calls)
