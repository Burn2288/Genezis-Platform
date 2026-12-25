"""Run after npm run build with Python Playwright and Chromium. All responses are local fixtures."""
from time import time
from pathlib import Path
from os import getenv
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
        q = r.request.post_data_json
        if 'FT.projects' in path:
            assert r.request.headers['x-csrf-token'] == 'primary'
            op = q['op']
            if op != 'list':
                assert q == dict(op=op, project_id='p', expected_version=ws['version'])
                if op == 'activate':
                    attempts.append(op)
                    if fault in (403,409):
                        return r.fulfill(status=fault,json={})
                    if fault:
                        bad = {**project, 'state':'ACTIVE'}
                        bad.update(fault)
                        return ok(dict(selected_project_id='p',version=ws['version']+1, projects=[bad]))
                    if project['state']=='STAGED':
                        ws['version'] += 1
                        project.update(state='ACTIVE',step='resource',version=2)
                else:
                    assert op == 'switch'
                    ws['version'] += 1
            if op == 'activate':
                return r.fulfill(headers={'set-cookie':'project=separate; HttpOnly; Secure; Path=/'},
                                 json=dict(result=dict(**ws,project_id='p',activation_operation_id='op'), correlation_id='fixture'))
            return ok(ws)
        if not any(marker in path for marker in ('CR-01.', 'CR-14.')):
            return r.fulfill(status=403,json={})
        assert not fault and q['scope']==dict(kind='TENANT', tenant_id='p')
        assert 'project=separate' in r.request.all_headers()['cookie']
        if 'resource.read' in path:
            return ok(dict(items=groups))
        if 'custody.status' in path:
            return ok(dict(receipts=receipts))
        if 'binding.list' in path:
            return ok(dict(items=bindings))
        mutations.append(path)
        assert r.request.headers['x-csrf-token']=='primary'
        if 'assurance.establish' in path:
            data = q['input']
            if data['op']=='confirm':
                pending.update(command=data['command_id'],request=data['request'])
                return ok(dict(expires_at=int(time())+300,next_action='PROVE',challenge_id='check',intent_id='intent'))
            assert data['op']=='prove' and pending['request']==data['request']
            return ok(dict(expires_at=int(time())+300,next_action='APPROVE',approval_status='PENDING',approval_id='approval',
                           reference_id='proof',proof_id='proof'))
        assert path.endswith(pending['command'])
        assert q.pop('security_references')==dict(proof_id='proof',approval_ids=['approval'])
        assert q==pending['request']
        writes.append(pending.pop('command'))
        pending.clear()
        if 'resource.register' in path:
            assert q['input']==dict(name='Клуб',resource_type='GROUP',community_id='c')
            groups.append(dict(resource_id='g',community_id='c',name='Клуб',resource_type='GROUP',
                               role='PRIMARY',version=1,state='STAGED'))
            result=groups[0]
        elif 'custody.intake' in path:
            assert set(q['input'])=={'token','resource_id','purpose'}
            result=dict(custody_receipt_id='receipt',bot_id='bot',receipt_version=1,state='STORED',receipt_usable=True)
            receipts.append(dict(**result,receipt_state='STORED',resource_id='g',purpose='STAGE'))
        elif 'binding.stage' in path:
            result=dict(binding_id='b',resource_id='g',bot_id='bot',state='STAGED',version=1,custody_receipt_id='receipt')
            bindings.append(dict(**result,project_id='p',primary_resource_id='g',binding_state='STAGED'))
        elif 'control.verify' in path:
            groups[0].update(version=2,state='VERIFIED',evidence_id='verified')
            result=groups[0]
        else:
            assert 'binding.activate' in path and q['input']['verification_id']=='verified'
            bindings[0].update(binding_state='ACTIVE',version=2)
            result=dict(binding_id='b',intent='BINDING',state='ACTIVE',version=2)
        return r.fulfill(json=dict(request_id=q['request_id'],result=result))

    project=dict(project_id='p',community_id='c',state='STAGED',name='Книжный клуб',version=1,
                 step='project',resource_id=None,binding_id=None,links_stale=False)
    ws=dict(version=12,projects=[project],selected_project_id='p')
    mutations = []
    attempts, groups, receipts, bindings, writes, pending = [], [], [], [], [], {}
    page.context.add_cookies([dict(name='genezis_csrf',value='primary',url='https://local.invalid')])
    page.route('**/*',serve)
    page.set_viewport_size(dict(width=320,height=740))
    page.goto('https://local.invalid/app/')

    def click(name):
        page.get_by_role('button',name=name,exact=True).click()

    def reopen(unavailable):
        if unavailable:
            project['connection_assurance_unavailable'] = True
        else:
            project.pop('connection_assurance_unavailable', None)
        click('← Все проекты')
        page.locator('.ft-project-name').click()
        click('Открыть проект')

    hint = page.get_by_text('попросите администратора платформы', exact=False)
    def check_mobile(screen):
        for width, height in [(320, 740), (390, 844)]:
            page.set_viewport_size(dict(width=width, height=height))
            for theme in ('dark', 'light'):
                page.emulate_media(color_scheme=theme)
                assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
                if screen == '08-confirmation':
                    previous = page.get_by_role('button', name='Предыдущий шаг')
                    following = page.get_by_role('button', name='Следующий шаг · Бот')
                    assert hint.bounding_box()['y'] < following.bounding_box()['y']
                    assert previous.bounding_box()['height'] >= 48
                    background = 'el => getComputedStyle(el).backgroundColor'
                    assert previous.evaluate(background) != following.evaluate(background)
                    previous.scroll_into_view_if_needed()
            if output := getenv('FT_SCREENSHOTS'):
                page.screenshot(path=Path(output) / f'{screen}-{width}.png', animations='disabled')
        page.set_viewport_size(dict(width=320, height=740))

    def blocked():
        before = mutations.copy()
        reopen(True)
        hint.wait_for()
        page.get_by_text('Активен · Шаг 2 из 4 · Группа').wait_for()
        if not groups:
            check_mobile('08-confirmation')
        assert not page.locator('input[name=token]').count()
        assert not page.get_by_role('button', name='Запросить подтверждение').count()
        assert not page.get_by_text('Группа подключена.', exact=False).count()
        assert mutations == before
        reopen(False)

    click('Проекты')
    for fault in (403,409,dict(state='STAGED'),dict(project_id='other'),dict(community_id='other'),None):
        page.locator('.ft-project-name').click()
        page.get_by_text('Проект ещё не активирован.', exact=False).wait_for()
        assert not hint.count() and not page.get_by_label('Название группы').count()
        click('Активировать проект')
        if fault:
            click('Проверить список')
    page.get_by_label('Название группы').wait_for()
    blocked()
    page.get_by_label('Название группы').fill('Клуб')
    for i, action in enumerate(['Зарегистрировать группу','Передать токен бота','Подготовить привязку',
                                'Проверить права бота','Активировать привязку']):
        page.get_by_role('heading',name=action,exact=True).wait_for()
        if i==1:
            blocked()
            page.get_by_label('Токен бота Telegram').fill('local-only-marker')
        if i==3:
            page.locator('input[pattern]').fill('-10011')
        click('Запросить подтверждение')
        page.get_by_label('Идентификатор фактора').fill('test')
        page.get_by_label('Код подтверждения').fill('local-only-marker')
        click('Подтвердить действие')
        click(action)
    page.get_by_text('Группа подключена.',exact=False).wait_for()
    assert len(attempts)==10 and len(writes)==5 and not errors, errors
    reopen(True)
    page.get_by_text('Группа подключена.',exact=False).wait_for()
    assert not hint.count() and not page.locator('input[name=token]').count()
    assert len(mutations)==15 and not errors, errors
    assert page.evaluate('document.documentElement.scrollWidth<=innerWidth')
    assert 'local-only-marker' not in page.evaluate('JSON.stringify([localStorage,sessionStorage])')
    for key, name in [('theatre', 'Театр'), ('photo', 'Фотостудия')]:
        ws['projects'].append(dict(project_id=key, community_id=key, state='STAGED', name=name,
                                   version=1, step='project', resource_id=None, binding_id=None, links_stale=False))
    click('Главная')
    page.get_by_text('Настройте группы и ботов Telegram для своих проектов.').wait_for()
    page.get_by_text('Фотостудия', exact=False).wait_for()
    check_mobile('01-home')
    assert not errors, errors
    print('PASS activation, reopen, project scope, assurance, CR-01', writes)
