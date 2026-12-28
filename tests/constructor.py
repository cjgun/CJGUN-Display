"""Запуск на тестовой копии PHP в loopback."""
import json,sys,subprocess,urllib.request,zipfile,io
from pathlib import Path
from PIL import Image
url='http://127.0.0.1:19481'
out=Path(sys.argv[2])
out.mkdir(exist_ok=True,parents=True)
for layout in ['A','B','C','D','E','F','H1','H2','H3','old']:
    horizontal=layout.startswith('H')
    legacy=layout=='old'
    req=dict(target='turzx' if legacy else 'display',imya='Тест '+layout,orient='h' if horizontal else 'v',lay='A' if legacy else layout,fon='topo')
    result=json.load(urllib.request.urlopen(url+'/turzx/konstruktor/build.php',json.dumps(req).encode()))
    assert result['ok'],result
    data=urllib.request.urlopen(url+result['zip' if legacy else 'theme']).read()
    assert len(data)==result['bytes']
    if legacy:
        with zipfile.ZipFile(io.BytesIO(data)) as z:
            assert any(n.endswith('.turtheme') for n in z.namelist())
        print('TURZX OK')
        continue
    path=out/(layout+'.cjtheme')
    path.write_bytes(data)
    image=path.with_suffix('.png')
    subprocess.run([sys.argv[1],'--render',path,image],check=True)
    assert Image.open(image).size==((1920,480) if horizontal else (480,1920))
    print(layout,'OK')
