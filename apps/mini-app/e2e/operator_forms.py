"""Run after npm run build. Only local Chromium fixtures are used."""
from shutil import which
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright

BASE = 'https://local.invalid/app/'
COMMUNITY, FORM = 'fixture-community', 'fixture-form'
TEXT = dict(ru=['Книжный клуб', 'Добро пожаловать', 'Как вы нас нашли?', 'Уважайте друг друга.'],
            en=['Book club', 'Welcome', 'How did you find us?', 'Be kind.'])


def check(browser, width, height):
    personal = width == 384
    PROJECT = 'ft-project-78' if personal else 'fixture-project'
    SCOPE = dict(kind='TENANT', tenant_id=PROJECT)
    target = 5 if personal else 3
    confirmations = []
    page = browser.new_page(locale='ru-RU', viewport=dict(width=width, height=height))
    page.context.add_cookies([dict(name='genezis_csrf', value='fixture', url=BASE)])
    page.set_default_timeout(5000)
    errors, drafts = [], []
    page.on('pageerror', lambda e: errors.append(str(e)))
    writable = True
    missing = True
    foreign = False
    reads = []
    published = []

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
            return ok(dict(subject_id='actor', session_id='session', role='member', purpose='STANDARD',
                           version=1, capability_version=1))
        if 'FT.platform.admin' in path:
            return ok(dict(subject_id='actor', global_owner=False, rights=[], spaces=[dict(kind='personal')]))
        if 'preferences.read' in path:
            return route.fulfill(status=403, json={})
        if 'FT.projects' in path:
            return ok(dict(version=0, selected_project_id=None, projects=[]))
        if 'home.context' in path:
            summary = dict(project_id=PROJECT, name='Клуб', state='ACTIVE', version=1,
                           community_id=COMMUNITY, presentation_role='OWNER', default_locale='ru')
            return ok(dict(subject_id='actor', projects=[summary], active_project_id=PROJECT,
                           active_community_id='foreign' if foreign else COMMUNITY))

        q = route.request.post_data_json
        if 'FT.connection' in path:
            assert personal and q['command_id'] == 'CR-04.form.publish.v1'
            request = q['request']
            assert request['scope'] == SCOPE and request['expected_version'] == 4
            assert request['input']['form_id'] == FORM and request['input']['community_id'] == COMMUNITY
            assert 'security_references' not in request
            if q['op'] == 'confirm':
                confirmations.append(request)
                if len(confirmations) == 1:
                    return route.fulfill(status=403, json={})
                return ok(dict(challenge_id='test', enrolling=True, expires_at=4070908800))
            assert q['op'] == 'prove' and q['challenge_id'] == 'test' and q['signature']
            assert request == confirmations[-1]
            return ok(dict(proof_id='fixture-proof', expires_at=4070908800))
        if personal and 'assurance.' in path:
            errors.append(path)
            return route.fulfill(status=503, json={})
        assert q['scope'] == SCOPE
        data = q['input']
        if 'home.read' in path:
            rights = ['CR-04.form.versions.list.v1']
            if published and writable:
                rights.append('CR-04.form.publish.v1')
            return ok(dict(community_id=COMMUNITY, name='Клуб', description='', publication_state='PUBLISHED' if published else 'UNCONFIGURED',
                           grant=dict(state='NONE'), actions=[], observation='UNKNOWN',
                           permitted_actions=[dict(command_id=r, resource_id=None) for r in rights]))
        if 'onboarding.projection' in path:
            selected = data.get('submission_id')
            assert selected is None or (selected == 'previous' and published and writable)
            assert data == dict(community_id=COMMUNITY, view='EDITOR', **({'submission_id': selected} if selected else {}))
            old = dict(id='previous', form_version=1, submitted_at='2026-12-12T08:00:00Z', own=True)
            card = dict(old, rules_version=1, accepted_rules=True, answer=dict(
                question='Откуда вы узнали о клубе?', label='От друзей', other=None)) if selected else None
            reads.append(data)
            if missing:
                return route.fulfill(status=404, json=dict(code='NOT_FOUND'))
            return ok(dict(view='EDITOR', editor=dict(
                community_id=COMMUNITY, community_version=1, active_form_id=FORM if drafts else None,
                active_draft_version=None if published else len(drafts) or None,
                current_published_version=target if published else None, current_rules_version=1 if published else None,
                applications=dict(items=[old] if published and writable else [], card=card),
                capabilities=dict(can_draft=writable, can_preview=True, can_list_versions=True, can_publish=writable))))
        if 'form.draft.save' in path:
            assert writable and route.request.headers['x-csrf-token'] == 'fixture'
            assert data['community_id'] == COMMUNITY and q['expected_version'] == max(1, len(drafts))
            assert data['write_mode'] == ('UPDATE' if drafts else 'CREATE')
            if not drafts:
                assert data['rules_i18n'] == {k: '\n\n'.join(v) for k, v in TEXT.items()}
            assert data['rules_text'] == data['rules_i18n']['ru']
            drafts.append(data)
            return ok(dict(form_id=FORM, version=len(drafts), write_mode=data['write_mode'], state='DRAFT'))
        if 'assurance.browser.start' in path:
            assert data['intent_command_id'] == 'CR-04.form.publish.v1' and data['intent_target_id'] == FORM
            return ok(dict(authorization_url=BASE + '?handoff_id=test&state_nonce=test&browser_receipt_id=test',
                           version=1))
        if 'assurance.browser.complete' in path:
            return ok(dict(challenge_id='test', factor_receipt_id='test'))
        if 'assurance.establish' in path:
            assert data['intent_target_id'] == FORM and data['intent_command_id'] == 'CR-04.form.publish.v1'
            if width == 320:
                return ok(dict(reference_id='fixture-proof', approval_status='PENDING', state='ACTIVE',
                               intent_id='fixture-intent', approval_id='request', expires_at='2099-01-01T00:00:00Z'))
            return ok(dict(reference_id='fixture-proof', approval_status='NOT_REQUIRED', state='ACTIVE',
                           intent_id='fixture-intent', expires_at='2099-01-01T00:00:00Z', next_action='PROCEED'))
        if 'assurance.read' in path:
            assert data == dict(reference_id='request')
            return ok(dict(reference_id='request', record_kind='APPROVAL', state='APPROVED',
                           binding=dict(intent_id='fixture-intent')))
        if 'form.publish' in path:
            assert writable and not published and q['security_references'] == dict(proof_id='fixture-proof')
            assert q['expected_version'] == target - 1 and data['form_id'] == FORM and data['community_id'] == COMMUNITY
            assert data['rules_i18n'] == drafts[-1]['rules_i18n'] and data['choices'] == drafts[-1]['choices']
            if personal:
                assert q == dict(confirmations[-1], security_references=dict(proof_id='fixture-proof'))
                assert all(data['rules_i18n'][lang] for lang in ('ru', 'en'))
            published.append(data)
            return ok(dict(form_id=FORM, version=target))
        if 'form.versions.list' in path:
            assert drafts and data['form_id'] == FORM
            latest = target if published else len(drafts)
            versions = [dict(version=latest, state='PUBLISHED' if published else 'DRAFT', published_at=None)]
            if published:
                versions.append(dict(version=1, state='RETIRED', published_at=None))
            return ok(dict(form_id=FORM, next_after_version=None, versions=versions))
        if 'form.preview' in path:
            assert data['form_id'] == FORM
            draft = published[0] if published and data['form_version'] == target else drafts[data['form_version'] - 1]
            return ok(dict(form_id=FORM, version=data['form_version'], locale='ru', locale_fallback=False,
                           choices=draft['choices'], rules_i18n=draft['rules_i18n'], rules_text=draft['rules_text']))
        errors.append(path)
        route.fulfill(status=403, json={})

    page.route('**/*', serve)
    test = page.get_by_test_id

    def click(name):
        page.get_by_role('button', name=name, exact=True).click()

    def fits():
        assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
        text = page.locator('main').inner_text()
        for internal in ('comm-gamma', 'comm-alpha', FORM, 'CR-04', 'UNCONFIGURED', 'DRAFT',
                         'choice_id', 'form.draft', 'form.publish', 'Step-Up', 'UNKNOWN', 'OTHER'):
            assert internal not in text, internal

    page.goto(BASE + 'forms')
    expect(test('form-config-error')).to_be_visible()
    fits()
    missing = False
    click('Повторить')
    expect(test('form-config-empty')).to_be_visible()
    fits()
    click('Создать анкету')
    expect(test('form-editor-heading-ru')).to_be_visible()
    expect(test('form-editor-validation-errors')).to_have_count(0)
    fits()

    def invalid(field, message):
        test('form-editor-save-btn').click()
        control = test('form-editor-' + field)
        hint = test('form-editor-validation-errors')
        expect(control).to_be_focused()
        expect(control).to_be_in_viewport()
        expect(hint).to_have_count(1)
        expect(hint).to_be_in_viewport()
        expect(hint).to_contain_text(message)
        expect(control).to_have_attribute('aria-describedby', hint.get_attribute('id'))
        assert hint.bounding_box()['height'] < 80
        assert not drafts
        fits()

    before = test('form-editor-form').bounding_box()['height']
    invalid('heading-ru', 'Введите заголовок')
    after = test('form-editor-form').bounding_box()['height']
    assert after - before < 80
    print('Validation height', width, before, after)
    test('form-editor-heading-ru').fill('я' * 101)
    invalid('heading-ru', '100')
    for language in ('ru', 'en'):
        if language == 'en':
            invalid('heading-en', 'Введите заголовок')
        for field, value in zip(('heading', 'intro', 'question', 'rules'), TEXT[language]):
            test(f'form-editor-{field}-{language}').fill(value)
        fits()
    click('Русский')
    test('form-editor-question-ru').fill('')
    click('English')
    invalid('question-ru', 'Введите вопрос')
    test('form-editor-question-ru').fill(TEXT['ru'][2])
    click('English')
    expect(test('form-editor-rules-en')).to_have_value(TEXT['en'][3])
    click('Ответы')
    test('form-editor-add-choice').click()
    test('form-editor-choice-ru-3').fill('От друзей')
    click('Русский')
    invalid('choice-en-3', 'английский перевод')
    test('form-editor-choice-en-3').fill('Friends')
    expect(test('form-editor-validation-errors')).to_have_count(0)
    test('form-editor-choice-up-3').click()
    expect(test('form-editor-choice-ru-2')).to_have_value('От друзей')
    test('form-editor-choice-remove-2').click()
    fits()
    test('form-editor-save-btn').click()
    expect(test('form-editor-save-success')).to_be_visible()
    click('Версии и публикация')
    expect(test('form-publish-confirm-btn')).to_be_disabled()
    fits()
    test('form-preview-btn-v1').click()
    dialog = test('form-preview-dialog')
    expect(dialog).to_contain_text('Книжный клуб')
    test('form-preview-locale-en').click()
    expect(dialog).to_contain_text('Book club')
    fits()
    page.keyboard.press('Escape')
    click('Анкета')
    click('Русский')
    test('form-editor-heading-ru').fill('Читатели')
    test('form-config-refresh-btn').click()
    expect(test('form-discard')).to_be_visible()
    fits()
    click('Продолжить редактирование')
    expect(test('form-editor-heading-ru')).to_have_value('Читатели')
    click('Профиль')
    expect(test('form-discard')).to_be_visible()
    page.keyboard.press('Escape')
    expect(test('form-editor-heading-ru')).to_have_value('Читатели')
    test('form-config-refresh-btn').click()
    click('Сбросить правки')
    expect(test('form-editor-heading-ru')).to_have_value('Книжный клуб')
    assert len(drafts) == 1
    test('form-editor-heading-ru').fill('Читатели')
    click('Версии и публикация')
    expect(page.get_by_text('Чтобы опубликовать анкету', exact=False)).to_be_visible()
    expect(test('form-publish-stepup-start-btn')).to_have_count(0)
    click('Анкета')
    expect(test('form-editor-heading-ru')).to_have_value('Читатели')
    test('form-editor-save-btn').click()
    expect(test('form-editor-save-success')).to_contain_text('№2')
    assert len(drafts) == 2
    if personal:
        for version, title in [(3, 'Книголюбы'), (4, 'Читатели')]:
            test('form-editor-heading-ru').fill(title)
            test('form-editor-save-btn').click()
            expect(test('form-editor-save-success')).to_contain_text(f'№{version}')
    click('Версии и публикация')
    expect(test(f'form-preview-btn-v{target - 1}')).to_be_visible()
    test('form-publish-stepup-start-btn').click()
    if personal:
        expect(test('form-publish-stepup-panel')).to_contain_text('Не удалось подтвердить')
        expect(test('form-publish-confirm-btn')).to_be_disabled()
        assert not published
        click('Подтвердить публикацию')
        click('Привязать устройство и подтвердить')
        assert len(confirmations) == 2
    if width == 320:
        expect(test('form-publish-confirm-btn')).to_be_disabled()
        click('Проверить решение')
    expect(test('form-publish-confirm-btn')).to_be_enabled()
    fits()
    assert 'fixture-proof' not in page.locator('main').inner_text()
    assert not published
    test('form-publish-confirm-btn').click()
    expect(page.get_by_text(f'Опубликовано №{target}', exact=True)).to_be_visible()
    click('Версии и публикация')
    expect(test(f'form-preview-btn-v{target}')).to_be_visible()
    archive = page.get_by_label('Только архивные версии')
    archive.check()
    expect(test(f'form-preview-btn-v{target}')).to_have_count(0)
    expect(test('form-version-state-v1')).to_contain_text('В архиве')
    test('form-preview-btn-v1').click()
    expect(dialog).to_contain_text('Книжный клуб')
    page.keyboard.press('Escape')
    archive.uncheck()
    expect(test(f'form-preview-btn-v{target}')).to_be_visible()
    assert len(published) == 1
    if personal:
        page.goto(BASE + 'community')
        click('Открыть очередь')
        page.get_by_role('button', name='Моя анкета · v1', exact=False).click()
        expect(page.get_by_text('Ответ сохранён в исходном виде.', exact=False)).to_be_visible()
        expect(page.get_by_text('От друзей', exact=True)).to_be_visible()
        page.goto(BASE + 'forms')
    writable = False
    page.reload()
    expect(test('form-editor-heading-ru')).to_have_value('Читатели')
    expect(test('form-editor-save-btn')).to_be_disabled()
    click('Версии и публикация')
    expect(test('form-publish-forbidden-notice')).to_be_visible()
    fits()
    published.clear()
    drafts.clear()
    page.reload()
    expect(test('form-config-empty')).to_be_visible()
    expect(page.get_by_role('button', name='Создать анкету')).to_have_count(0)
    previous = len(reads)
    foreign = True
    page.reload()
    expect(page.locator('main')).to_contain_text('Раздел пока недоступен')
    assert len(reads) == previous
    assert not errors, errors
    page.context.close()
    print('PASS forms', width, height)


with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=which('chromium'))
    for size in [(384, 590), (320, 740), (1366, 900)]:
        check(browser, *size)
    browser.close()
