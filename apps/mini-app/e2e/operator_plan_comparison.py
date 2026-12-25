"""Read-only plan comparison. Run after npm run build."""
from contextlib import ExitStack
from pathlib import Path
import re
from shutil import which
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright
from operator_profile import BASE, OWNER, PROJECT, COMMUNITY, SCOPE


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
        page.get_by_role('button', name='Тарифы', exact=True).click()
        panel = test('plan-comparison')
        expect(panel).to_be_visible()
        model = (Path(__file__).resolve().parents[3] / 'crates/runtime/src/core_ops/portal/model.rs').read_text()
        def values(tier):
            block = model.split('Self::' + tier.title() + ' => PlanQuotaLimits {', 1)[1].split('}', 1)[0]
            return [dict(true='Да', false='Нет').get(v, v)
                    for v in re.findall(r': (true|false|[0-9]+),', block)]

        for tier in ['FREE', 'ENTERPRISE']:
            panel.get_by_role('button', name=tier, exact=True).click()
            expect(panel.locator('tbody td:first-of-type')).to_have_text(values('PRO'))
            expect(panel.locator('tbody td:last-of-type')).to_have_text(values(tier))
            fits()
        assert len(reads) == 1
        snapshot.update(plan_tier='FREE', limits=dict(max_rules=2, max_resources=2,
                        max_exports_per_day=1, retention_days=7, custom_spaces_enabled=False))
        refresh = test('plans-refresh-btn')
        refresh.click()
        expect(panel.locator('tbody td:first-of-type')).to_have_text(values('FREE'))
        rights.remove('portal.plan.read')
        refresh.click()
        expect(test('plans-forbidden-state')).to_be_visible()
        expect(panel).to_have_count(0)
        assert not errors and len(reads) == 3, (errors, reads)
        print('PASS model limits, comparison, read-only, refresh, permission removal, 320px')


if __name__ == '__main__':
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=which('chromium'))
        try:
            check(browser)
        finally:
            browser.close()
