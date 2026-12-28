"""Второй формат экспорта. Не запускает сборку .turtheme."""
import io
import json
import zipfile
from pathlib import Path
from PIL import Image

def package(path, name, background, widgets, seconds=True):
    width, height = background.size
    manifest = dict(version=1, name=name, width=width, height=height,
                    seconds=seconds, widgets=widgets)
    buf = io.BytesIO()
    background.convert('RGB').save(buf, 'PNG', compress_level=3)
    with zipfile.ZipFile(path, 'w') as archive:
        archive.writestr('theme.json', json.dumps(manifest, ensure_ascii=False, indent=1).encode('utf-8'))
        archive.writestr('background.png', buf.getvalue())

def export(cfg, items, still, overlay, folder):
    widgets = []
    for kind, sensor, x, y, *args in items:
        if kind == 't':
            pt, color, align, _font, unit = args
            size = round(pt*4/3)
            x += (1-align)*size/6
            limit = 225 if sensor.endswith('MODEL') else 0
            if sensor in ('DOWNDSPEED', 'UPSPEED') and cfg['lay'] == 'D':
                limit = 91
            data = {'text': dict(size=size, align=align, unit=bool(unit),
                                 max_width=limit)}
        elif kind == 'b':
            width, height, color, track, reverse = args
            data = {'bar': dict(width=round(width),height=round(height),track=track,reverse=bool(reverse))}
        elif kind == 'a':
            color, track = args
            data = {'ring': dict(radius=73 if cfg["lay"]=="D" else 85,thickness=14 if cfg["lay"]=="D" else 16,track=track,segments=28 if cfg['ring_seg'] else 0)}
        elif kind == 'l':
            width, height, color = args
            data = {'chart': dict(width=round(width),height=round(height))}
        else:
            raise ValueError('Неизвестный виджет')
        widgets.append(dict(sensor=sensor,x=round(x),y=round(y),color=color,kind=data))
    background = Image.alpha_composite(still.convert('RGBA'),overlay)
    package(Path(folder)/'display.cjtheme',cfg['imya'],background,widgets,cfg['time_sec'])
