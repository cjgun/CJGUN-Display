"""Bundle the offline editor with its font and OFL. No build-time network access."""
from pathlib import Path
import base64, html, sys
root=Path(__file__).resolve().parents[1]
src=root/'constructor'
page=(src/'index.html').read_text(encoding='utf-8')
css=(src/'editor.css').read_text(encoding='utf-8').replace('../ui/RussoOne.ttf','data:font/ttf;base64,'+base64.b64encode((root/'ui/RussoOne.ttf').read_bytes()).decode())
page=page.replace('<link rel="stylesheet" href="editor.css">','<style>'+css+'</style>')
for name in ['format','canvas','library','field','generator','editor']:
    js=(src/(name+'.js')).read_text(encoding='utf-8')
    assert '</script' not in js.lower()
    page=page.replace(f'<script src="{name}.js"></script>','<script>'+js+'</script>')
page=page.replace('<pre id="license"></pre>','<pre id="license">'+html.escape((root/'ui/OFL-RussoOne.txt').read_text(encoding='utf-8'))+'</pre>')
assert '<script src=' not in page
Path(sys.argv[1]).write_text(page,encoding='utf-8')
