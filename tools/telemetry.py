"""Generate the eight-slot portrait layout for the Rust renderer."""
from pathlib import Path
import sys
from PIL import Image,ImageDraw,ImageFont
root=Path(__file__).resolve().parents[1]
sys.path.insert(0,str(root/'constructor'))
from export_display import package
im=Image.new("RGB",(480,1920),"#050c17")
d=ImageDraw.Draw(im)
w=[]
white=[234,245,255]
blue=[47,219,255]
orange=[255,132,52]
def text(x,y,key,size,align,color,width):
    w.append(dict(sensor=key,x=x,y=y,color=color,kind=dict(text=dict(size=size,align=align,unit=True,max_width=width))))
font=ImageFont.truetype(str(root/'ui/RussoOne.ttf'),21)
d.text((28,32),'CJGUN   /   DISPLAY',fill=tuple(orange),font=font)
text(24,147,'TIME',82,0,white,430)
text(30,194,'DAY',20,0,blue,245)
text(450,194,'DATE',22,2,white,185)
for i in range(8):
    y=238+i*208
    c=[blue,orange,[157,140,255],[36,238,172]][i%4]
    d.line((28,y,452,y),fill='#24384f',width=2)
    d.text((28,y+20),f'{i+1:02}',font=font,fill=tuple(c))
    text(79,y+43,f'CAP_{i}',23,0,white,370)
    text(26,y+119,f'SLOT_{i}',57,0,c,422)
    for dx in range(26,455,14):
        d.line((dx,y+139,dx,y+187),fill='#102238')
    w.append(dict(sensor=f'SLOT_{i}',x=28,y=y+139,color=c,kind=dict(chart=dict(width=424,height=48))))
package(root/'themes/telemetry.cjtheme','Телеметрия',im,w)
