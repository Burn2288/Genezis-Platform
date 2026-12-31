"""Run inside apps/mini-app. Bundle only the scoped editor. All requests are intercepted."""
from pathlib import Path
from shutil import which, copytree
from subprocess import run
from tempfile import TemporaryDirectory
from urllib.parse import urlparse
from playwright.sync_api import expect, sync_playwright

with TemporaryDirectory(dir=Path.cwd()) as tmp, sync_playwright() as pw:
    root = Path(tmp)
    copytree('src',root/'src')
    for source, component in [('components/CommandGroups','Editor'),('state/sessionContext','SessionContext'),('state/homeContext','HomeStateContext')]:
        with (root/('src/'+source+'.tsx')).open('a') as f:
            f.write(f"\nexport {{ {component} }};\n")
    entry = root/'entry.tsx'
    entry.write_text("""
import {createRoot} from 'react-dom/client';
import {Editor} from './src/components/CommandGroups';
import {SessionContext} from './src/state/sessionContext';
import {HomeStateContext} from './src/state/homeContext';
createRoot(document.getElementById('root')!).render(
 <HomeStateContext.Provider value={{}}><SessionContext.Provider value={{subjectId:"fixture"}}>
 <Editor target={{project_id:'p',resource_id:'r',binding_id:'b'}} groupLabel="Test" bot="123" scope="fixture" observable={false}/>
 </SessionContext.Provider></HomeStateContext.Provider>);
""")
    run(['node_modules/.bin/esbuild', str(entry), '--bundle','--jsx=automatic','--format=esm',
         '--outfile='+str(root/'app.js')],check=True)
    browser = pw.chromium.launch(executable_path=which('chromium'))
    page = browser.new_page(viewport={'width':390,'height':844})
    page.context.add_cookies([dict(name='genezis_csrf',value='fixture',url='https://local.invalid')])
    page.set_default_timeout(3500)
    errors, calls = [], []
    page.on('pageerror',lambda e:errors.append(str(e)))
    items = [dict(name=n, enabled=False, version=0, custom=False, rules=None, last=None)
             for n in 'ban unban mute unmute warn unwarn warns kick del info rules help report admins stats pin unpin'.split()]
    def serve(route):
        path = urlparse(route.request.url).path
        if path == '/app/':
            return route.fulfill(content_type='text/html',body='<div id="root"></div><script type="module" src="/app.js"></script>')
        if path == '/app.js':
            return route.fulfill(path=root/'app.js')
        if path.endswith('ranks.read.v1'):
            return route.fulfill(json=dict(correlation_id='test',result=dict(groups=[dict(id='r')],templates=[])))
        if path != '/v2/contracts/FT.commands.v1':
            return route.abort()
        q = route.request.post_data_json
        assert (q['project_id'],q['resource_id'],q['binding_id'])==('p','r','b')
        calls.append(q['op'])
        if q['op']!='list':
            item = next(i for i in items if i['name']=='help')
            assert q['name']=='builtin:help' and q['expected_version']==item['version']
            item.update(enabled=q['op']=='enable',version=item['version']+1)
        route.fulfill(json=dict(correlation_id='test',result=dict(project_id='p',resource_id='r',binding_id='b',
            commands=[],history=[],operations=[],catalog=dict(items=items,reports=[]))))
    page.route('**/*',serve)
    page.goto('https://local.invalid/app/')
    switch = page.get_by_role('switch',name='/help',exact=True)
    try:
        expect(switch).to_have_attribute('aria-checked','false',timeout=3500)
        switch.click()
        expect(switch).to_have_attribute('aria-checked','true')
        page.reload()
        expect(switch).to_have_attribute('aria-checked','true')
        switch.click()
        expect(switch).to_have_attribute('aria-checked','false')
        assert calls==['list','enable','list','list','disable','list'] and not errors
        print('PASS group catalog toggle, persisted read, reload, disable')
    finally:
        print(errors,calls)
        browser.close()
