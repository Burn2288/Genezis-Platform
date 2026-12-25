"""Run from apps/mini-app after npm run build. Local Chromium, intercepted API only."""
from shutil import which
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright

BASE = 'https://local.invalid/app/'
TENANT = 'personal-78'
COMMUNITY = 'book-club-23'
SCOPE = dict(kind='TENANT', tenant_id=TENANT)

with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=which('chromium'))
    page = browser.new_page(locale='ru-RU', viewport=dict(width=320, height=740))
    page.context.add_cookies([dict(name='genezis_csrf', value='fixture', url=BASE)])
    page.set_default_timeout(5000)
    errors, calls = [], []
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
            return ok(dict(version=0, selected_project_id=None, projects=[]))
        q = route.request.post_data_json
        if 'home.context' in path:
            project = dict(project_id=TENANT, name='Книжный клуб', version=2, state='ACTIVE',
                           community_id=COMMUNITY, presentation_role='MEMBER', default_locale='ru')
            return ok(dict(subject_id=actor, projects=[project], diagnostics_permitted=False,
                           active_project_id=TENANT, active_community_id=COMMUNITY))
        if 'home.read' in path:
            assert q['scope'] == SCOPE and q['input'] == dict(community_id=COMMUNITY)
            return ok(dict(community_id=COMMUNITY, name='Читатели', description='Читаем вместе',
                           publication_state='PUBLISHED', rules_version=2,
                           rules=dict(form_id='form', rules_version=2, locale='ru', locale_fallback=False,
                                      rules_text='Клуб\n\nДобро пожаловать\n\nВаш жанр?\n\nУважайте друг друга.'),
                           actions=['START'], onboarding=dict(state='NOT_STARTED', submission_id=None),
                           grant=dict(state=grant), observation='UNKNOWN',
                           permitted_actions=[dict(command_id='space.list', resource_id=None)]))
        assert path.endswith('CR-03.spaces.projection.v1'), path
        target = q['input'].get('resource_id')
        assert q['scope'] == (dict(SCOPE, resource_id='r1') if target else SCOPE)
        assert q['input']['community_id'] == COMMUNITY
        calls.append(target)
        state = 'REVOKED' if revoked else 'GRANTED'
        item = dict(resource_id='r1', tenant_id=TENANT, community_id=COMMUNITY, name='Клуб',
                    description='', kind='PRIVATE_CHAT', acl_scope='TELEGRAM_PRIVATE', navigation_only=False, interest_tags=[],
                    matched_interests=[], grant_state=state, effective_grant_state=state,
                    effective_grant_id='g1', observation_state='PRESENT', external_state='PRESENT',
                    topic_link='https://private.invalid/hidden')
        record = dict(grant_id='g1', subject_id=actor, resource_id='r1', state=state,
                      tenant_id=TENANT, community_id=COMMUNITY)
        return ok(dict(tenant_id=TENANT, community_id=COMMUNITY, target_subject_id=actor,
                       member_group_url=destination if target else None,
                       spaces=[item], grants=[record], selected_interests=[], available_interest_tags=[],
                       member_interests=dict(version=0), pending_access_requests=[], policies=[],
                       has_blocking_sanction=False, permitted_actions=['space.list']))

    destination = None
    page.add_init_script('''window.openedGroups = [];
        window.Telegram = {WebApp: {openTelegramLink: url => window.openedGroups.push(url)}};''')
    actor, grant, revoked = 'member', 'NONE', False
    page.route('**/*', serve)
    invitation = BASE + f'community?project_id={TENANT}&community_id={COMMUNITY}'
    page.goto(invitation + '-other')
    expect(page.get_by_text('Выберите сообщество, указанное в приглашении.')).to_be_visible()
    page.goto(invitation)
    for label in ['Приглашение в сообщество', 'Читаем вместе', 'Уважайте друг друга.']:
        expect(page.get_by_text(label, exact=True)).to_be_visible()
    group = page.get_by_role('button', name='Открыть группу · Клуб')
    expect(group).to_have_count(0)
    assert not calls
    grant = 'GRANTED'
    page.reload()
    expect(group).to_be_visible()
    revoked = True
    group.click()
    expect(page.get_by_text('Не удалось подтвердить доступ.', exact=False)).to_be_visible()
    assert 'private.invalid' not in page.content()
    revoked = False
    page.reload()
    group.click()
    expect(page.get_by_text('Доступ к группе выдан.')).to_be_visible()
    assert 'private.invalid' not in page.content()
    assert calls == [None, 'r1', None, 'r1']
    enter = page.get_by_role('button', name='Открыть в Telegram')
    for destination, revoked in [(None, False), ('https://t.me/+fixture', False),
                                 ('https://t.me/c/1234567890/42', True)]:
        enter.click()
        expect(page.get_by_text('Переход в группу недоступен.', exact=False)).to_be_visible()
        assert page.evaluate('window.openedGroups') == []
    revoked = False
    enter.click()
    page.wait_for_function('window.openedGroups.length === 1')
    assert page.evaluate('window.openedGroups') == [destination]
    assert calls == [None, 'r1', None, 'r1'] + ['r1'] * 4
    assert 'https://t.me/' not in page.content()
    page.get_by_role('link', name='Перейти в пространства').click()
    expect(page.get_by_test_id('space-card-r1')).to_be_visible()
    assert not errors, errors
    browser.close()
    print('PASS member invitation and group entry')
