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
            rights = ['space.list']
            if len(calls) < 3:
                rights.append('spaces.interest.save')
            return ok(dict(tenant_id=TENANT, community_id=COMMUNITY, target_subject_id=actor,
                           starter_policy=None, policies=[], selected_interests=selected,
                           member_interests=dict(version=len(calls), interest_tags=selected),
                           available_interest_tags=['guides', 'discussion'], spaces=[], grants=[],
                           pending_access_requests=[], pinned_starter=None, pinned_admission=None,
                           has_blocking_sanction=False, onboarding_submission=None, permitted_actions=rights))
        assert path.endswith('CR-03.spaces.interest.v1'), path
        assert q['scope'] == SCOPE and q['expected_version'] == len(calls)
        assert q['idempotency_key'] and q['idempotency_key'] not in calls
        assert q['input'] == dict(community_id=COMMUNITY, interest_tags=choices[len(calls)])
        selected[:] = q['input']['interest_tags']
        calls.append(q['idempotency_key'])
        return ok(dict(tenant_id=TENANT, community_id=COMMUNITY, subject_id=actor,
                       version=len(calls), interest_tags=selected, recommended_space_ids=[],
                       recommended_topics=[], commit_receipt_id='fixture'))

    actor = 'member'
    choices = [['guides'], ['discussion'], []]
    selected = []
    page.route('**/*', serve)
    page.goto(BASE)
    page.get_by_role('button', name='Книжный клуб', exact=True).click()
    page.get_by_role('button', name='Пространства', exact=True).click()
    save = page.get_by_test_id('interests-save-btn')
    guides = page.get_by_test_id('interest-tag-guides')
    discussion = page.get_by_test_id('interest-tag-discussion')
    expect(save).to_be_disabled()
    guides.click()
    save.click()
    expect(page.get_by_test_id('interests-save-feedback')).to_be_visible()
    expect(guides).to_have_attribute('aria-pressed', 'true')
    expect(save).to_be_disabled()
    guides.click()
    discussion.click()
    save.click()
    expect(page.get_by_test_id('interests-save-feedback')).to_be_visible()
    expect(guides).to_have_attribute('aria-pressed', 'false')
    expect(discussion).to_have_attribute('aria-pressed', 'true')
    discussion.click()
    save.click()
    expect(page.get_by_test_id('spaces-interests-section')).to_have_count(0)
    assert len(calls) == 3 and not selected and not errors, (calls, selected, errors)
    browser.close()
    print('PASS member interests')
