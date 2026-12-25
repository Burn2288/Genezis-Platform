"""Run from apps/mini-app after npm run build. Local Chromium, intercepted API only."""
from shutil import which
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright

BASE = 'https://local.invalid/app/'
TENANT = 'ft-project-78'
COMMUNITY = 'book-club-23'
RULES = 'Клуб\n\nДобро пожаловать\n\nКак вы нас нашли?\n\nУважайте друг друга.'
SCOPE = dict(kind='TENANT', tenant_id=TENANT)

with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=which('chromium'))
    page = browser.new_page(locale='ru-RU', viewport=dict(width=320, height=740))
    page.context.add_cookies([dict(name='genezis_csrf', value='fixture', url=BASE)])
    page.set_default_timeout(5000)
    errors, calls, writes = [], [], []
    details = dict(name='Читатели', description='Читаем вместе')
    workspace = dict(version=6, selected_project_id=TENANT)
    page.on('pageerror', lambda error: errors.append(str(error)))

    def serve(route):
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
            cmd = route.request.post_data_json
            assert role == 'OWNER'
            if cmd['op'] == 'edit':
                assert route.request.headers['x-csrf-token'] == 'fixture'
                assert cmd == dict(op='edit', project_id=TENANT, expected_version=6,
                                   name='Новый клуб', description='Первая строка\nВторая строка')
                writes.append(cmd)
                if len(writes) == 1:
                    return route.fulfill(status=409, json={})
                details.update(name=cmd['name'], description=cmd['description'])
                workspace['version'] += 1
            else:
                assert cmd == dict(op='list')
            return ok(dict(**workspace, projects=[dict(**details, project_id=TENANT,
                           community_id=COMMUNITY, state='ACTIVE', step='resource', version=2,
                           resource_id=None, binding_id=None, links_stale=False)]))
        q = route.request.post_data_json
        if 'home.context' in path:
            project = dict(project_id=TENANT, name=details['name'], version=2, state='ACTIVE',
                           community_id=COMMUNITY, presentation_role=role, default_locale='ru')
            return ok(dict(subject_id=actor, projects=[project], active_project_id=TENANT,
                           active_community_id=COMMUNITY))
        if 'resource.read' in path:
            assert role == 'OWNER' and q['scope'] == SCOPE and q['input'] == {}
            return ok(dict(items=[dict(resource_id=k, community_id=COMMUNITY, resource_type='GROUP',
                                       name=k, state='VERIFIED', version=2) for k in ('A','B','C')]))
        if 'entry.projection' in path:
            key = q['input']['resource_id']
            assert q['scope'] == dict(SCOPE, resource_id=key)
            assert q['input'] == dict(resource_id=key, view='ADMIN')
            scope = dict(tenant_id=TENANT, resource_id=key, community_id=COMMUNITY)
            return ok(dict(view='ADMIN', resource=scope, metadata=scope,
                           policy=dict(community_id='foreign' if key == 'C' else COMMUNITY,
                                       state='PUBLISHED', policy_revision=2,
                                       mode='STRICT' if key == 'A' else 'FLEXIBLE'),
                           permitted_actions=['entry.manage'] if key == 'A' else [],
                           local_decision=dict(resource_id=key, community_id=COMMUNITY,
                               submission_state='IN_PROGRESS', submission_id='test',
                               submission_ttl_expires_at='2028-01-01T12:00:00Z') if key == 'A' else None))
        if 'home.read' in path:
            assert q['scope'] == SCOPE and q['input'] == dict(community_id=COMMUNITY)
            calls.append(mode)
            return ok(dict(community_id='other' if mode == 'foreign' else COMMUNITY,
                           **details,
                           publication_state='UNCONFIGURED' if mode == 'empty' else 'PUBLISHED',
                           rules_version=version, rules=dict(form_id='public-form', rules_text=content,
                           rules_version=1 if mode == 'mixed' else version, locale='ru', locale_fallback=False),
                           actions=['UNAVAILABLE', 'SUPPORT'] if mode == 'empty' else ['START'],
                           observed_at='2026-01-01T10:00:00Z' if mode in ('present', 'absent') else None,
                           onboarding=dict(state='NOT_STARTED', submission_id=None),
                           grant=dict(state='GRANTED' if mode == 'absent' else 'NONE'),
                           observation=mode.upper() if mode in ('present', 'absent') else 'UNKNOWN',
                           permitted_actions=[dict(command_id=cmd, resource_id=None) for cmd in
                               (['CR-04.form.versions.list.v1', 'portal.support.self', 'moderation.restrict'] if role == 'OWNER' else [])]))
        errors.append(path)
        route.fulfill(status=403, json={})

    def button(text):
        return page.get_by_role('button', name=text, exact=True)

    actor, role, mode, version, content = 'owner', 'OWNER', 'active', 2, RULES
    page.route('**/*', serve)
    page.goto(BASE + 'community')
    card = page.locator('article').first
    for label in ('Читатели', 'Читаем вместе', 'Добро пожаловать', 'Версия правил 2 · RU', 'Уважайте друг друга.'):
        expect(card).to_contain_text(label)
    expect(card).not_to_contain_text('Как вы нас нашли?')
    status = page.get_by_test_id('community-publication')
    expect(status).to_contain_text('опубликованы в Mini App')
    expect(status).to_contain_text('участие в чате Telegram не подтверждено')
    expect(status).to_contain_text('не подтверждает отправку')
    expect(status.get_by_role('link')).to_have_count(0)
    policy = page.get_by_test_id('community-entry')
    policy.locator('summary').click()
    expect(policy).to_contain_text('Строгий режим')
    expect(policy).to_contain_text('2028')
    expect(policy.get_by_role('link')).to_have_attribute('href', '/app/entry-control')
    policy.locator('select').select_option('B')
    expect(policy).to_contain_text('Гибкий режим')
    expect(policy).to_contain_text('Доступен только просмотр')
    expect(policy).not_to_contain_text('2028')
    expect(policy.get_by_role('link')).to_have_count(0)
    policy.locator('select').select_option('C')
    expect(policy.get_by_role('alert')).to_be_visible()
    expect(policy).not_to_contain_text('Гибкий режим')
    policy.locator('summary').click()
    edit = button('Изменить название и описание')
    save = button('Сохранить изменения')
    name = page.get_by_role('textbox', name='Название сообщества', exact=True)
    description = page.get_by_role('textbox', name='Описание сообщества', exact=True)
    edit.click()
    expect(name).to_have_value('Читатели')
    expect(description).to_have_value('Читаем вместе')
    name.fill('  ')
    expect(save).to_be_disabled()
    button('Отмена').click()
    assert not writes
    for attempt in range(2):
        edit.click()
        name.fill(' Новый клуб ')
        description.fill('Первая строка\nВторая строка')
        assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
        save.click()
        if attempt == 0:
            expect(page.get_by_role('alert').filter(has_text='Проект изменился')).to_be_visible()
            expect(edit).to_have_count(0)
            button('Обновить').click()
    expect(card).to_contain_text('Новый клуб')
    expect(card).to_contain_text('Вторая строка')
    assert len(writes) == 2
    version, content = 3, RULES.replace('Уважайте друг друга.', 'Новые правила.')
    before = len(calls)
    button('Предпросмотр сообщества').click()
    dialog = page.get_by_role('dialog')
    expect(dialog).to_contain_text('Новый клуб')
    expect(dialog).to_contain_text('Новые правила.')
    expect(dialog).to_contain_text('Версия правил 3')
    expect(dialog).not_to_contain_text('Настройки анкеты')
    assert len(calls) == before + 1
    assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
    page.keyboard.press('Escape')
    expect(dialog).to_have_count(0)
    mode = 'mixed'
    button('Обновить').click()
    expect(page.locator('p[role=alert]')).to_contain_text('Не удалось проверить')
    mode = 'foreign'
    before = len(calls)
    button('Повторить').click()
    expect(page.locator('p[role=alert]')).to_contain_text('Не удалось проверить')
    assert len(calls) > before
    mode, content = 'empty', 'Черновик'
    button('Повторить').click()
    expect(card).to_contain_text('Правила пока не опубликованы.')
    expect(card).not_to_contain_text('Черновик')
    expect(status).to_contain_text('Анкета не опубликована')
    expect(status).to_contain_text('Попросите администратора')
    expect(status.get_by_role('link')).to_have_attribute('href', '/app/support')
    expect(button('Моя анкета')).to_have_count(0)
    for mode, observation, grant in [('present', 'вы состояли', 'не выдан'), ('absent', 'вы не состояли', 'выдан')]:
        button('Обновить').click()
        expect(status).to_contain_text(observation)
        expect(status).to_contain_text('UTC')
        expect(status).to_contain_text('допуск в сообщество · ' + grant)
    actor, role, mode, content = 'participant', 'MEMBER', 'active', RULES
    page.reload()
    expect(card).to_contain_text('Добро пожаловать')
    expect(status).to_contain_text('откройте «Моя анкета»')
    expect(button('Моя анкета')).to_be_visible()
    expect(button('Предпросмотр сообщества')).to_have_count(0)
    expect(button('Настройки анкеты')).to_have_count(0)
    expect(edit).to_have_count(0)
    expect(policy).to_have_count(0)
    assert len(writes) == 2
    assert not errors, errors
    browser.close()
    print('OPERATOR_COMMUNITY_OK')
