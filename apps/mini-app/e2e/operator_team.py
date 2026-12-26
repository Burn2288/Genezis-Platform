"""Run from apps/mini-app after npm run build. Local Chromium, intercepted API only."""
from shutil import which
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright

BASE = 'https://local.invalid/app/'
TENANT = 'ft-project-78'
COMMUNITY = 'book-club-23'
SCOPE = dict(kind='TENANT', tenant_id=TENANT)

with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=which('chromium'))
    page = browser.new_page(locale='ru-RU', viewport=dict(width=320, height=740))
    page.context.add_cookies([dict(name='genezis_csrf', value='fixture', url=BASE)])
    page.set_default_timeout(5000)
    errors, calls, checks = [], [], []
    writes = []
    fail_read = False
    page.on('pageerror', lambda error: errors.append(str(error)))

    def serve(route):
        global mode, fail_read
        path = urlparse(route.request.url).path
        if path.startswith('/app/assets/'):
            return route.fulfill(path='dist/' + path[5:])
        if path.startswith('/app/vendor'):
            return route.fulfill(body='', content_type='application/javascript')
        if path.startswith('/app/'):
            return route.fulfill(path='dist/index.html')
        if path == '/v2/runtime':
            return route.fulfill(json=dict(environment='pilot', ft_operator_profile=True,
                                           capabilities=dict(synthetic_personas=False)))

        def ok(result):
            route.fulfill(json=dict(request_id='test', result=result, correlation_id='fixture'))

        if 'session.read' in path:
            return ok(dict(subject_id=actor, session_id='session-' + actor, role='member',
                           purpose='STANDARD', version=1, capability_version=1))
        if 'FT.platform.admin' in path:
            return ok(dict(subject_id=actor, global_owner=False, rights=[], spaces=[dict(kind='personal')]))
        if 'preferences.read' in path:
            return route.fulfill(status=403, json={})
        if 'FT.projects' in path:
            return ok(dict(version=0, selected_project_id=None, projects=[]))
        q = route.request.post_data_json
        if mode == 'empty':
            if 'home.context' in path:
                return ok(dict(subject_id=actor, projects=[], active_project_id=None, active_community_id=None))
            assert 'capability.accept' in path, path
            assert q['scope'] == SCOPE and q['input'] == dict(invitation_id='other')
            assert q['expected_version'] == 1 and actor == 'subj-tg-222'
            calls.append(path.split('/')[-1])
            return ok(dict(id='grant', state='ACTIVE', version=1, invitation_version=2,
                           capabilities=['team.read'], role_label='MEMBER'))
        if 'home.context' in path:
            project = dict(project_id=TENANT, name='Читатели', version=1, state='ACTIVE',
                           community_id=COMMUNITY, presentation_role='OWNER', default_locale='ru')
            return ok(dict(subject_id=actor, projects=[project], active_project_id=TENANT,
                           active_community_id=COMMUNITY))
        if 'FT.connection' in path:
            req = q['request']
            assert req['scope'] == SCOPE and 'security_references' not in req
            if mode in ('role', 'limit', 'remove'):
                if q['command_id'] == 'CR-12.capability.revoke.v1':
                    assert req['input']['target_kind'] == 'CAPABILITY'
                    assert req['input']['capability_grant_id'] == 'leaf'
                    assert req['expected_version'] == 7
                else:
                    assert q['command_id'] == 'CR-12.capability.invite.v1'
                    expected = dict(recipient_selector='subj-tg-555', role_label='MODERATOR',
                                    capabilities=['project.read'])
                    if mode == 'limit':
                        expected.update(role_label='MEMBER', resource_id='group-1')
                    assert req['input'] == expected
            elif q['command_id'] == 'CR-12.capability.invite.v1':
                assert req['input'] == dict(recipient_selector='subj-tg-222', role_label='MODERATOR',
                                            capabilities=['team.read'], resource_id='group-1')
            else:
                assert q['command_id'] == 'CR-12.capability.revoke.v1'
                assert req['input']['target_kind'] == 'INVITATION' and req['input']['invitation_id'] == 'pending'
            checks.append(q['op'])
            if len(checks) == 1:
                return route.fulfill(status=403, json={})
            if q['op'] == 'confirm':
                confirmed.append(req)
                return ok(dict(challenge_id='fixture', expires_at=4070908800, enrolling=len(checks) == 2))
            assert q['op'] == 'prove' and q['signature'] and q['request'] == confirmed[-1]
            return ok(dict(proof_id='fixture-proof', expires_at=4070908800))
        assert q['scope'] == SCOPE
        if 'home.read' in path:
            return ok(dict(community_id=COMMUNITY, name='Читатели', description='', publication_state='PUBLISHED',
                           actions=[], grant=dict(state='ACTIVE'), observation='UNKNOWN', permitted_actions=[]))
        if 'resource.read' in path:
            return ok(dict(items=[dict(resource_id='group-1', name='Клуб', community_id=COMMUNITY, state='ACTIVE', version=1),
                                  dict(resource_id='other', name='Чужая', community_id='other', state='ACTIVE'),
                                  dict(resource_id='off', name='Отключена', community_id=COMMUNITY, state='STAGED')]))
        if 'capability.invite' in path or 'capability.revoke' in path:
            writes.append(path.split('/')[-1])
            assert q == dict(confirmed[-1], security_references=dict(proof_id='fixture-proof'))
            if mode in ('role', 'limit', 'remove'):
                if 'capability.revoke' in path:
                    members.pop()
                    return ok(dict(id='leaf', version=8, state='REVOKED', target_kind='CAPABILITY'))
                invitations.append(dict(id='replacement', version=1, recipient_subject_id='subj-tg-555',
                    inviter_subject_id=actor, role_label=q['input']['role_label'], state='PENDING',
                    resource_id=q['input'].get('resource_id'), capabilities=['project.read'],
                    expires_at='2099-04-02T12:00:00Z'))
                return ok({k: v for k, v in invitations[0].items() if k not in ('inviter_subject_id', 'resource_id')})
            fail_read = True
            if 'capability.invite' in path:
                assert not invitations
                invitations.append(dict(id='pending', version=1, recipient_subject_id='subj-tg-222',
                    inviter_subject_id=actor, role_label='MODERATOR', state='PENDING', resource_id='group-1',
                    capabilities=['team.read'], expires_at='2099-04-02T12:00:00Z'))
                return ok({k: v for k, v in invitations[0].items() if k not in ('inviter_subject_id', 'resource_id')})
            assert len(invitations) == 1 and invitations[0]['state'] == 'PENDING'
            invitations[0].update(state='REVOKED', version=2)
            return ok(dict(id='pending', version=2, state='REVOKED', target_kind='INVITATION'))
        if 'team.list' in path:
            if fail_read:
                fail_read = False
                return route.fulfill(status=503, json=dict(code='UNAVAILABLE', retryable=True))
            if mode == 'denied':
                return route.fulfill(status=403, json={})
            return ok(dict(project_id='other' if mode == 'foreign' else TENANT, members=members,
                           invitations=invitations, team_activity=activity, available_capabilities=rights, next_cursor=None))
        calls.append(path.split('/')[-1])
        if 'capability.accept' in path:
            assert q['input']['invitation_id'] == ('code' if mode == 'denied' else 'mine')
            assert q['expected_version'] == 1
            invitations.clear()
            if mode == 'denied':
                mode = 'ready'
                members.append(dict(subject_id='subj-tg-222', role_label='MEMBER', state='ACTIVE',
                                    grants=[], capabilities=['team.read']))
            return ok(dict(id='grant', state='ACTIVE', version=1, invitation_version=2,
                           capabilities=['team.read'], role_label='MEMBER'))
        raise AssertionError(path)

    def click(name):
        page.get_by_role('button', name=name, exact=True).click()

    def fits():
        assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
        for word in ('subj-', 'team.read', 'capability.', 'CR-', 'ft-root', 'PENDING',
                     'Пригласить участника', 'Отозвать приглашение', 'Подтверждение браузера'):
            assert word not in main.inner_text(), word

    actor = 'subj-tg-111'
    mode = 'ready'
    rights = ['team.read', 'capability.delegate', 'ticket.read',
              'ticket.review', 'ticket.reply', 'ticket.assign']
    members = [dict(subject_id=actor, role_label='OWNER', capabilities=rights, state='ACTIVE',
                    grants=[dict(grant_id='ft-root-protected', version=1, resource_id=None, delegable=True)])]
    invitations, confirmed = [], []
    activity = []
    page.route('**/*', serve)
    page.goto(BASE + 'team')
    main = page.locator('main')
    for width, height in [(320, 590), (1280, 840), (384, 590)]:
        page.set_viewport_size(dict(width=width, height=height))
        expect(main.get_by_text('Участники · 1', exact=True)).to_be_in_viewport()
        expect(main.get_by_role('button', name='Обновить', exact=True)).to_be_enabled()
        owner = main.locator('summary').filter(has=page.get_by_text('Вы', exact=True))
        owner.click()
        expect(main.locator('li').filter(has_text='Смотреть команду')).to_be_visible()
        fits()
        owner.click()
    invite = main.get_by_text('Роль и права нового участника', exact=True)
    invite.click()
    form = main.locator('form').filter(has=page.get_by_label('Номер пользователя Telegram'))
    form.get_by_label('Номер пользователя Telegram').fill('222')
    role = form.get_by_label('Роль', exact=False)
    scope = form.get_by_label('Область доступа')
    read = form.get_by_label('Читать обращения', exact=True)
    review = form.get_by_label('Проверять обращения', exact=True)
    reply = form.get_by_label('Отвечать на обращения', exact=True)
    assign = form.get_by_label('Назначать исполнителя', exact=True)

    def no_extra_actions():
        for action in (review, reply, assign):
            if action.count():
                expect(action).to_be_disabled()
                expect(action).not_to_be_checked()

    role.select_option('MEMBER')
    scope.select_option('*')
    expect(read).to_be_enabled()
    no_extra_actions()
    role.select_option('MODERATOR')
    expect(scope).to_have_value('*')
    for action in (read, review, reply):
        action.check()
        expect(action).to_be_checked()
    expect(form.get_by_text('Выбрано прав · 3', exact=True)).to_be_visible()
    for width in (320, 384):
        page.set_viewport_size(dict(width=width, height=590))
        fits()
        assert form.evaluate('el => el.scrollWidth <= el.clientWidth')

    scope.select_option('group-1')
    expect(scope.locator('option')).to_have_count(3)
    no_extra_actions()
    read.uncheck()
    expect(form.get_by_text('Выбрано прав', exact=False)).to_have_count(0)
    expect(form.locator('input[type=checkbox]:enabled')).to_have_count(2)
    expect(form.get_by_label('Выдавать и отзывать права')).to_have_count(0)
    expect(form.get_by_text('Проект и команда · выбрано 0/1', exact=True)).to_be_visible()
    expect(form.get_by_text('Поддержка · выбрано 0/1', exact=True)).to_be_visible()
    expect(form.get_by_label('Читать обращения')).to_be_visible()
    expect(form.get_by_role('checkbox', checked=True)).to_have_count(0)
    expect(form.get_by_role('button')).to_be_disabled()
    form.get_by_label('Смотреть команду').check()
    expect(form.get_by_text('Проект и команда · выбрано 1/1', exact=True)).to_be_visible()
    expect(form.get_by_text('Выбрано прав · 1', exact=True)).to_be_visible()
    fits()
    form.get_by_role('button').click()
    expect(form).to_contain_text('Приглашение не отправлено')
    assert checks == ['confirm'] and not calls
    form.get_by_role('button').click()
    pending_code = main.get_by_text(TENANT + '/pending', exact=True)
    failed = 'Не удалось загрузить команду.'
    created = ['CR-12.capability.invite.v1']
    cancelled = created + ['CR-12.capability.revoke.v1']

    def recover(message, expected):
        expect(main).to_contain_text(failed)
        expect(main).to_contain_text(message)
        expect(pending_code).to_have_count(0)
        assert writes == expected
        click('Обновить')
        expect(invite).to_be_visible()
        expect(main).not_to_contain_text(failed)
        assert writes == expected

    expect(form.get_by_role('button', name='Привязать устройство и создать код')).to_be_visible()
    assert not writes
    click('Привязать устройство и создать код')
    recover('Приглашение создано.', created)
    expect(pending_code).to_be_hidden()
    page.evaluate("""Object.defineProperty(navigator, 'clipboard', {
      configurable: true, value: {writeText: async () => {throw new Error('unavailable')}}
    })""")
    click('Скопировать код')
    expect(main.locator('input[readonly]')).to_have_value(TENANT + '/pending')
    main.get_by_text('Показать код', exact=True).click()
    expect(pending_code).to_be_visible()
    expect(main).to_contain_text('Клуб')
    click('Отменить приглашение')
    expect(main.get_by_role('button', name='Подтвердить отмену')).to_be_visible()
    assert writes == created
    click('Подтвердить отмену')
    recover('Приглашение отменено.', cancelled)
    expect(pending_code).to_have_count(0)
    expect(main.get_by_text('История приглашений · 1')).to_be_visible()
    invitations.clear()
    assert checks == ['confirm', 'confirm', 'prove', 'confirm', 'prove']
    rights.append('project.read')
    for mode, action in [('role', 'Сменить роль'), ('limit', 'Ограничить доступ'), ('remove', 'Отозвать доступ')]:
        members.append(dict(subject_id='subj-tg-555', role_label='MEMBER', state='ACTIVE',
                            capabilities=['project.read'], grants=[dict(grant_id='leaf', version=7,
                            resource_id=None, delegable=False)]))
        click('Обновить')
        main.get_by_text('Telegram № 555', exact=True).click()
        click(action)
        if mode == 'limit':
            expect(main.get_by_role('button', name='Проверить устройство')).to_be_disabled()
            main.get_by_label('Ограничить область').select_option('group-1')
        click('Проверить устройство')
        expect(main).to_contain_text('сразу потеряет доступ')
        assert len(members) == 2
        click('Подтвердить отзыв')
        expect(main).to_contain_text('Доступ отозван.')
        assert len(members) == 1
        if mode != 'remove':
            expect(main).to_contain_text('Создать новое приглашение')
            click('Проверить возможность приглашения')
            click('Создать код приглашения')
            expect(main).to_contain_text(TENANT + '/replacement')
            invitations.clear()
    mode = 'ready'
    for key, who, expires in [('other', 'subj-tg-222', '2099'), ('old', actor, '2020'), ('mine', actor, '2099')]:
        invitations.append(dict(id=key, recipient_subject_id=who, inviter_subject_id=actor if key == 'other' else 'subj-tg-333',
                                role_label='MEMBER', state='PENDING', version=1, capabilities=['team.read'],
                                expires_at=expires+'-04-02T12:00:00Z'))
    activity.extend(dict(action=action, at=at, recipient_subject_id='subj-tg-555', role_label='MEMBER')
                    for action, at in [('INVITED', '2025-04-02T12:00:00Z'), ('ACCESS_REVOKED', None)])
    rights.remove('capability.delegate')
    click('Обновить')
    expect(main.get_by_text('Принять приглашение', exact=True)).to_have_count(1)
    code = main.get_by_text(TENANT + '/other', exact=True)
    expect(code).to_be_hidden()
    page.evaluate("""Object.defineProperty(navigator, 'clipboard', {
      configurable: true, value: {writeText: async value => {window.testInvitation = value}}
    })""")
    click('Скопировать код')
    expect(main.get_by_text('Код скопирован', exact=True)).to_be_visible()
    assert page.evaluate('window.testInvitation') == TENANT + '/other'
    main.get_by_text('Показать код', exact=True).click()
    expect(code).to_be_visible()
    copied = code.inner_text()
    expect(invite).to_have_count(0)
    expect(main.get_by_text('История приглашений · 1')).to_be_visible()
    log = main.locator('details').filter(has_text='История действий · 2')
    log.locator('summary').click()
    expect(log.get_by_text('Приглашение создано', exact=True)).to_be_visible()
    expect(log.locator('time')).to_have_attribute('datetime', '2025-04-02T12:00:00Z')
    expect(log.locator('article').filter(has_text='Доступ отозван')).to_contain_text('Дата не записана')
    fits()
    assert not calls
    click('Принять приглашение')
    expect(main.get_by_text('Принять приглашение', exact=True)).to_have_count(0)
    for mode, message in [('foreign', 'Не удалось загрузить команду'), ('denied', 'Нет доступа к команде')]:
        click('Обновить')
        expect(main).to_contain_text(message)
        expect(main.locator('summary')).to_have_count(0)
    page.get_by_label('Код приглашения').fill('code')
    click('Принять по коду')
    expect(main).to_contain_text('Участники · 2')
    expect(main).to_contain_text('Telegram № 222')
    fits()
    assert calls == ['CR-12.capability.accept.v1'] * 2
    actor, mode = 'subj-tg-222', 'empty'
    page.goto(BASE)
    field = main.get_by_label('Код приглашения')
    entry = main.get_by_text('Вступить в команду проекта по коду', exact=True)
    expect(entry).to_be_visible()
    expect(field).to_be_hidden()
    entry.click()
    field.fill('other')
    click('Принять по коду')
    expect(main).to_contain_text('Проверьте код')
    assert len(calls) == 2
    field.fill(copied)
    click('Принять по коду')
    expect(main).to_contain_text('Приглашение принято.')
    expect(field).to_have_count(0)
    click('Обновить проекты')
    expect(field).to_be_visible()
    assert calls == ['CR-12.capability.accept.v1'] * 3
    assert not errors, errors
    browser.close()
    print('OPERATOR_TEAM_OK')
