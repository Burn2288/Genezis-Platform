"""Read-only CR-19 plan and quota coverage. Run after npm run build."""
from contextlib import ExitStack
from shutil import which
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright
from operator_profile import BASE, OWNER, PROJECT, COMMUNITY, SCOPE, SUMMARY


def check(browser):
    rights = ['portal.read', 'portal.plan.read']
    errors, reads = [], []
    session_id = 'fixture-session'
    snapshot = dict(tenant_id=PROJECT, plan_tier='PRO', version=4, rules_used=3,
                    resources_used=10, exports_used=21,
                    limits=dict(max_rules=20, max_resources=10, max_exports_per_day=20,
                                retention_days=90, custom_spaces_enabled=True))
    project = dict(project_id=PROJECT, community_id=COMMUNITY, name='Клуб', state='ACTIVE', version=2)

    def serve(route):
        request = route.request
        url = urlparse(request.url)
        path = url.path
        if url.netloc != 'local.invalid':
            errors.append('External request')
            return route.abort()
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
            return ok(dict(subject_id=OWNER, session_id=session_id, role='member',
                           purpose='STANDARD', version=1, capability_version=1))
        if 'FT.platform.admin' in path:
            return ok(dict(subject_id=OWNER, global_owner=False, rights=[], spaces=[dict(kind='personal')]))
        if 'preferences.read' in path:
            return ok(dict(locale='ru', reduced_motion=True, version=1))
        q = request.post_data_json
        if 'FT.projects' in path:
            assert q == dict(op='list')
            personal = dict(project, step='resource', resource_id=None, binding_id=None, links_stale=False)
            return ok(dict(version=2, selected_project_id=PROJECT, projects=[personal]))
        if 'home.context' in path:
            return ok(dict(subject_id=OWNER, active_project_id=PROJECT, active_community_id=COMMUNITY,
                           projects=[dict(project, presentation_role='OWNER', default_locale='ru')]))
        assert q['scope'] == SCOPE, path
        data = q['input']
        if 'home.read' in path:
            assert data == dict(community_id=COMMUNITY)
            return ok(dict(community_id=COMMUNITY, name=project['name'], description='',
                           publication_state='UNCONFIGURED', grant=dict(state='NONE'), actions=[],
                           observation='UNKNOWN', permitted_actions=[
                               dict(command_id=right, resource_id=None) for right in rights]))

        command = path.rsplit('/', 1)[-1]
        if command == 'CR-19.portal.projection.v1':
            assert data == {}
            reads.append(command)
            return ok(dict(tenant_id=PROJECT, subject_id=OWNER, state_version=11,
                           permitted_actions=rights, entitlements=snapshot, own_profile=None,
                           handle_records=[]))
        errors.append(command)
        route.fulfill(status=403, json={})

    with ExitStack() as cleanup:
        page = browser.new_page(locale='ru-RU', viewport=dict(width=320, height=740))
        cleanup.callback(page.context.close)
        page.context.add_cookies([dict(name='genezis_csrf', value='fixture', url=BASE)])
        page.set_default_timeout(5000)
        page.on('pageerror', lambda error: errors.append(str(error)))
        page.route('**/*', serve)
        cleanup.callback(page.unroute_all, behavior='wait')
        test = page.get_by_test_id

        def fits():
            assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')

        page.goto(BASE)
        page.locator('.ft-project-name').wait_for()
        page.get_by_role('button', name='Профиль', exact=True).click()
        expect(page).to_have_url(BASE + 'profile')
        expect(page.get_by_role('button', name='Настройки', exact=True)).to_be_visible()
        page.wait_for_load_state('networkidle')
        summary = page.locator('main summary').filter(has_text=SUMMARY)
        assert not reads
        summary.click()
        panel = test('profile-plan')
        tier = test('profile-plan-tier')
        expect(tier).to_have_text('Pro')
        expect(panel).to_contain_text(project['name'])
        panel.locator('summary').click()
        expect(test('profile-plan-limits').locator('dd')).to_have_text([
            '3 из 20 · Осталось 17', '10 из 10 · Лимит исчерпан',
            '21 из 20 · Превышение на 1', '90', 'Доступны'])
        expect(panel.get_by_role('button')).to_have_count(0)
        fits()
        refresh = test('profile-refresh-btn')
        snapshot.update(plan_tier='FREE', version=5, rules_used=0, resources_used=0, exports_used=0,
                        limits=dict(max_rules=2, max_resources=2, max_exports_per_day=1,
                                    retention_days=7, custom_spaces_enabled=False))
        refresh.click()
        expect(tier).to_have_text('Free')
        panel.locator('summary').click()
        expect(panel).to_contain_text('Не входят в тариф')
        snapshot.update(tenant_id='different', plan_tier='ENTERPRISE')
        refresh.click()
        expect(panel).to_contain_text('Данные тарифа недоступны')
        expect(tier).to_have_count(0)
        snapshot.update(tenant_id=PROJECT, resources_used=-1)
        with page.expect_response(lambda r: r.url.endswith('portal.projection.v1')):
            refresh.click()
        expect(panel).to_contain_text('Данные тарифа недоступны')
        expect(tier).to_have_count(0)
        rights.remove('portal.plan.read')
        refresh.click()
        expect(test('profile-view')).to_contain_text('недоступны')
        expect(panel).to_have_count(0)
        access = test('profile-plan-access')
        expect(access).to_contain_text('нет доступа')
        session_id = 'returning'
        rights[:] = ['portal.profile.self', 'portal.handle.self']
        snapshot.update(resources_used=0, plan_tier='FREE')
        page.reload()
        summary.click()
        expect(access).to_contain_text('нет доступа')
        expect(tier).to_have_count(0)
        expect(test('profile-plan-limits')).to_have_count(0)
        fits()
        access.get_by_role('link', name='Выбрать проект').click()
        expect(page).to_have_url(BASE + 'projects')
        expect(page.locator('.ft-project-name').first).to_contain_text('Клуб')
        rights.append('portal.plan.read')
        page.get_by_role('button', name='Профиль', exact=True).click()
        summary.click()
        expect(tier).to_have_text('Free')
        expect(access).to_have_count(0)
        expect(test('profile-plan-limits').locator('dd').first).to_contain_text('0')
        assert not errors and len(reads) == 7, (errors, reads)
        print('PASS profile plan, quotas, tenant and permission isolation, 320px')


if __name__ == '__main__':
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=which('chromium'))
        try:
            check(browser)
        finally:
            browser.close()
