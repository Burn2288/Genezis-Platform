"""Run after npm run build with Python Playwright and Chromium. All responses are local fixtures."""
from time import time
from re import fullmatch
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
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
            projects = [dict(project_id='p', community_id='c', name='Книжный клуб', version=2,
                             state='ACTIVE', presentation_role='OWNER', default_locale='ru')] if device_mode else []
            return ok(dict(subject_id='test', projects=projects, active_project_id='p' if projects else None,
                           active_community_id='c' if projects else None))
        if 'home.read' in path:
            return ok(dict(community_id='c', name='Книжный клуб', description='', rules_version=None,
                           publication_state='UNCONFIGURED', rules=None, actions=[], permitted_actions=[],
                           onboarding=dict(state='NOT_STARTED', submission_id=None),
                           grant=dict(state='NONE', version=None), observation='UNKNOWN', observed_at=None))
        if 'FT.platform.admin' in path:
            return ok(dict(subject_id='test', global_owner=False, rights=[], spaces=[dict(kind='personal')]))
        q = r.request.post_data_json
        if 'FT.projects' in path:
            assert r.request.headers['x-csrf-token'] == 'primary'
            op = q['op']
            navigation.append(op)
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
                    ws['selected_project_id'] = 'p'
                    ws['version'] += 1
            if op == 'activate':
                return r.fulfill(headers={'set-cookie':'project=separate; HttpOnly; Secure; Path=/'},
                                 json=dict(result=dict(**ws,project_id='p',activation_operation_id='op'), correlation_id='fixture'))
            return ok(ws)
        if path == '/v2/contracts/FT.connection.v1':
            assert device_mode and r.request.method == 'POST'
            assert r.request.headers['x-csrf-token'] == 'primary'
            assert 'project=separate' in r.request.all_headers()['cookie']
            assert fullmatch('[0-9a-f]{64}', q['public_key'])
            assert q['request']['scope'] == dict(kind='TENANT', tenant_id='p')
            expected = groups[0]['version'] if 'control.verify' in q['command_id'] else 1
            assert q['request']['expected_version'] == (9 if 'resource.register' in q['command_id'] else expected)
            assert 'security_references' not in q['request']
            fields = {'op', 'command_id', 'request', 'public_key'}
            operations.append(q['op'])
            if q['op'] == 'confirm':
                assert set(q) == fields
                if registered and registered[0] != q['public_key']:
                    return r.fulfill(status=403, json={})
                pending.update(command=q['command_id'], request=q['request'],
                               challenge='fixture-' + str(len(operations)), public=q['public_key'])
                return ok(dict(challenge_id=pending['challenge'], expires_at=int(time())+challenge_seconds,
                               enrolling=not registered))
            assert q['op'] == 'prove' and set(q) == fields | {'challenge_id', 'signature'}
            assert pending['command'] == q['command_id'] and pending['request'] == q['request']
            assert pending['challenge'] == q['challenge_id'] and pending['public'] == q['public_key']
            assert fullmatch('[0-9a-f]{128}', q['signature'])
            verifier = Ed25519PublicKey.from_public_bytes(bytes.fromhex(q['public_key']))
            verifier.verify(bytes.fromhex(q['signature']),
                            ('GENEZIS-FT-CONNECTION-V1\n' + q['challenge_id']).encode('utf-8'))
            if not registered:
                registered.append(q['public_key'])
            pending['proof'] = 'proof-' + pending['challenge']
            return ok(dict(proof_id=pending['proof'], expires_at=int(time())+60))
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
            assert not device_mode
            data = q['input']
            if data['op']=='confirm':
                pending.update(command=data['command_id'],request=data['request'])
                return ok(dict(expires_at=int(time())+300,next_action='PROVE',challenge_id='check',intent_id='intent'))
            assert data['op']=='prove' and pending['request']==data['request']
            return ok(dict(expires_at=int(time())+300,next_action='APPROVE',approval_status='PENDING',approval_id='approval',
                           reference_id='proof',proof_id='proof'))
        assert path.endswith(pending['command'])
        if device_mode:
            assert q.pop('security_references') == dict(proof_id=pending.pop('proof'))
            operations.append('execute')
            if reject:
                assert q == pending['request']
                pending.clear()
                if reject == 'unknown':
                    return r.abort('failed')
                return r.fulfill(status=403, json={})
        else:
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
            if device_mode:
                result['expires_at'] = int(time()) + 90
            receipts.append(dict(**result,receipt_state='STORED',resource_id='g',purpose='STAGE'))
        elif 'binding.stage' in path:
            result=dict(binding_id='b',resource_id='g',bot_id='bot',state='STAGED',version=1,custody_receipt_id='receipt')
            bindings.append(dict(**result,project_id='p',primary_resource_id='g',binding_state='STAGED'))
        elif 'control.verify' in path:
            assert q['input']['provider_chat_id'] == ('-1001234567890' if device_mode else '-10011')
            if device_mode:
                # The first signed observation confirms admin status only.
                invite = groups[0]['version'] > 1
                groups[0].update(is_administrator=True, can_invite_users=invite,
                                 bot_rights=dict(is_administrator=True, can_invite_users=invite))
            groups[0].update(version=groups[0]['version'] + 1,state='VERIFIED',evidence_id='verified')
            result=groups[0]
        else:
            assert 'binding.activate' in path and q['input']['verification_id']=='verified'
            bindings[0].update(binding_state='ACTIVE',version=2,external_state='OBSERVED_ONLY',
                               checked_at='2026-01-02T12:15:00Z')
            result=dict(binding_id='b',intent='BINDING',state='ACTIVE',version=2)
        return r.fulfill(json=dict(request_id=q['request_id'],result=result))

    project=dict(project_id='p',community_id='c',state='STAGED',name='Книжный клуб',version=1,
                 step='project',resource_id=None,binding_id=None,links_stale=False)
    ws=dict(version=12,projects=[project],selected_project_id='p')
    device_mode = reject = False
    challenge_seconds = 90
    registered, operations = [], []
    navigation, mutations = [], []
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
    device_mode = reject = True
    project.update(connection_assurance='DEVICE_ED25519_V1', authority_version=9)
    groups.clear()
    bindings.clear()
    receipts.clear()
    project.pop('connection_assurance_unavailable', None)
    project['step'] = 'commands'  # A saved step cannot bypass missing server facts.
    ws['selected_project_id'] = None
    click('Главная')
    page.locator('.ft-project-name').click()
    group_name = page.get_by_label('Название группы')
    group_name.wait_for()
    assert navigation[-2:] == ['switch', 'activate'] and not operations

    def guided_layout():
        assert not page.locator('progress').count()
        for label in ('Открыть проект', 'Следующий шаг', 'Предыдущий шаг'):
            assert not page.get_by_role('button', name=label).count()
        for width, height in [(320, 740), (390, 844), (1366, 900)]:
            page.set_viewport_size(dict(width=width, height=height))
            assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
            assert page.locator('.ft-command button').evaluate_all('''buttons => {
                const primary = getComputedStyle(document.querySelector('.atlas')).getPropertyValue('--accent-primary');
                const probe = document.createElement('span');
                probe.style.color = primary;
                document.body.append(probe);
                const color = getComputedStyle(probe).color;
                probe.remove();
                return buttons.filter(b => getComputedStyle(b).backgroundColor === color).length === 1;
            }''')
        page.set_viewport_size(dict(width=320, height=740))

    guided_layout()
    group_name.fill('Клуб')
    click('← Все проекты')
    page.locator('.ft-project-name').click()
    assert group_name.input_value() == 'Клуб'
    assert navigation[-2:] == ['activate', 'activate'] and not operations
    # The local device can be saved before the user approves a first command.
    # Expiring that request must neither enrol on the server nor auto-submit.
    challenge_seconds = 4
    click('Запросить подтверждение')
    click('Привязать устройство')
    confirm = 'Подтвердить: '
    register = 'Зарегистрировать группу'
    page.get_by_role('button', name=confirm + register).wait_for()
    assert operations == ['confirm'] and not registered
    first_public = pending['public']
    first_challenge = pending['challenge']
    page.get_by_text('Время подтверждения истекло.', exact=False).wait_for(timeout=8000)
    assert not page.get_by_role('button', name=confirm + register).count()
    assert operations == ['confirm'] and not registered and not groups
    challenge_seconds = 90
    click('Обновить подключения')
    group_name.wait_for()
    assert group_name.input_value() == 'Клуб'
    click('Запросить подтверждение')
    page.get_by_role('button', name='Привязать устройство').wait_for()
    assert pending['public'] == first_public and pending['challenge'] != first_challenge
    assert operations == ['confirm', 'confirm'] and not registered and not groups
    click('Привязать устройство')
    page.get_by_role('button', name=confirm + register).wait_for()
    assert operations == ['confirm', 'confirm'] and not registered and not groups
    click(confirm + register)
    page.get_by_text('Операция отклонена.', exact=False).wait_for()
    assert operations == ['confirm', 'confirm', 'prove', 'execute'] and not groups
    assert not page.get_by_role('button', name=confirm + register).count()
    assert page.evaluate("""async () => {
        const db = await new Promise(resolve => {
            const req = indexedDB.open('genezis.ft.connection.v1');
            req.onsuccess = () => resolve(req.result);
        });
        const read = db.transaction('devices').objectStore('devices').getAll();
        const rows = await new Promise(resolve => read.onsuccess = () => resolve(read.result));
        db.close();
        return rows.length === 1 && rows[0].privateKey.extractable === false;
    }""")
    original = registered[0]
    registered[0] = 'other-device'
    click('Обновить подключения')
    page.get_by_label('Название группы').fill('Клуб')
    click('Запросить подтверждение')
    page.get_by_text('Ключ не заменён.', exact=False).wait_for()
    assert operations == ['confirm', 'confirm', 'prove', 'execute', 'confirm']
    registered[0] = original
    operations.clear()
    reject = 'unknown'
    click('Обновить подключения')
    page.get_by_label('Название группы').fill('Клуб')
    click('Запросить подтверждение')
    click(confirm + register)
    page.get_by_text('Результат операции не подтверждён.', exact=False).wait_for()
    assert operations == ['confirm', 'prove', 'execute'] and not groups
    reject = False
    click('Обновить подключения')
    for i, action in enumerate([register, 'Передать токен бота', 'Подготовить привязку',
                                'Проверить права бота', 'Активировать привязку']):
        page.get_by_role('heading', name=action, exact=True).wait_for()
        guided_layout()
        if i == 0:
            page.get_by_label('Название группы').fill('Клуб')
        if i == 1:
            groups[0]['role'] = 'SECONDARY'
            click('Обновить подключения')
            page.get_by_text('Выберите основную группу проекта.').wait_for()
            groups[0]['role'] = 'PRIMARY'
            click('Обновить подключения')
            token = page.get_by_label('Токен бота Telegram')
            token.wait_for()
            assert token.get_attribute('type') == 'password'
            hint_text = token.evaluate('(input) => document.getElementById(input.getAttribute("aria-describedby")).innerText')
            assert '/newbot' in hint_text and '@BotFather' in hint_text and 'Не отправляйте токен в чат' in hint_text
            link = page.get_by_role('link', name='Открыть @BotFather')
            assert link.get_attribute('href') == 'https://t.me/BotFather'
            assert link.get_attribute('rel') == 'noopener noreferrer'
            token.fill('local-only-marker')
            assert link.get_attribute('href') == 'https://t.me/BotFather'
        if i == 2:
            receipts[0]['expires_at'] = int(time()) - 5
            click('Обновить подключения')
            page.get_by_label('Токен бота Telegram').wait_for()
            receipts[0]['expires_at'] = int(time()) + 90
            click('Обновить подключения')
            page.get_by_role('heading', name=action, exact=True).wait_for()
        if i == 3:
            card = page.get_by_test_id('connected-bot')
            assert card.get_by_test_id('bot-binding-state').inner_text() == 'Ожидает активации'
            rights = page.get_by_test_id('bot-permissions')
            assert 'Добавить администратора' in rights.inner_text()
            assert 'Пока не проверено' in rights.inner_text() and not rights.locator('li').count()
            field = page.get_by_label('ID чата Telegram или ссылка на сообщение')
            field.fill('https://t.me/c/42/11')
            assert field.input_value() == '-1000000000042'
            for invalid in ('https://t.me/+invite', 'https://other.invalid/c/42/11',
                            'https://t.me/c/997852516353/1', 'https://t.me/c/42/11?comment=12'):
                field.fill(invalid)
                assert not field.input_value() and field.get_attribute('aria-invalid') == 'true'
                assert not field.evaluate('(el) => el.validity.valid')
            field.fill('https://t.me/c/1234567890/7/11')
            assert field.input_value() == '-1001234567890'
            assert field.get_attribute('aria-invalid') == 'false'
            click('Запросить подтверждение')
            assert len(operations) == 3 * (i + 1)
            page.get_by_role('checkbox').check()
        if i == 4:
            for right in ('can_invite_users', 'is_administrator'):
                groups[0][right] = False
                click('Обновить подключения')
                page.get_by_role('heading', name='Проверить права бота').wait_for()
                missing = 'Приглашение участников' if right == 'can_invite_users' else 'Администратор группы'
                assert rights.locator('li').all_inner_texts() == [missing]
                groups[0][right] = True
                click('Обновить подключения')
                page.get_by_role('heading', name=action, exact=True).wait_for()
        click('Запросить подтверждение')
        page.get_by_role('button', name=confirm + action).wait_for()
        if i == 1:
            assert not page.locator('input[name="token"]').count()
            assert 'local-only-marker' not in page.evaluate('JSON.stringify([localStorage,sessionStorage])')
        guided_layout()
        assert operations == ['confirm', 'prove', 'execute'] * (i + 1 + int(i == 4)) + ['confirm']
        assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
        assert 'local-only-marker' not in page.locator('body').inner_text()
        click(confirm + action)
        if i == 3:
            retry = page.get_by_role('button', name='Проверить права ещё раз')
            retry.wait_for()
            assert rights.locator('li').all_inner_texts() == ['Приглашение участников']
            assert not page.get_by_role('heading', name='Активировать привязку').count()
            assert field.input_value() == '-1001234567890'
            retry.click()
            assert len(operations) == 15 and not page.get_by_role('checkbox').is_checked()
            page.get_by_role('checkbox').check()
            retry.click()
            click(confirm + action)
    page.get_by_text('Группа подключена.', exact=False).wait_for()
    assert card.locator('h3').inner_text() == 'Бот bot'
    assert card.get_by_test_id('bot-binding-state').inner_text() == 'Подключён'
    assert 'последней проверки' in card.inner_text() and 'receipt' not in card.inner_text()
    assert card.locator('time').get_attribute('datetime') == bindings[0]['checked_at']
    card.locator('summary').click()
    rows = card.get_by_test_id('bot-resources').locator('li')
    assert len(rows.all_inner_texts()) == 1 and 'Группа · Клуб' in rows.first.inner_text()
    guided_layout()
    # The list must follow exact bot/resource links, not project-wide proximity.
    for key, bot, state in [('channel', 'bot', 'STAGED'), ('unrelated', 'other', 'ACTIVE'),
                            ('disabled', 'bot', 'DISABLED')]:
        groups.append(dict(resource_id=key,community_id='c',resource_type='CHANNEL',name=key,version=1))
        bindings.append(dict(binding_id=key, project_id='p', primary_resource_id=key, bot_id=bot,
                             binding_state=state, version=1))
    click('Обновить подключения')
    card.locator('summary').filter(has_text='Связанные ресурсы · 2').click()
    assert rows.count() == 2 and 'Канал · channel' in rows.last.inner_text()
    assert 'Ожидает активации' in rows.last.inner_text()
    assert all(word not in card.inner_text() for word in ('unrelated', 'disabled', 'local-only-marker'))
    del groups[1:]
    del bindings[1:]
    click('Перейти к командам')
    page.get_by_label('Привязанная группа').wait_for()
    guided_layout()
    groups[0]['can_invite_users'] = False
    click('← К подключению')
    page.get_by_text('Привязка активна, но права бота не подтверждены.').wait_for()
    assert not page.get_by_role('button', name='Перейти к командам').count()
    assert card.get_by_test_id('bot-binding-state').inner_text() == 'Подключён'
    assert 'Связанные ресурсы · 1' in card.inner_text()
    groups[0]['can_invite_users'] = True
    click('Обновить подключения')
    page.get_by_role('button', name='Перейти к командам').wait_for()
    assert 'save' not in navigation
    assert operations == ['confirm', 'prove', 'execute'] * 7
    assert writes[:4] + writes[3:5] == writes[5:] and len(registered) == 1
    assert 'local-only-marker' not in page.evaluate('JSON.stringify([localStorage,sessionStorage])')
    for key, name in [('theatre', 'Театр'), ('photo', 'Фотостудия')]:
        ws['projects'].append(dict(project_id=key, community_id=key, state='STAGED', name=name,
                                   version=1, step='project', resource_id=None, binding_id=None, links_stale=False))
    click('Главная')
    page.get_by_text('Настройте группы и ботов Telegram для своих проектов.').wait_for()
    page.get_by_text('Фотостудия', exact=False).wait_for()
    check_mobile('01-home')
    assert not errors, errors
    print('PASS activation, reopen, project scope, CR-14, FT device signatures, rejection, five CR-01 operations')
