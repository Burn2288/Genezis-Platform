"""Run after npm run build with Python Playwright and Chromium. All responses are local fixtures."""
import sys
from shutil import which
from playwright.sync_api import sync_playwright
from urllib.parse import urlparse
with sync_playwright() as p:
    b = p.chromium.launch(executable_path=which('chromium'))
    page = b.new_context(locale='ru-RU').new_page()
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
                                       provider_chat_id='-100'+i,is_administrator=True,
                                       resource_type='CHANNEL' if i=='3' else 'GROUP', state='VERIFIED')
                                  for i in '1234']))
        if 'binding.list' in path:
            return ok(dict(items=[dict(primary_resource_id='r'+i, project_id='p', bot_id='bot'+i,
                                       custody_receipt_id='receipt'+i,binding_epoch=1,credential_epoch=1,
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
        if op == 'poll_membership_event':
            assert group=='1' and q==expected
            if '--notice' in sys.argv:
                assert not rows
            else:
                assert rows[-1]['enabled']
            polls.append(outcome)
            if outcome=='wait':
                held.append(r)
                return
            if outcome in ('EXTERNAL_EFFECTS_DISABLED', 'EXTERNAL_EFFECTS_DISABLED_OTHER'):
                return r.fulfill(status=403, json=dict(code=outcome, message='private-server-detail'))
            if outcome=='unsupported':
                return r.fulfill(status=400,json=dict(error='FT_COMMAND_INVALID'))
            if outcome=='expired':
                return r.fulfill(status=401,json={})
            if outcome=='disconnect':
                return r.abort()
            return ok(dict(status=outcome))
        if op != 'list':
            expected.update(name='/hello', expected_version=len(rows))
            if op == 'save':
                expected['reply'] = reply
        assert q == expected, q
        if fault == 'forbidden':
            return r.fulfill(status=403, json={})
        if fault == 'conflict':
            return r.fulfill(status=409, json={})
        if op != 'list' and fault in (None, 'stale-read'):
            enabled = op=='enable' or (op=='save' and bool(rows) and rows[-1]['enabled'])
            rows.append(dict(name='/hello', version=len(rows)+1, actor='test', op=op, reply='' if op=='delete' else reply,
                             enabled=enabled, operation_id=str(len(rows)), at=1740000000+len(rows)))
        if op == 'list' and fault == 'stale-read':
            rows = rows[:-1]
        log = [dict(status='SUCCESS', **{k:v for k,v in row.items() if k not in ('reply','enabled')})
               for row in rows]
        if len(rows)>=3:
            for i, status in enumerate(['PENDING','UNKNOWN','SUCCESS']):
                log.append(dict(name='/hello', version=3, revision_id='2', operation_id='send'+str(i),
                                op='reply', at=1740000010+i, status=status,
                                finished_at=None if not i else 1740000020+i,
                                message_id=42 if i==2 and fault!='invalid' else None))
        if '--history' in sys.argv and len(rows)>=3:
            log.append(dict(name='/hello', version=1, revision_id='0', operation_id='disabled',
                            op='reply', at=1740000001, status='REFUSED_DISABLED',
                            finished_at=1740000001, message_id=42 if fault=='bad-refusal' else None))
        if polls and group=='1':
            for i, value in enumerate(polls):
                if value in ('FT_COMMAND_SENT','FT_COMMAND_UNKNOWN'):
                    sent=value=='FT_COMMAND_SENT'
                    log.append(dict(name='/hello',version=3,revision_id='2',operation_id='observed'+str(i),
                                    op='reply',at=1740000100+i,status='SUCCESS' if sent else 'UNKNOWN',
                                    finished_at=1740000110+i,message_id=100+i if sent else None))
        if fault=='wrong':
            target['resource_id']='other'
        return ok(dict(**target, commands=[v for v in rows[-1:] if v["op"]!="delete"], history=rows, operations=log))

    history = {'1':[], '2':[]}
    calls = []
    polls,held=[],[]
    outcome='NO_PROVIDER_UPDATE'
    start='Начать наблюдение'
    stop='Остановить наблюдение'
    page.clock.install()
    fault = None
    page.context.add_cookies([dict(name='genezis_csrf',value='fixture',url='https://local.invalid')])
    page.route('**/*', serve)
    page.set_viewport_size(dict(width=320, height=740))
    page.add_init_script("""window.Telegram={WebApp:{onEvent(type,fn){if(type==='deactivated') window.minimize=fn;},offEvent(){}}}""")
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

    if '--notice' in sys.argv:
        once = 'Обработать одно обновление'
        for outcome, label in [
            ('NO_PROVIDER_UPDATE', 'Новых событий нет'),
            ('FT_NOTICE_SENT', 'Одна инструкция отправлена'),
            ('FT_NOTICE_UNKNOWN', 'Отправка инструкции не подтверждена'),
        ]:
            click(once)
            shown(label)
        page.clock.fast_forward(11000)
        assert len(polls) == 3 and not errors
        assert page.get_by_role('button', name=once).is_disabled()
        print('PASS one-shot notices with no enabled commands, no automatic retry')
        b.close()
        sys.exit(0)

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
    assert not page.get_by_text(start,exact=True).count()
    click('Включить')
    shown('Доставлено · сообщение №42')
    shown('Ожидаем подтверждения')
    shown('Доставка не подтверждена')
    assert page.locator('details').count()>=3
    assert page.evaluate('document.documentElement.scrollWidth<=innerWidth')
    assert not polls
    if '--history' in sys.argv:
        shown('История обработки команд')
        shown('Отказ · команда отключена')
        shown('Ответ мог дойти')
        phases = page.locator('[data-phase]')
        assert phases.evaluate_all('els => els.map(el => el.dataset.phase)') == [
            'SUCCESS', 'UNKNOWN', 'PENDING', 'REFUSED_DISABLED']
        assert '№' not in phases.last.inner_text()
        select.select_option('b2')
        shown('Для выбранной группы пока нет записей')
        assert phases.count() == 0
        select.select_option('b1')
        shown('Бот не отправлял ответ')
        assert phases.count() == 4
        fault = 'bad-refusal'
        click(refresh)
        shown('Не удалось проверить команды')
        assert not phases.count() and not errors and not polls
        print('PASS command history, isolation, invalid refusal')
        b.close()
        sys.exit(0)
    if '--lifecycle' in sys.argv:
        assert calls == ['list','save','list','save','list','save','list','enable','list'], calls
        click('Изменить ответ')
        reply = 'Изменено после включения'
        page.locator('textarea').fill(reply)
        click('Сохранить команду')
        shown('Команда сохранена')
        assert page.get_by_role('button', name='Отключить', exact=True).count()
        click('Отключить')
        shown('Команда отключена')
        click('Удалить команду')
        click('Отмена')
        assert calls[-4:] == ['save','list','disable','list']
        click('Удалить команду')
        fault = 'forbidden'
        click('Подтвердить удаление')
        shown('Нет доступа')
        assert len(history['1']) == 5 and not page.locator('details').count()
        fault = None
        click(refresh)
        click('Удалить команду')
        click('Подтвердить удаление')
        shown('Команда удалена')
        assert calls[-2:] == ['delete','list']
        select.select_option('b2')
        shown('Команд пока нет')
        assert not page.locator('details').count()
        select.select_option('b1')
        shown('/hello · v6 · Удаление')
        assert not page.get_by_role('button', name='Включить', exact=True).count()
        page.get_by_placeholder('/help').fill('/hello')
        page.locator('textarea').fill(reply)
        click('Сохранить команду')
        shown('Команда сохранена')
        assert history['1'][-1]['version'] == 7 and not history['1'][-1]['enabled']
        fault = 'stale-read'
        click('Включить')
        shown('Результат изменения неизвестен')
        assert calls[-2:] == ['enable','list'] and not polls and not errors
        print('PASS lifecycle', calls)
        b.close()
        sys.exit(0)
    baseline=calls[:]
    page.locator('textarea').fill('Черновик')
    def begin():
        with page.expect_request(lambda r: 'FT.commands' in r.url and r.post_data_json['op']=='poll_membership_event'):
            click(start)
    begin()
    page.wait_for_timeout(100)
    assert page.get_by_role('button',name='Отключить',exact=True).is_disabled()
    page.clock.fast_forward(4000)
    assert len(polls)==1
    outcome='FT_COMMAND_SENT'
    page.clock.fast_forward(1500)
    shown('Доставлено · сообщение №101')
    assert page.locator('textarea').input_value()=='Черновик'
    outcome='FT_COMMAND_UNKNOWN'
    page.clock.fast_forward(5100)
    shown('Наблюдение остановлено')
    page.locator('[data-phase=UNKNOWN]').nth(1).wait_for()
    page.clock.fast_forward(15000)
    assert len(polls)==3
    assert page.get_by_role('button',name=start).is_disabled()
    click(refresh)
    outcome='wait'
    begin()
    page.clock.fast_forward(10000)
    assert len(polls)==4
    other = page.context.new_page()
    other.set_default_timeout(4000)
    other.route('**/*', serve)
    other.goto('https://local.invalid/app/')
    other.get_by_role('button',name='Проекты',exact=True).click()
    other.locator('.ft-project-name').click()
    other.get_by_role('button',name='Открыть проект',exact=True).click()
    other.get_by_label('Привязанная группа').select_option('b1')
    other.get_by_role('button',name=start).click()
    other.get_by_text('Этот бот уже проверяется.',exact=False).wait_for()
    other.close()
    assert len(polls)==4
    click(stop)
    held.pop().fulfill(json=dict(result=dict(status='FT_COMMAND_SENT'),correlation_id='fixture'))
    shown('Результат проверки неизвестен')
    click(refresh)
    outcome='NO_PROVIDER_UPDATE'
    begin()
    page.wait_for_timeout(100)
    page.evaluate("Object.defineProperty(document,'hidden',{configurable:true,value:true});document.dispatchEvent(new Event('visibilitychange'))")
    page.clock.fast_forward(20000)
    assert len(polls)==5
    page.evaluate("delete document.hidden")
    begin()
    page.wait_for_timeout(100)
    select.select_option('b2')
    shown('Команд пока нет')
    page.clock.fast_forward(15000)
    assert len(polls)==6
    select.select_option('b1')
    shown('Доставлено · сообщение №42')
    outcome='disconnect'
    begin()
    shown('Результат проверки неизвестен')
    page.clock.fast_forward(20000)
    assert len(polls)==7 and page.locator('[data-phase=UNKNOWN]').count()==2
    click(refresh)
    outcome='NO_PROVIDER_UPDATE'
    begin()
    page.wait_for_timeout(100)
    page.evaluate('window.minimize()')
    page.clock.fast_forward(20000)
    assert len(polls)==8
    begin()
    page.wait_for_timeout(100)
    click('← Все проекты')
    page.clock.fast_forward(20000)
    assert len(polls)==9
    page.locator('.ft-project-name').click()
    click('Открыть проект')
    select.select_option('b1')
    outcome='expired'
    begin()
    shown('Войти снова')
    page.clock.fast_forward(20000)
    assert len(polls)==10
    click('Войти снова')
    page.locator('.ft-project-name').click()
    click('Открыть проект')
    select.select_option('b1')
    shown('Доставлено · сообщение №42')
    assert len(polls)==10
    click(refresh)
    outcome='unsupported'
    begin()
    shown('Обновляется только журнал')
    before=len(calls)
    with page.expect_response(lambda r: 'FT.commands' in r.url):
        page.clock.fast_forward(15100)
    assert calls[before:]==['list'] and len(polls)==11
    click(stop)
    disabled = 'На стенде отправка в Telegram выключена. Журнал доступен.'
    denied = 'Доступ не подтверждён. Откройте проект заново.'
    for outcome, expected, excluded in [
        ('EXTERNAL_EFFECTS_DISABLED', disabled, denied),
        ('EXTERNAL_EFFECTS_DISABLED_OTHER', denied, disabled),
    ]:
        click(refresh)
        begin()
        shown(expected)
        before = len(calls)
        page.clock.fast_forward(30000)
        assert len(calls) == before and polls[-1] == outcome
        assert not page.get_by_text(stop, exact=True).count()
        body = page.locator('body').inner_text()
        assert excluded not in body and 'private-server-detail' not in body and outcome not in body
        assert page.get_by_role('button', name=refresh, exact=True).is_enabled()
        assert page.locator('[data-phase=UNKNOWN]').count() == 2
    assert set(calls[len(baseline):])=={'list','poll_membership_event'}
    after_watch=len(calls)
    click(refresh)
    shown('Доставлено · сообщение №42')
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
    assert not errors and baseline+calls[after_watch:]==['list','save','list','save','list','save','list','enable','list','list','disable','list','enable','list','list','list'], (errors,calls)
    print('PASS FT.commands', calls)
