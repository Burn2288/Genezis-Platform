"""Run from apps/mini-app after npm run build. Local Chromium, intercepted API only."""
from shutil import which
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright

BASE = 'https://local.invalid/app/'
TENANT = 'personal-78'
COMMUNITY = 'book-club-23'
RULES = 'Клуб\n\nДобро пожаловать\n\nКак вы нас нашли?\n\nУважайте друг друга.'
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
            if mode == 'wrong-project' and q['scope']['kind'] == 'TENANT':
                return ok(dict(subject_id=actor, projects=[], active_project_id='wrong',
                               active_community_id=COMMUNITY))
            projects = [] if mode == 'empty' else [dict(
                project_id=TENANT, name='Книжный клуб', version=2, state='ACTIVE',
                community_id=COMMUNITY, presentation_role=role, default_locale='ru')]
            return ok(dict(subject_id='other' if mode == 'foreign' else actor, projects=projects,
                           diagnostics_permitted=mode == 'diagnostics',
                           active_project_id=TENANT if projects else None,
                           active_community_id=COMMUNITY if projects else None))
        if 'CR-13.submission.' in path:
            assert role == 'MEMBER' and q['scope'] == dict(SCOPE, community_id=COMMUNITY)
            assert q['idempotency_key'] and q['expected_version'] == attempt['version']
            assert q['input']['submission_id'] == attempt['submission_id']
            deleting = path.endswith('submission.delete.v1')
            assert deleting or path.endswith('submission.correct.v1')
            if deleting:
                assert 'answer' not in q['input']
                attempt.update(answer=None, deletion_state='DELETION_PENDING', state='DELETION_PENDING')
            else:
                assert q['input']['answer'] == dict(choice_id='other', other_text='Книжная ярмарка')
                attempt.update(answer=q['input']['answer'])
            attempt['version'] += 1
            controls = attempt['source_controls']
            controls.update(version=attempt['version'], can_delete=not deleting, can_correct=not deleting)
            controls['history'].insert(0, dict(action='DELETE' if deleting else 'CORRECT',
                                              version=attempt['version'], at='2026-02-01T12:00:00Z'))
            return ok(dict(submission_id=attempt['submission_id'], correction_id='fixture',
                           version=attempt['version'], state='DELETION_PENDING' if deleting else 'CORRECTED'))
        assert q['scope'] == SCOPE, q
        data = q['input']
        if 'home.read' in path:
            assert data == dict(community_id=COMMUNITY)
            # Even a projected administrative command must not expose staff UI to applicants.
            rights = ['CR-04.form.versions.list.v1', 'CR-01.settings.update.v1', 'access.read']
            if mode == 'decision-only':
                rights = ['CR-07.request.decide.v1']
            return ok(dict(community_id='unrelated' if mode == 'mismatch' else COMMUNITY,
                           name='Читатели', description='Читаем вместе',
                           publication_state='UNCONFIGURED' if mode == 'unpublished' else 'PUBLISHED',
                           rules=dict(form_id='form', rules_text=RULES, rules_version=2, locale='ru', locale_fallback=False), rules_version=2,
                           actions=[] if mode == 'denied' else ['RESUME' if attempt['submission_id'] else 'START'],
                           onboarding=attempt, grant=dict(state='NONE'), observation='UNKNOWN',
                           permitted_actions=[dict(command_id=c, resource_id=None) for c in rights]))
        calls.append(path.split('/')[-1])
        if 'onboarding.projection' in path:
            assert data == dict(view='SELF', community_id=COMMUNITY)
            if mode == 'forbidden':
                return route.fulfill(status=403, json={})
            if role == 'MEMBER' and attempt['state'] == 'SUBMITTED':
                attempt.setdefault('source_controls', dict(version=attempt['version'], history=[],
                    can_correct=True, can_delete=True, choices=[
                        dict(choice_id='friend', kind='KNOWN', label='От друзей'),
                        dict(choice_id='other', kind='OTHER', label='Другое')]))
            return ok(dict(view='SELF', self=attempt))
        if 'onboarding.start' in path or 'onboarding.resume' in path:
            assert data == dict(community_id=COMMUNITY)
            assert q['expected_version'] == (attempt['version'] or 1)
            attempt.update(state='IN_PROGRESS', submission_id='submission', form_version=3,
                           version=attempt['version'] or 1, form_id='form', rules_version=2)
            return ok(attempt)
        if 'form.read' in path:
            assert data == dict(submission_id='submission')
            return ok(dict(form_id='form', version=3, rules_text=RULES,
                           choices=[dict(choice_id='friend', label='От друзей', kind='KNOWN'),
                                    dict(choice_id='other', label='Другое', kind='OTHER')]))
        if 'draft.save' in path or 'source.submit' in path:
            assert data['submission_id'] == 'submission' and data['form_version'] == 3
            assert data['answer']['choice_id'] == 'friend' and q['expected_version'] == attempt['version']
            if 'source.submit' in path:
                assert data['accepted_rules'] and data['rules_version'] == 2
                assert data['answer'] == dict(choice_id='friend', other_text=None)
                attempt.update(attribution=dict(observed_synthetic=role == 'MEMBER',
                               observed_invite='private-route', campaign_id='private-campaign'))
                attempt.update(state='SUBMITTED', join_status=dict(state='PENDING'),
                               decision_reason='private-note', decision_history=[dict(actor_subject_id='reviewer-id')])
            attempt.update(version=attempt['version'] + 1, answer=data['answer'])
            return ok(attempt)
        errors.append(path)
        route.fulfill(status=403, json={})

    page.route('**/*', serve)

    def button(label):
        return page.get_by_role('button', name=label, exact=True)

    def private_only():
        for label in ('Настройки анкеты', 'Настройки проекта', 'Команда', 'Проверка проекта', 'Заявки'):
            expect(button(label)).to_have_count(0)
        expect(page.locator('select')).to_have_count(0)
        assert 'comm-' not in page.locator('main').inner_text()

    for role in ('MEMBER', 'APPLICANT'):
        actor, mode = role.lower(), 'normal'
        attempt = dict(submission_id=None, version=None, state='NOT_STARTED', accepted_rules=False)
        if role == 'MEMBER':
            attempt.update(submission_id='submission', version=4, state='IN_PROGRESS',
                           form_id='form', form_version=3, rules_version=2)
        page.goto(BASE)
        button('Книжный клуб').click()
        expect(button('Моя анкета')).to_be_visible()
        private_only()
        button('Сообщество').click()
        page.get_by_text('Уважайте друг друга.').wait_for()
        private_only()
        button('Моя анкета').click()
        button('Начать анкету' if role == 'APPLICANT' else 'Продолжить анкету').click()
        page.get_by_label('Другое').check()
        other = page.get_by_label('Уточните ответ')
        assert other.bounding_box()['width'] >= 220
        for label in ('От друзей', 'Другое', 'Принимаю правила сообщества'):
            control = page.get_by_label(label)
            box = control.bounding_box()
            row = control.locator('..').bounding_box()
            assert box['width'] == box['height'] == 22
            assert row['height'] >= 48 and 0 <= box['x'] - row['x'] <= 12
        assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
        page.get_by_text('От друзей', exact=True).click()
        expect(page.get_by_label('От друзей')).to_be_checked()
        button('Сохранить черновик').click()
        page.get_by_text('Черновик сохранён.').wait_for()
        page.get_by_label('Принимаю правила сообщества').check()
        button('Отправить анкету').click()
        page.get_by_text('Анкета отправлена.').wait_for()
        page.get_by_text('Заявка на рассмотрении.').wait_for()
        source = page.get_by_test_id('submitted-source')
        expect(source).to_contain_text('Ваш ответ · От друзей')
        expect(source).to_contain_text('Анкета на момент отправки №3')
        expect(source).to_contain_text('Сведений о приглашении нет.' if role == 'MEMBER'
                                       else 'Зафиксирован переход по приглашению.')
        assert 'private-route' not in page.content() and 'private-campaign' not in page.content()
        attempt['join_status'] = dict(state='APPROVED', operation='QUEUED', observation='UNKNOWN')
        button('Обновить статус').click()
        page.get_by_text('Заявка одобрена.').wait_for()
        page.get_by_text('Участие в Telegram пока не подтверждено.').wait_for()
        attempt['join_status'] = dict(state='DECLINED', reason='Уточните данные')
        button('Обновить статус').click()
        page.get_by_text('Причина · Уточните данные').wait_for()
        del attempt['join_status']
        attempt['decision_state'] = 'APPROVED'
        button('Обновить статус').click()
        page.get_by_text('Статус заявки пока недоступен.').wait_for()
        for hidden in ('private-note', 'reviewer-id', 'Уточните данные', 'Заявка одобрена.'):
            assert hidden not in page.locator('main').inner_text()
        private_only()
        if role == 'MEMBER':
            button('Исправить источник').click()
            page.get_by_label('Другое', exact=True).check()
            expect(button('Сохранить исправление')).to_be_disabled()
            page.get_by_label('Уточните ответ').fill('Книжная ярмарка')
            button('Сохранить исправление').click()
            expect(page.get_by_text('Ваш ответ · Другое', exact=True)).to_be_visible()
            button('Удалить ответ').click()
            button('Отмена').click()
            assert attempt['answer']['other_text'] == 'Книжная ярмарка'
            button('Удалить ответ').click()
            button('Подтвердить удаление').click()
            expect(page.get_by_text('Удаление запрошено. Ответ скрыт.')).to_be_visible()
            page.get_by_text('История корректировок').click()
            expect(page.get_by_text('Ответ исправлен · v', exact=False)).to_be_visible()
            expect(page.get_by_text('Запрошено удаление · v', exact=False)).to_be_visible()
            assert len(attempt['source_controls']['history']) == 2
            assert 'Книжная ярмарка' not in page.content()
        else:
            expect(button('Удалить ответ')).to_have_count(0)
        for path in ('forms', 'setup', 'team', 'diagnostics'):
            page.goto(BASE + path)
            page.get_by_text('Раздел пока недоступен', exact=False).wait_for()
            private_only()

    previous = calls[:]
    for mode in ('empty', 'foreign', 'mismatch'):
        for path in ('community', 'onboarding'):
            page.goto(BASE + path)
            button('К проектам').wait_for()
            expect(page.get_by_text('Читаем вместе')).to_have_count(0)
    assert calls == previous
    attempt = dict(submission_id=None, version=None, state='NOT_STARTED')
    mode = 'denied'
    page.goto(BASE + 'onboarding')
    page.get_by_text('Сейчас заполнение анкеты недоступно.').wait_for()
    mode = 'forbidden'
    page.reload()
    page.get_by_role('alert').wait_for()
    expect(button('Начать анкету')).to_have_count(0)
    actor, role, mode = 'owner', 'OWNER', 'decision-only'
    page.goto(BASE + 'workspace')
    expect(button('Настройки проекта')).to_be_visible()
    expect(button('Проверка проекта')).to_have_count(0)
    expect(button('Заявки')).to_have_count(0)
    expect(button('Пространства')).to_have_count(0)
    mode = 'unpublished'
    prior = calls.copy()
    page.goto(BASE + 'onboarding')
    expect(button('Настроить форму')).to_be_visible()
    assert calls == prior
    mode = 'diagnostics'
    page.goto(BASE + 'workspace')
    expect(button('Проверка проекта')).to_be_visible()
    expect(button('Заявки')).to_be_visible()
    mode = 'normal'
    page.goto(BASE + 'workspace')
    expect(button('Настройки проекта')).to_be_visible()
    expect(button('Моя анкета')).to_be_visible()
    expect(button('Настройки анкеты')).to_be_visible()
    # A mismatched project response must hide previously available actions.
    button('Проекты').click()
    mode = 'wrong-project'
    button('Книжный клуб Открыть сообщество').click()
    expect(button('Повторить попытку')).to_be_visible()
    private_only()
    mode = 'normal'
    button('Повторить попытку').click()
    expect(button('Настройки анкеты')).to_be_visible()
    button('Сообщество').click()
    page.get_by_text('Читаем вместе').wait_for()
    expect(button('Настройки анкеты')).to_be_visible()
    actor, role, mode = 'new-member', 'MEMBER', 'empty'
    page.evaluate("document.dispatchEvent(new Event('visibilitychange'))")
    button('К проектам').wait_for()
    expect(page.get_by_text('Читаем вместе')).to_have_count(0)
    private_only()
    assert not errors, errors
    print('PASS MEMBER, APPLICANT, OWNER, missing/foreign context, access denied, save and submit')
    browser.close()
