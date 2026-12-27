"""Run from apps/mini-app. Isolate screen contexts and intercept all network traffic."""
from pathlib import Path
from shutil import which
from subprocess import check_output
from playwright.sync_api import expect, sync_playwright


def bundle(screen, element):
    source = Path('src/screens', screen + '.tsx').read_text()
    source = source.replace('import { useHome } from "../state/homeContext";', """
const useHome=()=>({activeProjectId:'ft-project-a',activeProject:{presentation_role:'OWNER'},
  hasPermittedAction:(key:string)=>key==='access.read'});
""").replace('import { useSession } from "../state/sessionContext";',
             'const useSession=()=>({operatorUI:true});')
    source += """
import {createRoot} from 'react-dom/client';
import {LiveAnnouncerProvider} from '../components/LiveAnnouncer';
createRoot(document.querySelector('main')).render(<LiveAnnouncerProvider>
""" + element + '</LiveAnnouncerProvider>);'
    return check_output(['../../node_modules/.bin/esbuild', '--bundle', '--format=esm',
                         '--loader=tsx', '--loader:.css=empty', '--jsx=automatic'], cwd='src/screens', input=source.encode())


tenant = 'ft-project-a'
date = '2026-01-01T00:00:00Z'
filters = []


def serve(route):
    req = route.request
    if req.resource_type == 'document':
        return route.fulfill(content_type='text/html', body='<main></main><script type="module" src="/app.js"></script>')
    if req.url.endswith('/app.js'):
        return route.fulfill(content_type='text/javascript', body=script)
    if req.method != 'POST':
        return route.abort()
    q = req.post_data_json
    assert q['scope']['tenant_id'] == tenant
    data = q['input']
    if 'onboarding.projection' in req.url:
        assert data == dict(community_id='club', view='EDITOR')
        row = dict(id='submission', form_version=7, submitted_at=date, own=False)
        result = dict(view='EDITOR', editor=dict(community_id='club', capabilities=dict(can_publish=True),
                                                applications=dict(items=[row], card=None)))
    elif 'access.projection' in req.url:
        filters.append(data['state_filter'])
        row = dict(tenant_id=tenant, resource_id='room', state='PENDING', version=1, kind='JOIN',
                   created_at=date, updated_at=date, telegram_observation='UNKNOWN', history=[])
        result = dict(view='QUEUE', tenant_id=tenant, resource_id=None, state_filter=filters[-1],
                      permitted_actions=['request.decide'], metadata=dict(observed_at=date), items=[
                          dict(row, request_id='a', applicant_label='Alpha', allowed_actions=['CR-07.request.decide.v1']),
                          dict(row, request_id='b', applicant_label='Beta', allowed_actions=[])])
    elif 'moderation.effective.read' in req.url:
        assert data['subject_id'] == 'member' and data['resource_id'] == q['scope']['resource_id']
        result = dict(data, effective_state='RESTRICTED' if data['resource_id'] == 'one' else 'UNRESTRICTED',
                      explanation='hidden-detail')
    elif 'list' in req.url:
        result = dict(view='QUEUE', tenant_id=tenant, community_id='club', tickets=[], next_cursor=None)
    elif 'spaces.projection' in req.url:
        result = dict(tenant_id=tenant, community_id='club', target_subject_id='member',
                      selected_interests=[], spaces=[], grants=[])
    else:
        return route.abort()
    route.fulfill(json=dict(request_id=q['request_id'], result=result))


with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=which('chromium'))
    page = browser.new_page()
    page.set_default_timeout(3000)
    page.route('**/*', serve)
    errors = []
    page.on('pageerror', lambda e: errors.append(str(e)))
    script = bundle('OnboardingWorkspaceView', '<ApplicationReview tenant="ft-project-a" community="club" en={false}/>')
    page.goto('https://local.invalid/community')
    page.get_by_text('Открыть очередь').click()
    expect(page.locator('main')).to_contain_text('Анкета · v7')
    script = bundle('ParticipantDetails', """<ParticipantDetails tenant="ft-project-a" community="club" ru
        person={{subjectId:'member',resourceIds:new Map([[1,'one'],[2,'two']])}}/>""")
    page.goto('https://local.invalid/participants')
    expect(page.locator('main')).to_contain_text('Ресурс № 1 · Есть ограничения')
    expect(page.locator('main')).to_contain_text('Ресурс № 2 · Ограничений нет')
    expect(page.locator('main')).not_to_contain_text('hidden-detail')
    script = bundle('DecisionQueueView', '<DecisionQueueView/>')
    page.goto('https://local.invalid/queue')
    test = page.get_by_test_id
    expect(test('queue-item-b')).to_be_visible()
    page.locator('button').filter(has_text='Ручное рассмотрение').click()
    expect(test('queue-item-b')).to_have_count(0)
    expect(test('queue-item-a')).to_be_visible()
    assert filters == ['ALL', 'PENDING'], filters
    assert not errors, errors
    browser.close()
    print('F-17.01 F-22.08 F-15.11 OK')
