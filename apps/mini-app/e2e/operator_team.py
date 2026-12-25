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
    page.on('pageerror', lambda error: errors.append(str(error)))

    def serve(route):
        global mode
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
            assert q['op'] == 'confirm' and q['command_id'] == 'CR-12.capability.invite.v1'
            req = q['request']
            assert req['scope'] == SCOPE and 'security_references' not in req
            assert req['input'] == dict(recipient_selector='subj-tg-222', role_label='MODERATOR',
                                        capabilities=['team.read'])
            checks.append(q['op'])
            return route.fulfill(status=403, json={})
        assert q['scope'] == SCOPE
        if 'home.read' in path:
            return ok(dict(community_id=COMMUNITY, name='Читатели', description='', publication_state='PUBLISHED',
                           actions=[], grant=dict(state='ACTIVE'), observation='UNKNOWN', permitted_actions=[]))
        if 'team.list' in path:
            if mode == 'denied':
                return route.fulfill(status=403, json={})
            return ok(dict(project_id='other' if mode == 'foreign' else TENANT, members=members,
                           invitations=invitations, available_capabilities=rights, next_cursor=None))
        calls.append(path.split('/')[-1])
        if 'capability.accept' in path:
            assert q['input']['invitation_id'] == ('code' if mode == 'denied' else 'mine')
            assert q['expected_version'] == 1
            invitations.clear()
            if mode == 'denied':
                mode = 'ready'
                members.append(dict(subject_id='subj-tg-222', role_label='MEMBER', state='ACTIVE',
                                    grants=[], capabilities=['team.read']))
            return ok(dict(id=q['input']['invitation_id'], state='ACTIVE'))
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
    rights = ['team.read', 'capability.delegate', 'ticket.assign']
    members = [dict(subject_id=actor, role_label='OWNER', capabilities=rights, state='ACTIVE',
                    grants=[dict(grant_id='ft-root-protected', version=1, resource_id=None, delegable=True)])]
    invitations = []
    page.route('**/*', serve)
    page.goto(BASE + 'team')
    main = page.locator('main')
    for width, height in [(320, 590), (1280, 840), (384, 590)]:
        page.set_viewport_size(dict(width=width, height=height))
        expect(main.get_by_text('Участники · 1', exact=True)).to_be_in_viewport()
        expect(main.get_by_role('button')).to_have_count(1)
        main.locator('summary').first.click()
        expect(main.locator('li').filter(has_text='Смотреть команду')).to_be_visible()
        fits()
        main.locator('summary').first.click()
    invite = main.get_by_text('Роль и права нового участника', exact=True)
    invite.click()
    form = main.locator('form')
    form.get_by_label('Номер пользователя Telegram').fill('222')
    form.get_by_role('combobox').select_option('MODERATOR')
    assert form.get_by_role('checkbox').count() == 2
    expect(form.get_by_role('checkbox', checked=True)).to_have_count(0)
    expect(form.get_by_role('button')).to_be_disabled()
    form.get_by_label('Смотреть команду').check()
    fits()
    form.get_by_role('button').click()
    expect(form).to_contain_text('Приглашение не отправлено')
    assert checks == ['confirm'] and not calls
    for key, who, expires in [('other', 'subj-tg-222', '2099'), ('old', actor, '2020'), ('mine', actor, '2099')]:
        invitations.append(dict(id=key, recipient_subject_id=who, inviter_subject_id=actor if key == 'other' else 'subj-tg-333',
                                role_label='MEMBER', state='PENDING', version=1, capabilities=['team.read'],
                                expires_at=expires+'-04-02T12:00:00Z'))
    rights.remove('capability.delegate')
    click('Обновить')
    expect(main.get_by_text('Принять приглашение', exact=True)).to_have_count(1)
    code = main.get_by_text(TENANT + '/other', exact=True)
    expect(code).to_be_visible()
    copied = code.inner_text()
    expect(invite).to_have_count(0)
    expect(main.get_by_text('История приглашений · 1')).to_be_visible()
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
