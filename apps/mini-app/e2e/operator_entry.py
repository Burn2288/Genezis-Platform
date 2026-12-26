"""Run after npm run build from apps/mini-app. Chromium uses local fixtures only."""
import re
from contextlib import ExitStack
from shutil import which
from urllib.parse import unquote, urlparse

from playwright.sync_api import expect, sync_playwright

BASE = 'https://local.invalid/app/'
ACTOR = 'fixture-owner'
TENANT = 'ft-project-readers'
COMMUNITY = 'ft-community-readers'
RESOURCE = 'group-readers'
FOREIGN_NAME = 'Закрытый клуб соседей'
READ = '/v2/contracts/CR-01.resource.read.v1'
PROJECTION = '/v2/contracts/CR-04.entry.projection.v1'
FALLBACK = re.compile(r'alpha|subj-dev25-applicant|sub-applicant-2', re.I)
SCOPE = dict(kind='TENANT', tenant_id=TENANT)
PROJECT = dict(project_id=TENANT, community_id=COMMUNITY, name='Книжный клуб',
               state='ACTIVE', version=2)


def group(state, foreign=False):
    verified = state == 'VERIFIED'
    return dict(resource_id='group-neighbours' if foreign else RESOURCE,
                community_id='community-neighbours' if foreign else COMMUNITY,
                name=FOREIGN_NAME if foreign else 'Читатели',
                kind='GROUP', resource_type='GROUP', role='PRIMARY', state=state,
                provider_chat_id=None, can_invite_users=True if verified else None,
                is_administrator=True if verified else None,
                evidence_id='fixture-evidence' if verified else None,
                reason_code=None, observed_at=None, guard_capability='UNKNOWN',
                guard_assignment='UNASSIGNED', version=3)


def admin_projection():
    ids = dict(tenant_id=TENANT, resource_id=RESOURCE, community_id=COMMUNITY)
    return dict(
        view='ADMIN', policy=None, local_decision=None, recent_episodes=[], guard_query=None,
        resource=dict(**ids, resource_kind='SUPERGROUP', linked_discussion_resource_id=None,
                      can_invite_users=True, can_restrict_members=False, bot_is_admin=True,
                      guard_capable='UNKNOWN', guard_assigned='FALSE', guard_bot_id=None,
                      guard_last_verified_at=None, degraded=False, degraded_reason=None),
        telegram_observation=dict(member_presence='UNKNOWN', channel_read_observed=False,
                                  discussion_member_observed='UNKNOWN', observed_at=None),
        restrictions=[], operations=[], permitted_actions=['entry.manage'],
        reminders=dict(items=[], active_reminders=[], suppression_gate=dict(
            id=None, notice_kind=None, subject_id=None, last_accepted_at=None,
            next_eligible_at=None, preserved_on_unknown=False, suppressed_now=False,
            operation_id=None)),
        metadata=dict(**ids, TELEGRAM_LIVE_GUI_NOT_RUN=True, external_effects_enabled=False,
                      as_of='2026-01-02T10:00:00Z'))


def check(browser, case, items):
    errors, reads, projections = [], [], []
    with ExitStack() as cleanup:
        page = browser.new_page(locale='ru-RU', viewport=dict(width=384, height=590))
        cleanup.callback(page.context.close)
        page.set_default_timeout(5000)
        page.on('pageerror', lambda error: errors.append(str(error)))
        page.context.add_cookies([dict(name='genezis_csrf', value='fixture', url=BASE)])

        def serve(route):
            request = route.request
            url = urlparse(request.url)
            path = url.path
            if url.netloc != 'local.invalid':
                errors.append('Unexpected external request')
                return route.abort()
            if FALLBACK.search(unquote(request.url + ' ' + (request.post_data or ''))):
                errors.append(('Synthetic fallback', path))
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
                return ok(dict(subject_id=ACTOR, session_id='fixture-session', role='member',
                               purpose='STANDARD', version=1, capability_version=1))
            if 'FT.platform.admin' in path:
                return ok(dict(subject_id=ACTOR, global_owner=False, rights=[], spaces=[dict(kind='personal')]))
            if 'preferences.read' in path:
                return ok(dict(locale='ru', reduced_motion=True, version=1))
            q = request.post_data_json
            if 'FT.projects' in path:
                project = dict(PROJECT, step='resource', resource_id=None, binding_id=None, links_stale=False)
                if case == 'staged':
                    project.update(connection_assurance='DEVICE_ED25519_V1', authority_version=5)
                    other = dict(project, project_id='ft-project-other', community_id='ft-community-other', name='Театр')
                    if q != dict(op='list'):
                        assert q == dict(op='activate', project_id=TENANT, expected_version=2)
                    return ok(dict(version=2, selected_project_id=TENANT, projects=[other, project]))
                assert q == dict(op='list')
                return ok(dict(version=2, selected_project_id=TENANT, projects=[project]))
            if case == 'staged' and 'project.read' in path:
                return ok(dict(PROJECT, resource_setup=None))
            if case == 'staged' and 'binding.list' in path:
                return ok(dict(items=[]))
            if case == 'staged' and 'custody.status' in path:
                return ok(dict(receipts=[]))
            if 'home.context' in path:
                return ok(dict(subject_id=ACTOR, active_project_id=TENANT, active_community_id=COMMUNITY,
                               projects=[dict(PROJECT, presentation_role='OWNER', default_locale='ru')]))
            if 'home.read' in path:
                if q['scope'].get('tenant_id') != TENANT or q['input'].get('community_id') != COMMUNITY:
                    errors.append('Wrong home context')
                actions = [dict(command_id='moderation.restrict', resource_id=None)]
                if case == 'verified':
                    actions.append(dict(command_id='moderation.read', resource_id=None))
                return ok(dict(community_id=COMMUNITY, name=PROJECT['name'], description='',
                               publication_state='PUBLISHED', actions=[], grant=dict(state='NONE'),
                               observation='UNKNOWN', permitted_actions=actions))
            if path == READ:
                reads.append(q)
                if q['input'] == {}:
                    return ok(dict(items=items, next_cursor=None))
                if case == 'verified' and q['input'] == dict(resource_id=RESOURCE):
                    return ok(group('VERIFIED'))
            if path == PROJECTION:
                projections.append(q)
                return ok(admin_projection())
            errors.append(('Unexpected request', path))
            route.fulfill(status=403, json={})

        page.route('**/*', serve)
        cleanup.callback(page.unroute_all, behavior='wait')
        with page.expect_response(lambda response: urlparse(response.url).path == READ):
            page.goto(BASE + 'entry-control')
        if case == 'empty':
            expect(page.get_by_test_id('entry-empty')).to_be_visible()
        elif case == 'staged':
            expect(page.get_by_test_id('entry-pending')).to_be_visible()
        # The foreign-only case may show either an empty state or a denial.
        page.wait_for_load_state('networkidle')
        expect(page).to_have_url(BASE + 'entry-control')
        main = page.locator('main')
        expect(main).to_be_visible()
        expect(main).not_to_contain_text(FALLBACK)
        expect(main).not_to_contain_text(FOREIGN_NAME)
        values = main.locator('input, select, option, textarea').evaluate_all('els => els.map(e => e.value)')
        assert not any(FALLBACK.search(v) or FOREIGN_NAME in v for v in values), case
        if case == 'verified':
            expect(page.get_by_test_id('entry-panel-policy')).to_be_visible()
            page.goto(BASE + 'workspace')
            expect(page.get_by_role('button', name='Модерация', exact=True)).to_be_visible()
        if case == 'staged':
            pending = page.get_by_test_id('entry-pending')
            expect(pending).to_contain_text('Нажмите «Продолжить подключение»')
            pending.get_by_role('button', name='Продолжить подключение', exact=True).click()
            expect(page).to_have_url(BASE + 'setup')
            expect(main.get_by_test_id('connection-step')).to_be_visible()
            expect(main).to_contain_text(PROJECT['name'])
            expect(main).not_to_contain_text('Театр')
        if case == 'empty':
            page.get_by_test_id('entry-projects').click()
            expect(page).to_have_url(BASE + 'projects')
            expect(page.locator('.ft-project-name')).to_contain_text(PROJECT['name'])
            page.goto(BASE + 'workspace')
            expect(page.get_by_role('button', name='Контроль доступа', exact=True)).to_be_visible()
            expect(page.get_by_role('button', name='Модерация', exact=True)).to_have_count(0)
            page.goto(BASE + 'moderation')
            expect(page.locator('main')).to_contain_text('Раздел пока недоступен')
            page.wait_for_load_state('networkidle')

    assert not errors, (case, errors)
    assert reads and reads[0]['input'] == {}, (case, reads)
    assert all(q['scope'] == SCOPE for q in reads), (case, reads)
    if case == 'verified':
        assert projections, 'Missing ADMIN projection for verified group'
        for q in projections:
            assert q['scope'] == dict(SCOPE, resource_id=RESOURCE), q
            assert q['input'] == dict(resource_id=RESOURCE, view='ADMIN'), q
    else:
        assert not projections, (case, projections)
    print('PASS operator entry', case)


if __name__ == '__main__':
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=which('chromium'))
        try:
            check(browser, 'empty', [])
            check(browser, 'foreign', [group('VERIFIED', foreign=True)])
            check(browser, 'staged', [group('STAGED')])
            check(browser, 'verified', [group('VERIFIED', foreign=True), group('VERIFIED')])
        finally:
            browser.close()
