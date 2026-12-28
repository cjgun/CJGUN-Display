"""Векторная подложка и координаты приборов. Сборка комплектных тем."""
import math,sys,random
from pathlib import Path
from PIL import Image,ImageDraw,ImageFont
root=Path(__file__).resolve().parents[1]
sys.path.insert(0,str(root/'constructor'))
from export_display import package
S=2
def make(name,slug,ac,alt,vertical=False,suffix=""):
    w,h=(480,1920) if vertical else (1920,480)
    im=Image.new('RGB',(w*S,h*S),(11,15,22))
    d=ImageDraw.Draw(im,'RGBA')
    widgets=[]
    white=(235,241,247)
    dim=(146,164,179)
    track=(39,49,60)
    def line(points,col,width=1):d.line([(int(x*S),int(y*S)) for x,y in points],col,width*S)
    def text(x,y,t,z,col=dim,anchor='ls'):
        f=ImageFont.truetype(str(root/'ui/RussoOne.ttf'),z*S)
        d.text((x*S,y*S),t,font=f,anchor=anchor,fill=col)
    def add(sensor,x,y,kind,c):
        widgets.append(dict(sensor=sensor,x=x,y=y,color=c,kind=kind))
    def number(x,y,k,z,c=white,al=1,unit=False,limit=0):
        add(k,x,y,dict(text=dict(size=z,align=al,unit=unit,max_width=limit)),c)
    for x in range(0,w,18):
        for y in range(0,h,18):d.point((x*S,y*S),(80,105,117,185))
    random.seed(82)
    for i in range(115):
        x,y=random.randrange(480),random.randrange(330)
        d.ellipse((x*S,y*S,x*S+2,y*S+2),fill=(*ac,random.randrange(45,180)))
    for i in range(67):
        pts=[]
        for x in range(0,528,2):
            t=x/480;u=i/66
            height=72*math.sin(5.2*t+u*1.6)+24*math.sin(14*t-2*u)+17*math.sin(21*t+u*3)+8*math.cos(42*t)
            y=325+i*2.3+height*0.79*(1-u)**1.35
            pts.append((x,y))
        d.polygon([(x*S,y*S) for x,y in pts]+[(526*S,480*S),(0,480*S)],fill=(11,15,22))
        line(pts,(*ac,round(244*(1-u)**1.1)),1)
    for i in range(5):line([(42+i*10,54),(49+i*10,37)],ac,5)
    text(111,54,'CJGUN   /   '+slug.upper(),19,white)
    number(38,169,'TIME',84,white,0)
    number(44,211,'DATE',23,ac,0)
    number(436,211,'DAY',20,dim,2)
    if not vertical:
        for i in range(45):line([(481+i,0),(481+i,h)],(11,15,22,round(i*255/44)),1)
    def meter(index,offset,key,col,subkey,sublabel):
        x,y=offset
        text(x+34,y+53,'0'+str(index),17,col)
        text(x+76,y+55,'ПРОЦЕССОР' if key=='CPU' else 'ВИДЕОКАРТА',23,white)
        line([(x+32,y+77),(x+380,y+77)],track)
        cx=x+205;cy=y+236
        for j in range(72):
            angle=math.radians(j*5)
            r=139 if j%6==0 else 134
            line([(cx+math.sin(angle)*a,cy-math.cos(angle)*a) for a in [129,r]],dim if j%6==0 else track,2)
        add(key+'LOAD',cx,cy,dict(ring=dict(radius=119,thickness=13,track=track,segments=56)),col)
        number(cx,cy+14,key+'LOAD',66)
        text(cx,cy+44,'ЗАГРУЗКА %',15,col,'ms')
        text(x+34,y+428,sublabel,17)
        number(x+378,y+430,subkey,25,white,2,True,206)
    meter(1,(32,480) if vertical else (502,0),'CPU',ac,'RAM_GB','ЗАНЯТО ОЗУ')
    meter(2,(32,960) if vertical else (912,0),'GPU',alt,'GPUTEMP','ТЕМПЕРАТУРА')
    if not vertical:
        for x in (502,912,1322):line([(x,35),(x,445)],track,2)
    else:
        for y in (480,960,1440):line([(32,y),(448,y)],track,2)
    x,y,bw=(49,1440,382) if vertical else (1376,0,490)
    for i,(tag,title,col) in enumerate([('RAMLOAD','ОПЕРАТИВНАЯ ПАМЯТЬ',ac),('GPURAMLOAD','ВИДЕОПАМЯТЬ',alt)]):
        dy=y+73+i*100
        text(x,dy,title,18)
        number(x+bw,dy,tag,32,white,2,True)
        add(tag,x,dy+20,dict(bar=dict(width=bw,height=10,track=track,reverse=False)),col)
    text(x,y+265,'СЕТЬ  /  ПРИЁМ',18)
    number(x+bw,y+265,'DOWNDSPEED',26,white,2,True,210)
    for j in range(5):line([(x,y+300+j*32),(x+bw,y+300+j*32)],track)
    add('DOWNDSPEED',x,y+300,dict(chart=dict(width=bw,height=128)),ac)
    im=im.resize((w,h),Image.Resampling.LANCZOS).quantize(96,dither=Image.Dither.NONE).convert('RGB')
    package(root/'themes'/(slug+suffix+'.cjtheme'),name,im,widgets)
for name,slug,ac,alt,vertical in [
    ('Магма','magma',(255,117,55),(255,191,96),False),
    ('Север','north',(51,223,227),(125,152,255),False),
    ('Пульсар','pulsar',(177,138,255),(69,213,233),True),
]:
    make(name,slug,ac,alt,vertical)
    make(name,slug,ac,alt,not vertical,'-landscape' if vertical else '-portrait')

icon=Image.new('RGBA',(256,256))
d=ImageDraw.Draw(icon)
d.rounded_rectangle((4,4,252,252),radius=55,fill='#11161e',outline='#344153',width=6)
d.rounded_rectangle((33,56,223,183),radius=18,outline='#fdfdfd',width=12)
d.line((85,209,171,209),fill='#ff8239',width=12)
for i in range(3): d.line((72+37*i,151,108+37*i,89),fill='#ff8239',width=18)
icon.save(root/'ui/display.ico',sizes=[(n,n) for n in (16,24,32,48,64,128,256)])
