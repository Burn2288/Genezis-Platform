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
            return ok(dict(community_id=COMMUNITY, name='Читатели', description='',
                           publication_state='PUBLISHED', actions=[], onboarding=dict(state='SUBMITTED'),
                           grant=dict(state='NONE'), observation='UNKNOWN',
                           permitted_actions=[dict(command_id=c, resource_id=None)
                                              for c in ['space.list', 'access.self']]))
        if path.endswith('CR-03.spaces.projection.v1'):
            assert q['scope'] == SCOPE and q['input'] == dict(community_id=COMMUNITY), q
            item = dict(resource_id='r1', tenant_id=TENANT, community_id=COMMUNITY, name='Клуб',
                        description='', kind='PRIVATE_CHAT', acl_scope='RESOURCE', navigation_only=False,
                        interest_tags=[], parent_resource_id=None, topic_thread_id=None, topic_link=None,
                        starter_included=False, starter_default=False, matched_interests=[], recommended=False,
                        grant_state='PENDING' if len(pending) > 1 else 'NONE', external_state='UNKNOWN',
                        effective_grant_state=None, effective_grant_id=None, observation_state='UNKNOWN',
                        eligible_for_request=len(pending) == 1)
            spaces = [item, dict(item, resource_id='topic', kind='FORUM_TOPIC', navigation_only=True, name='Тема'),
                      dict(item, resource_id='r2', name='Вход', grant_state='PENDING')]
            return ok(dict(tenant_id=TENANT, community_id=COMMUNITY, target_subject_id=actor,
                           starter_policy=None, policies=[], selected_interests=[], member_interests=dict(version=1),
                           available_interest_tags=[], spaces=spaces, grants=[], pending_access_requests=pending,
                           pinned_starter=None, pinned_admission=None, has_blocking_sanction=False,
                           onboarding_submission=None, permitted_actions=['space.list', 'access.self']))
        assert q['scope'] == dict(SCOPE, resource_id='r1') and q['idempotency_key'], q
        if path.endswith('CR-06.access.request.v1'):
            assert q['input'] == dict(resource_id='r1', kind='ADDITIONAL') and q['expected_version'] == 1
            calls.append('request')
            pending.append(dict(request_id='a1', kind='ADDITIONAL', resource_id='r1', state='PENDING', version=1))
            return ok(dict(id='a1', version=1, state='PENDING'))
        assert path.endswith('CR-06.access.cancel.v1'), path
        assert q['input'] == dict(request_id='a1') and q['expected_version'] == pending[-1]['version']
        calls.append('cancel')
        pending.pop()
        return ok(dict(id='a1', version=2, state='CANCELLED'))

    actor = 'member'
    pending = [dict(request_id='join', kind='JOIN', state='PENDING', resource_id='r2', version=1)]
    page.route('**/*', serve)
    page.goto(BASE)
    page.get_by_role('button', name='Книжный клуб', exact=True).click()
    page.get_by_role('button', name='Пространства', exact=True).click()
    request = page.get_by_test_id('space-request-btn-r1')
    expect(request).to_be_enabled()
    expect(page.get_by_test_id('space-request-btn-topic')).to_have_count(0)
    expect(page.get_by_test_id('space-cancel-btn-r2')).to_have_count(0)
    request.click()
    page.get_by_test_id('space-cancel-btn-r1').click()
    expect(request).to_be_enabled()
    expect(page.get_by_text('Запрос доступа отменён', exact=True).first).to_be_visible()
    assert calls == ['request', 'cancel'] and len(pending) == 1 and not errors, (calls, errors)
    browser.close()
    print('PASS member spaces')
