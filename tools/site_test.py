"""Накладывает экспорт на изолированную копию конструктора. Первый аргумент - папка тестовой копии."""
from pathlib import Path
import sys, shutil
root = Path(sys.argv[1]).resolve()
if not (root/'.display-test').is_file():
    sys.exit('Нужна тестовая копия с маркером .display-test')
def change(name, *edits):
    path=root/name
    text=path.read_text()
    for before, after in edits:
        if text.count(before)!=1:
            raise ValueError(before)
        text=text.replace(before,after)
    path.write_text(text)

change("sborka.py", ("    if cfg['mode'] == 'full':\n        build_turtheme", """    if cfg['mode'] == 'full' and p.get('target') == 'display':
        from export_display import export
        export(cfg, items, still, ov, out_dir)
        cfg['mode'] = 'display'
    elif cfg['mode'] == 'full':
        build_turtheme"""), ("        if cfg['mode'] == 'preview':","""        if cfg['mode'] == 'display':
            print(json.dumps(dict(ok=True, mode='display', imya=cfg['imya'], orient=cfg['orient'],
                                  lay=cfg['lay'], bytes=os.path.getsize(os.path.join(outdir,'display.cjtheme')))))
        elif cfg['mode'] == 'preview':"""))
change("build.php", ("    'mode'       => $modeIn,", """    'mode'       => $modeIn,
    'target'     => ($in['target'] ?? '') === 'display' ? 'display' : 'turzx',"""),
("    if (($res['mode'] ?? $modeIn) === 'full') {","""    if (($res['mode'] ?? '') === 'display') {
        $resp['theme'] = '/turzx/konstruktor/gen/' . $id . '/display.cjtheme';
        $resp['bytes'] = $res['bytes'];
    } elseif (($res['mode'] ?? $modeIn) === 'full') {"""))
change("index.php", ('            <a class="dl" id="k-dl"','''            <button type="button" class="dl" id="k-display">Скачать для CJGUN Display (.cjtheme)</button>
            <small>Тестовая версия 0.1. Статичный фон, живые датчики и шрифт Russo One для значений. Недоступные датчики обозначены прочерком. Кнопки ниже собирают темы TURZX.</small>
            <a class="dl" id="k-dl"'''),
("    interceptDownloadClick(dl, 'zip');","""    document.getElementById('k-display').addEventListener('click', async function () {
      var p = collectParams('full');
      if (p.fon === 'custom' && !p.custom_id) { status.textContent='Выберите картинку фона.'; return; }
      p.target = 'display';
      p.video = false;
      this.disabled = true;
      status.textContent = 'Готовлю тему CJGUN Display…';
      try {
        const response = await fetch('build.php', {method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(p)});
        const result = await response.json();
        if (!result.ok || !result.theme) throw Error(result.error || 'Нет файла темы');
        const link = document.createElement('a');
        link.href = result.theme;
        link.download = p.imya+'.cjtheme';
        document.body.appendChild(link);
        link.click();
        link.remove();
        status.textContent='Тема CJGUN Display готова ('+humanSize(result.bytes)+').';
      } catch (e) { status.textContent = 'Ошибка сборки CJGUN Display. '+e.message; }
      finally { this.disabled = false; }
    });
    interceptDownloadClick(dl, 'zip');"""))
shutil.copyfile(Path(__file__).resolve().parents[1]/'constructor/export_display.py',root/'export_display.py')
