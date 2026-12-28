"""Build a dependency inventory for the locked Windows release graph."""
import os, re, subprocess, sys
from pathlib import Path
out=Path(sys.argv[1])
out.mkdir(exist_ok=True)
registry=Path(os.environ['CARGO_HOME'])/'registry/src'
graph=subprocess.check_output(['cargo','tree','--locked','--target','x86_64-pc-windows-gnu','-e','normal,build','--prefix','none','--format','{p} {l}'],text=True)
seen={}
for line in graph.splitlines():
    if line.startswith("cjgun-display "):continue
    name,version,lic=line.replace(" (proc-macro)","").replace(" (*)","").split(' ',2)
    seen[(name,version[1:])]=lic
inventory=[]
texts={}
missing=[]
for (name,v),lic in sorted(seen.items()):
    inventory.append(f'{name} {v}   {lic}')
    directory=next(registry.glob('*/'+name+'-'+v))
    found=0
    for p in sorted(directory.iterdir()):
        if not p.is_file() or not re.match(r'^(LICENSE|COPYING|NOTICE|UNLICENSE|COPYRIGHT)',p.name,re.I): continue
        texts.setdefault(p.read_text(errors='replace').strip(),[]).append(f'{name} {v} / {p.name}')
        found+=1
    if not found:missing.append(name)
    if name=='jpeg-encoder':
        t=(directory/'src/fdct.rs').read_text().split('*/')[0]+'*/'
        texts[t]=['This software is based in part on the work of the Independent JPEG Group.']
print('Windows dependencies',len(seen),'no bundled license text',missing)
(out/'inventory.txt').write_text('\n'.join(inventory)+'\n')
with (out/'cargo-notices.txt').open('w') as f:
    for t,labels in texts.items():f.write('\n'.join(labels)+'\n\n'+t+'\n\n')
