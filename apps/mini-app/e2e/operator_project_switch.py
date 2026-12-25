"""Run after npm run build. FT selection can change before home.context catches up."""
from shutil import which
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright

BASE = 'https://local.invalid/app/'
A, B = 'ft-project-a', 'ft-project-b'
CLUB, DRAFT = 'Клуб читателей', 'Фотостудия'
COMMUNITY = 'ft-community-a'


def check(browser, width, club):
    active = dict(project_id=A, community_id=COMMUNITY, name=club, state='ACTIVE',
                  version=2, step='resource', resource_id=None, binding_id=None, links_stale=False,
                  recent_events=[dict(kind='edited', at=1700000030), dict(kind='connected', at=1700000020)],
                  description='', resource_count=4, problem_resources=[
                      dict(name='Лес', reason='rights', group=True),
                      dict(name='Озеро', reason='unconfirmed', group=False)],
                  connection_assurance='DEVICE_ED25519_V1', authority_version=9)
    draft = dict(project_id=B, community_id='ft-community-b', name=DRAFT, state='STAGED',
                 version=1, step='project', resource_id=None, binding_id=None, links_stale=False)
    workspace = dict(version=7, selected_project_id=A, projects=[active, draft])
    writes, reads, errors = [], [], []
    page = browser.new_page(locale='ru-RU', viewport=dict(width=width, height=740))
    page.context.add_cookies([dict(name='genezis_csrf', value='fixture', url=BASE)])
    page.on('pageerror', lambda error: errors.append(str(error)))
    page.set_default_timeout(5000)

    def serve(route):
        request = route.request
        url = urlparse(request.url)
        path = url.path
        if url.netloc != 'local.invalid':
            errors.append('external request')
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
            return route.fulfill(json=dict(request_id='fixture', result=result, correlation_id='fixture'))

        if 'session.read' in path:
            return ok(dict(subject_id='owner', session_id='fixture', role='member',
                           purpose='STANDARD', version=1, capability_version=1))
        if 'preferences.read' in path:
            return ok(dict(locale='ru', reduced_motion=True, version=1))
        q = request.post_data_json
        if 'FT.platform.admin' in path:
            assert q['operation'] == 'context'
            return ok(dict(subject_id='owner', global_owner=False, rights=[], spaces=[dict(kind='personal')]))
        if 'FT.projects' in path:
            if q == dict(op='list'):
                reads.append(workspace['selected_project_id'])
                return ok(workspace)
            assert request.headers['x-csrf-token'] == 'fixture'
            op, target = q['op'], q['project_id']
            assert q == dict(op=op, project_id=target, expected_version=workspace['version'])
            writes.append((op, target))
            if op == 'switch':
                assert target in (A, B)
                workspace.update(selected_project_id=target, version=workspace['version'] + 1)
                return ok(workspace)
            assert op == 'activate' and target == workspace['selected_project_id'] == A
            return ok(dict(workspace, project_id=A, activation_operation_id='fixture'))
        if 'home.context' in path:
            # The tenant session remains on A even when the personal selection is B.
            return ok(dict(subject_id='owner', active_project_id=A, active_community_id=COMMUNITY,
                           projects=[dict(active, presentation_role='OWNER', default_locale='ru'),
                                     dict(draft, presentation_role='MEMBER', default_locale='ru')]))
        if workspace['selected_project_id'] == A and q.get('scope') == dict(kind='TENANT', tenant_id=A):
            if 'home.read' in path:
                assert q['input'] == dict(community_id=COMMUNITY)
                rights = ['portal.profile.self', 'portal.handle.self']
                if width == 320:
                    rights += ['portal.support.self', 'access.read']
                return ok(dict(community_id=COMMUNITY, name=club, description='', publication_state='UNCONFIGURED',
                               actions=[], grant=dict(state='NONE'), observation='UNKNOWN',
                               permitted_actions=[dict(command_id=r, resource_id=None) for r in rights]))
            if width == 320 and 'portal.projection' in path:
                assert q['input'] == dict(community_id=COMMUNITY)
                return ok(dict(tenant_id=A, community_id=COMMUNITY, subject_id='owner',
                               permitted_actions=['portal.support.self'], tickets=[
                                   dict(tenant_id=A, community_id=COMMUNITY, author_subject_id='owner',
                                        ticket_id=str(i), state=state, version=version)
                                   for i, (state, version) in enumerate([
                                       ('OPEN', 1) if club == CLUB else ('CLOSED', 3),
                                       ('OPEN', 4), ('ASSIGNED', 2), ('CLOSED', 5)])]))
            if width == 320 and 'access.projection' in path:
                return ok(dict(tenant_id=A, view='QUEUE', resource_id=None,
                               permitted_actions=['access.read'], counts=dict(pending=3)))
            if 'resource.read' in path or 'binding.list' in path:
                return ok(dict(items=[]))
            if 'custody.status' in path:
                return ok(dict(receipts=[]))
        errors.append((workspace['selected_project_id'], path, q.get('scope')))
        route.fulfill(status=403, json={})

    main = page.locator('main')

    def navigate(label):
        page.get_by_role('button', name=label, exact=True).click()
        expect(main.get_by_role('heading', level=1, name=label, exact=True)).to_be_visible()
        page.wait_for_load_state('networkidle')

    def row(name):
        return main.locator('.ft-project-name').filter(has_text=name)

    page.route('**/*', serve)
    try:
        page.goto(BASE)
        row(club).wait_for()
        expect(row(club)).to_contain_text('Карточка обновлена')
        expect(row(club)).to_contain_text('Бот подключён')
        if width == 320:
            expect(row(club)).to_contain_text('Заявки на рассмотрении · 3')
            expect(row(club)).to_contain_text('Мои обращения в списке · 4')
            expect(row(club)).to_contain_text(f'Из них новые · {1 if club == CLUB else 0}')
        else:
            expect(row(club)).not_to_contain_text('Заявки на рассмотрении')
            expect(row(club)).not_to_contain_text('Из них новые')
            expect(row(club)).not_to_contain_text('Мои обращения')
        expect(row(club)).to_be_in_viewport()
        assert not writes
        expect(row(DRAFT)).to_have_count(1)
        expect(main.locator('button.at-link:not(:has(.ft-project-name))').filter(has_text=DRAFT)).to_have_count(0)
        row(DRAFT).click()
        expect(main.get_by_role('heading', name=DRAFT, exact=True)).to_be_visible()
        activate = main.get_by_role('button', name='Активировать проект', exact=True)
        expect(activate).to_be_visible()
        expect(activate).to_be_enabled()
        manage = main.get_by_role('button', name='Управление проектом', exact=True)
        expect(manage).to_have_count(0)
        if main.get_by_role('button', name='Следующий шаг').count():
            errors.append('B: Следующий шаг')
        if main.get_by_role('progressbar').count():
            errors.append('B: progressbar')

        navigate('Профиль')
        try:
            expect(main).to_contain_text(DRAFT)
        except AssertionError:
            errors.append('B: missing draft name')
        if club in main.inner_text():
            errors.append('B: stale A link')
        controls = '.at-profile-details, [data-testid="profile-resume-project"], [data-testid="profile-view"]'
        if main.locator(controls).count():
            errors.append('B: stale profile controls')
        assert writes == [('switch', B)], writes

        navigate('Проекты')
        row(club).wait_for()
        expect(main.locator('button.at-link:not(:has(.ft-project-name))').filter(has_text=DRAFT)).to_have_count(0)
        assert writes == [('switch', B)], writes
        with page.expect_response(lambda r: 'FT.projects' in r.url and r.request.post_data_json['op'] == 'activate'):
            row(club).click()
        page.wait_for_load_state('networkidle')
        assert writes == [('switch', B), ('switch', A), ('activate', A)], writes
        expect(manage).to_be_visible()
        page.set_viewport_size(dict(width=width, height=590))
        field = main.get_by_label('Название группы', exact=True)
        expect(field).to_be_visible()
        box = field.bounding_box()
        nav = page.get_by_role('navigation').bounding_box()
        assert page.evaluate('window.scrollY') == 0
        assert box['y'] + box['height'] <= nav['y'], (width, box, nav)
        if len(club) > 18:
            title = main.locator('.ft-project-title summary')
            expect(title).to_contain_text(club)
            initial = title.bounding_box()['height']
            title.click()
            assert title.bounding_box()['height'] > initial
            assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
            title.click()
            expect(field).to_be_in_viewport(ratio=1)
        summary = main.locator('summary').filter(has_text='Статистика')
        expect(summary).to_contain_text('Проблемных — 2')
        summary.click()
        stats = main.get_by_test_id('project-statistics')
        expect(stats).to_contain_text('кроме отключённых) · 4')
        expect(stats).to_contain_text('Недостаточно прав · 1')
        expect(stats).to_contain_text('Проверка не подтверждена · 1')
        main.get_by_text('Лес · Недостаточно прав').click()
        expect(main.get_by_role('button', name='К подключению группы')).to_be_visible()
        summary.click()
        field.fill('Лесной клуб')
        manage.click()
        expect(main.get_by_role('heading', name=club, exact=True)).to_be_visible()
        expect(main.get_by_role('button', name='Команда', exact=True)).to_be_visible()
        before = len(reads)
        page.go_back()
        expect(manage).to_be_visible()
        expect(field).to_have_value('Лесной клуб')
        assert reads[before:] == [A], reads
        assert writes == [('switch', B), ('switch', A), ('activate', A)], writes
        before = len(reads)
        navigate('Проекты')
        expect(row(club)).to_be_visible()
        expect(manage).to_have_count(0)
        assert reads[before:] == [A], reads
        assert page.evaluate('window.scrollY') == 0
        assert writes == [('switch', B), ('switch', A), ('activate', A)], writes
        navigate('Профиль')
        expect(main.get_by_role('button', name=club, exact=True)).to_be_visible()
        before = len(reads)
        navigate('Проекты')
        expect(row(DRAFT)).to_contain_text('Черновик')
        assert A in reads[before:], reads
        assert writes == [('switch', B), ('switch', A), ('activate', A)], writes
        print(width, writes, errors)
        return errors
    finally:
        page.context.close()


if __name__ == '__main__':
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=which('chromium'))
        try:
            failures = {(width, name): check(browser, width, name)
                        for width in (320, 384) for name in (CLUB, CLUB + ' · ' + 'Я' * 90)}
            assert not any(failures.values()), failures
            print('PASS personal project switching and draft isolation')
        finally:
            browser.close()
