from pathlib import Path
import sys,json,os
from playwright.sync_api import sync_playwright
base=Path(__file__).resolve().parent
root=Path('GENEZIS-R5.2')
demo=root/'demo'
out=root/'shots'
for d in [demo,out]:d.mkdir(exist_ok=True,parents=True)
def read(f):return (base/f).read_text(encoding='utf8')
globalcss=next((base.parents[2]/'apps/mini-app/dist/assets').glob('*.css')).read_text(encoding='utf8')
css='\n'.join(read(s+'.css') for s in ('base','s1','s2','s5','final'))
js='\n'.join(read(s+'.js') for s in ('s1','chart','s2','s5'))
js=js.replace('class="adm52 adm52-', 'class="polish adm52 adm52-').replace('Активные пользователи по дням','Активные по дням').replace('"Новые","Новые пользователи"','"Новые пользователи","Новые пользователи"').replace('"Участники","Участники сообществ"','"Участники сообществ","Участники сообществ"').replace('"Обращения","Открытые обращения"','"Открытые обращения","Открытые обращения"').replace('Активные за 7 дней','Активные пользователи · 7 дней').replace('["1 284","Активные",','["1 284","Активные пользователи",').replace('Вступили / вышли','<span style=color:var(--accent)>Вступили</span> / <span style=color:#ffa88d>вышли</span>')
modes={**{'admin'+v:('admin',v,'admin') for v in 'ABC'},**{'user'+v:('user',v,'new') for v in 'ABC'},'noSeries':('admin','A','none'),**{m:('user','B',m) for m in ['flow','net','negative','active','quiet','empty','invite']}}
with sync_playwright() as pw:
 b=pw.chromium.launch(executable_path=os.environ.get('FT_BROWSER'))
 p=b.new_page()
 p.route('https://**/*',lambda r:r.abort())
 p.on('pageerror',lambda e:print(str(e)[:120]))
 for key,(role,v,m) in modes.items():
  if len(sys.argv)>1 and key not in sys.argv:continue
  shell=read(role+'.html').replace('CONTENT','<div id="demo"></div>')
  call=f'adminHome("{v}",{str(m!="none").lower()})' if role=='admin' else f'userHome("{v}","{m if m!="invite" else "new"}")'
  html=f"""<!doctype html><html lang="ru"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>GENEZIS · Демо {key}</title><style>{globalcss}
  #demo{{display:block;width:100%;min-width:0}}.atlas>main{{padding:12px 12px 12px!important}}.atlas[data-mode=admin]>main{{padding-bottom:16px!important}}</style>
  <body><div id="root">{shell}</div><script>
  {js}
  const root=document.getElementById('demo').attachShadow({{mode:'open'}});
  root.innerHTML='<style>'+{json.dumps(css)}+'</style>'+{call};
  root.addEventListener('click',e=>{{let btn=e.target.closest('[data-action]');if(btn){{root.querySelectorAll('[aria-pressed]').forEach(n=>n.removeAttribute('aria-pressed'));btn.setAttribute('aria-pressed','true')}}}})
  {"root.querySelector('details').open=true" if m=="invite" else ""}
  </script></body></html>"""
  f=demo/(key+'.html')
  f.write_text(html,encoding='utf8')
  for w in (390,360,430):
   p.set_viewport_size({'width':w,'height':844})
   p.goto(f.resolve().as_uri())
   info=p.evaluate("""()=>{let s=document.getElementById('demo').shadowRoot,rect=x=>x.getBoundingClientRect(),menu=[...s.querySelectorAll('.adm52-link')];return [document.documentElement.scrollWidth,document.documentElement.scrollHeight,Math.round(rect(s.querySelector('.polish')).bottom),menu.length?Math.round(rect(menu.at(-1)).bottom):0,[...s.querySelectorAll('button,h2,small,span')].filter(x=>x.offsetWidth&&x.scrollWidth>x.clientWidth+2&&x.clientWidth).map(x=>x.className)]}""")
   name=key+str(w)
   print(name,info,flush=True)
   (out/(name+'.json')).write_text(json.dumps(info))
   p.screenshot(path=out/(name+'.png'),animations='disabled')
   if info[1]>844:
    p.set_viewport_size(dict(width=w,height=info[1]))
    p.screenshot(path=out/(name+'-full.png'),animations='disabled')
 b.close()
