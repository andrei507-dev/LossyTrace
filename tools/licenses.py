"""Собирает THIRD-PARTY-LICENSES.txt. Запуск из корня проекта: python tools/licenses.py"""
import json,os,re,subprocess
TS=('x86_64-pc-windows-msvc','aarch64-apple-darwin','x86_64-apple-darwin')
def run(*a): return subprocess.run(['cargo',*a],capture_output=True,check=True,encoding='utf-8').stdout
out='THIRD-PARTY-LICENSES.txt'
want={(l.split()[0],l.split()[1][1:]) for T in TS for l in run('tree','--target',T,'-e','normal','--prefix','none','-f','{p}').splitlines()}
pk=[p for p in json.loads(run('metadata','--format-version','1',*[x for T in TS for x in('--filter-platform',T)]))['packages'] if (p['name'],p['version']) in want and p['name']!='lossytrace']
pk.sort(key=lambda p:p['name'])
texts={}; none=[]
for p in pk:
    root=os.path.dirname(p['manifest_path']); found=[]
    for d,ds,fs in os.walk(root):
        ds[:]=[x for x in ds if x not in('target','tests','benches','.git')]
        for f in sorted(fs):
            if re.match(r'(?i)(licen[sc]e|copying|copyright|notice|ofl|ufl|unlicense)',f) and not f.endswith(('.rs','.py','.sh')):
                try: t=open(os.path.join(d,f),encoding='utf-8',errors='replace').read().replace('\r\n','\n').strip()
                except OSError: continue
                if t: found.append((os.path.relpath(os.path.join(d,f),root).replace('\\','/'),t))
    if not found: none.append(p['name']+' '+p['version']+' '+str(p['license']))
    for rel,t in found: texts.setdefault(t,[]).append(f"{p['name']} {p['version']} ({rel})")
o=["LossyTrace includes the open-source components listed below.","Each keeps its own license. Source code of every component is available at the listed address","(this includes the Symphonia crates, which are under the Mozilla Public License 2.0 and are used unmodified;","license text: https://www.mozilla.org/MPL/2.0/).","Components offered under \"MIT OR Apache-2.0\" without a license file of their own are used under Apache-2.0;","its text is included below.","Components under MIT without a license file of their own are used under the MIT terms, whose text is included below;","the copyright belongs to their authors, named at the listed address.","","COMPONENTS",""]
for p in pk: o.append(f"{p['name']} {p['version']} | {p['license'] or 'see text'} | {p['repository'] or 'https://crates.io/crates/'+p['name']}")
o+=["","LICENSE TEXTS"]
for t,ws in texts.items(): o+=["","="*78,*ws,"-"*78,t]
open(out,'w',encoding='utf-8',newline='\n').write('\n'.join(o)+'\n')
print(len(pk),'packages',len(texts),'texts; without file:',none)
