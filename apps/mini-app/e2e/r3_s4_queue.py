"""Local Chromium only. Exercise the actual request card and CR-07 client."""
from pathlib import Path
from shutil import which
from subprocess import run
from tempfile import TemporaryDirectory
from playwright.sync_api import sync_playwright, expect

with TemporaryDirectory() as directory, sync_playwright() as pw:
    target = Path(directory) / 'check.js'
    run(['node_modules/.bin/esbuild', '--bundle', '--format=esm', '--loader=tsx',
         '--jsx=automatic', '--outfile=' + str(target)], check=True, input=b"""
import { createRoot } from "react-dom/client";
import { LiveAnnouncerProvider } from "./src/components/LiveAnnouncer";
import { AccessRequestDetailCard } from "./src/screens/AccessRequestDetailCard";
const state = location.pathname === '/override' ? 'DECLINED' : 'PENDING';
const allowed_actions = location.pathname === '/readonly' ? [] :
  [state === 'PENDING' ? 'CR-07.request.decide.v1' : 'CR-07.request.override.v1'];
const item = {tenant_id:'tenant', resource_id:'resource', request_id:'request', version:3,
  state, kind:'JOIN', allowed_actions, applicant_label:'Applicant', history:[{seq:1,version_after:1,action:'MANUAL_REQUEST',to_state:'PENDING',
    created_at:'2026-01-01T00:00:00Z',actor_role_label:'APPLICANT',reason:'history-text'}],
  created_at:'2026-01-01T00:00:00Z', updated_at:'2026-01-01T00:00:00Z',
  telegram_observation:'UNKNOWN', source_summary:'Source: answer'};
createRoot(document.querySelector('main')).render(<LiveAnnouncerProvider>
  <AccessRequestDetailCard tenantId="tenant" item={item}
    onMutated={()=>document.title='mutated'} onReloadLatest={()=>document.title='reload'}/>
</LiveAnnouncerProvider>);
""")
    browser = pw.chromium.launch(executable_path=which('chromium'))
    page = browser.new_page(viewport={'width': 320, 'height': 740})
    page.set_default_timeout(3000)
    writes = []
    errors = []
    page.on('pageerror', lambda error: errors.append(str(error)))
    page.on('dialog', lambda dialog: dialog.accept())

    def serve(route):
        req = route.request
        if req.resource_type == 'document':
            return route.fulfill(content_type='text/html', body='<main></main><script type="module" src="/check.js"></script>')
        if req.url.endswith('/check.js'):
            return route.fulfill(path=target, content_type='text/javascript')
        if req.method != 'POST':
            return route.abort()
        body = req.post_data_json
        writes.append((req.url, body))
        version = 3 if page.url.endswith('/stale') else 4
        route.fulfill(json=dict(request_id=body['request_id'], result=dict(
            request_id='request', decision=body['input']['decision'], version=version, operation_id='operation')))

    page.route('**/*', serve)
    test = page.get_by_test_id
    for case in ('readonly', 'approve', 'decline', 'override', 'stale'):
        page.goto('https://local.invalid/' + case)
        assert not errors, errors
        expect(test('queue-detail-card')).to_contain_text('answer')
        expect(test('queue-history-entry-1')).to_contain_text('history-text')
        if case == 'readonly':
            expect(test('queue-decide-section')).to_have_count(0)
            expect(test('queue-override-panel')).to_have_count(0)
            continue
        action = 'approve' if case == 'stale' else case
        prefix = 'queue-' + action + '-'
        if action != 'override':
            test(prefix + 'open').click()
        if action != 'approve':
            expect(test(prefix + 'confirm')).to_be_disabled()
        test(prefix + 'reason').fill('reason')
        test(prefix + 'confirm').click()
        expect(page).to_have_title('reload' if case == 'stale' else 'mutated')
        url, body = writes[-1]
        command = 'override' if action == 'override' else 'decide'
        assert url.endswith('CR-07.request.' + command + '.v1')
        assert body['expected_version'] == 3 and body['scope']['tenant_id'] == 'tenant'
        assert body['input']['reason'] == 'reason' and body['input']['request_id'] == 'request'
        assert body['input']['decision'] == ('DECLINE' if action == 'decline' else 'APPROVE')
    assert len(writes) == 4 and not errors, errors
    browser.close()
    print('PASS CR-07 permissions, reason, approve, decline, override and stale response')
