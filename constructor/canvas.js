'use strict';
const clamp=(v,a,b)=>Math.max(a,Math.min(b,v)),round=Math.round;
const rgb=s=>s.slice(1).match(/../g).map(n=>parseInt(n,16)),hex=a=>'#'+a.map(n=>n.toString(16).padStart(2,'0')).join('');
const kind=l=>Object.keys(l.widget.kind)[0],props=l=>l.widget.kind[kind(l)];
const style=widget=>({widget,opacity:100,font:'russo',plot:'line',weight:3,span:60});
const sources={TIME:'Часы',DATE:'Дата',DAY:'День недели',CPULOAD:'Загрузка CPU',GPULOAD:'Загрузка GPU',RAMLOAD:'ОЗУ',GPURAMLOAD:'Видеопамять',GPUTEMP:'Температура GPU',GPUPWR:'Мощность GPU',GPUCLOCK:'Частота GPU',GPUFAN:'Вентилятор GPU',RAM_GB:'Занято ОЗУ',GPURAM:'Занято VRAM',DOWNDSPEED:'Приём',UPSPEED:'Передача',CPUMODEL:'Процессор',GPUMODEL:'Видеокарта'};
for(let i=0;i<8;i++){sources['SLOT_'+i]='Датчик '+(i+1);sources['CAP_'+i]='Имя датчика '+(i+1)}
const fonts={custom:'CJTheme',russo:'Russo',segoe:'"Segoe UI",sans-serif',bold:'Arial,sans-serif',mono:'Consolas,monospace'};
const shapes={box:'Фигура',frame:'Рамка',line:'Линия',ellipse:'Эллипс',image:'Логотип'};
const types={...shapes,text:'Показатель',ring:'Кольцо',chart:'График',bar:'Шкала',caption:'Надпись'};
const displayType=l=>props(l).shape||(l.caption!=null?'caption':kind(l));
const label=l=>l.caption??(shapes[props(l).shape]||sources[l.widget.sensor]||l.widget.sensor);
function makeLayer(type,x,y,source='CPULOAD',color='#4fe3ff',cfg={}){
 if(Object.hasOwn(shapes,type)){
  const graphic={shape:type,width:240,height:type==='line'?3:110,...cfg};
  return style({sensor:'ART',x,y,color:rgb(color),kind:{graphic}})
 }
 const track=[28,49,72];
 const k=type==='caption'?'text':type;
 const data={text:{size:type==='caption'?38:64,align:1,unit:true,max_width:400},ring:{radius:115,thickness:15,track,segments:40},chart:{width:350,height:120},bar:{width:350,height:22,track,reverse:false}}[k];
 const l=style({sensor:type==='caption'?'TEXT':source,x,y,color:rgb(color),kind:{[k]:Object.assign(data,cfg)}});
 if(type==='caption')l.caption=source==='CPULOAD'?'Надпись':source;
 return l
}
const canvas=$('art'),ctx=canvas.getContext('2d'),board=$('board'),video=$('video'),under=$('labels');
let playing=true,at=0,last=0,zoom=1,manual=null,mediaURL,token=0,showMesh=false,snapping=false;
const dims=()=>dimensions[side],page=()=>project.pages[side],design=()=>page().layout.design,layers=()=>design().layers;
function readings(t,seconds=page().layout.seconds){
 const time=new Date(),u=Math.sin(t*.8),v=Math.cos(t*1.1);
 return {TIME:time.toTimeString().slice(0,seconds?8:5),DATE:time.toLocaleDateString('ru-RU'),DAY:time.toLocaleDateString('ru-RU',{weekday:'long'}).toUpperCase(),CPUMODEL:'Ryzen 9 9950X',GPUMODEL:'GeForce RTX 5090',CPULOAD:round(48+14*u),GPULOAD:round(79+8*v),RAMLOAD:36,GPURAMLOAD:61,GPUTEMP:round(55+3*u),GPUPWR:round(335+29*v),GPUFAN:47,GPUCLOCK:2535,RAM_GB:34.6,GPURAM:19.5,DOWNDSPEED:round(112+31*u),UPSPEED:round(48+9*v)}
}
let sample={};
function value(id,values=sample){return values[id]??(id.startsWith('CAP_')?sources[id]:id.startsWith('SLOT_')?52:'-')}
function content(l,values){
 if(l.caption!=null)return l.caption;
 const s=l.widget.sensor,v=value(s,values);
 if(typeof v==='string'||!props(l).unit)return String(v);
 const unit=({GPUTEMP:'°C',GPUPWR:' Вт',GPUCLOCK:' МГц',RAM_GB:' ГБ',GPURAM:' ГБ',DOWNDSPEED:' Мбит/с',UPSPEED:' Мбит/с'})[s]??'%';
 return v+unit
}
function textInfo(l,context=ctx,values=sample){
 const val=content(l,values),k=props(l);
 let px=k.size;
 function measure(){
  context.font=(l.font==='bold'?'bold ':'')+px+'px '+fonts[l.font];
  return context.measureText(val).width
 }
 let width=measure();
 if(k.max_width&&width>k.max_width){px=Math.max(7,Math.floor(px*k.max_width/width));width=measure()}
 return {val,px,width:Math.max(width,6)}
}
function bounds(l){
 const {x,y}=l.widget,k=props(l);
 if(k.radius)return {x:x-k.radius,y:y-k.radius,w:2*k.radius,h:2*k.radius};
 if(k.size){const {px,width}=textInfo(l);return {x:x-width*k.align/2,y:y-px*.82,w:width,h:px*1.02}}
 return {x,y,w:k.width,h:k.height}
}
function normalize(l,fitText=false){
 const w=l.widget,k=props(l),[W,H]=dims();
 let x0=0,y0=0,x1=W,y1=H;
 if(k.size){
  k.size=clamp(round(k.size),6,180);k.max_width=clamp(round(k.max_width||0),0,1920);
  if(fitText){
   if(textInfo(l).width>W)k.max_width=W;
   const box=bounds(l);x0=round(box.w*k.align/2);x1=W-round(box.w*(1-k.align/2));y0=round(box.h*.8);y1=H-round(box.h*.2)
  }
 }else if(k.radius!=null){
  k.radius=clamp(round(k.radius),2,240);k.thickness=clamp(round(k.thickness),1,k.radius-1);
  x0=y0=k.radius;x1=W-x0;y1=H-y0
 }else{
  k.width=clamp(round(k.width),1,W);k.height=clamp(round(k.height),1,H);x1=W-k.width;y1=H-k.height
 }
 w.x=clamp(round(w.x),x0,x1);w.y=clamp(round(w.y),y0,y1)
}
function alphaAt(layer,t){
 const a=layer.animation;if(!a)return 1;
 const phase=(t*1000%a.period)/a.period;
 return a.mode==='blink'?(phase<.5?1:0):.65+.35*Math.cos(phase*Math.PI*2)
}
function drawGraphic(l,k,x,y,col,ctx,assets){
 const {width:w,height:h}=k;
 if(k.shape==='image'){
  const img=decoded.get(assets[k.asset]);if(img)ctx.drawImage(img,x,y,w,h);
  return
 }
 const pen=Math.min(l.weight,w,h);
 if(k.gradient){
  const g=ctx.createLinearGradient(x,y,x+w,y);g.addColorStop(0,col);g.addColorStop(1,hex(k.gradient));ctx.fillStyle=ctx.strokeStyle=g
 }
 ctx.lineWidth=pen;
 switch(k.shape){
  case 'ellipse':ctx.beginPath();ctx.ellipse(x+w/2,y+h/2,w/2,h/2,0,0,Math.PI*2);ctx.fill();break;
  case 'frame':if(w<=pen||h<=pen)ctx.fillRect(x,y,w,h);else ctx.strokeRect(x+pen/2,y+pen/2,w-pen,h-pen);break;
  case 'line':ctx.beginPath();ctx.moveTo(x,y+(k.reverse?h-pen/2:pen/2));ctx.lineTo(x+w,y+(k.reverse?pen/2:h-pen/2));ctx.stroke();break;
  default:ctx.fillRect(x,y,w,h)
 }
}
function paint(skip=null){
 sample=readings(at);
 ctx.clearRect(0,0,canvas.width,canvas.height);
 drawLayers(ctx,layers(),project.assets,at,sample,skip)
}
function drawLayers(ctx,list,assets,at,values,skip=null){
 for(const l of list){
  if(!l.opacity||skip?.includes(l))continue;
  const w=l.widget,k=props(l),{x,y}=w,col=hex(w.color),v=+value(w.sensor,values)||0,ratio=clamp(v/100,0,1);
  ctx.globalAlpha=l.opacity/100*alphaAt(l,at);ctx.fillStyle=ctx.strokeStyle=col;
  if(k.shape)drawGraphic(l,k,x,y,col,ctx,assets);
  else if(k.size){
   const info=textInfo(l,ctx,values);ctx.fillText(info.val,x-k.align*info.width/2,y)
  }else if(k.radius){
   const seg=k.segments||1,arc=(a,b,c)=>{ctx.beginPath();ctx.arc(x,y,k.radius-k.thickness/2,Math.PI*2*(a-.25),Math.PI*2*(b-.25));ctx.strokeStyle=c;ctx.stroke()};
   ctx.lineWidth=k.thickness;
   if(!k.segments){arc(0,1,hex(k.track));arc(0,ratio,col)}
   else for(let j=0;j<seg;j++)arc((j+.1)/seg,(j+.9)/seg,j<Math.round(ratio*seg)?col:hex(k.track))
  }else if(kind(l)==='bar'){
   ctx.fillStyle=hex(k.track);ctx.fillRect(x,y,k.width,k.height);ctx.fillStyle=col;ctx.fillRect(x+(k.reverse?k.width*(1-ratio):0),y,k.width*ratio,k.height)
  }else{
   const a=Array.from({length:l.span},(_,i)=>Math.max(0,v*(.94+.16*Math.sin(i*.68+at)+.17*Math.cos(i*.32+at)+.1*Math.sin(i*2.7+at*2))));
   const max=Math.max(100,...a);
   ctx.beginPath();ctx.lineWidth=l.weight;
   a.forEach((n,i)=>{const xx=x+i*k.width/(a.length-1),yy=y+k.height*(1-n/max);
    if(l.plot==='bars')ctx.fillRect(xx,yy,Math.min(l.weight,k.width/a.length),y+k.height-yy);else ctx.lineTo(xx,yy)
   });
   if(l.plot!=='bars')ctx.stroke();
   if(l.plot==='area'){ctx.lineTo(x+k.width,y+k.height);ctx.lineTo(x,y+k.height);ctx.globalAlpha*=.28;ctx.fill()}
  }
 }
 ctx.globalAlpha=1
}
function paintLoop(now){
 if(playing&&!document.hidden&&!$('generator').open&&!document.querySelector('#themeGallery[open]')&&now-last>=80&&project&&!drag){
  at+=Math.min(.2,(now-last)/1000);last=now;paint();drawOutline()
 }
}
function resize(){
 if(!project)return;
 const [W,H]=dims(),v=$('viewport');
 zoom=manual??Math.min((v.clientWidth-48)/W,(v.clientHeight-48)/H);
 zoom=Math.max(.06,zoom);
 board.style.width=W*zoom+'px';board.style.height=H*zoom+'px';
 $('mesh').style.backgroundSize=zoom*20+'px '+zoom*20+'px';
 $('scale').textContent=round(zoom*100)+'%';drawOutline()
}
function adjustZoom(factor){
 manual=factor?clamp(zoom*factor,.08,3):null;resize();
 const v=$('viewport'),i=selected[0],b=i===undefined?null:bounds(layers()[i]);
 v.scrollLeft=b?(b.x+b.w*.5)*zoom+20-v.clientWidth/2:0;
 v.scrollTop=b?(b.y+b.h*.5)*zoom+20-v.clientHeight/2:0
}
function dim(){
 under.style.opacity=design().background/100;
 video.style.opacity=design().background/200
}
async function backdrop(){
 const id=++token,[W,H]=dims(),p=page(),movie=project.videos[side]||Object.values(project.videos)[0];
 under.width=canvas.width=W;under.height=canvas.height=H;
 video.pause();video.removeAttribute('src');video.load();
 if(mediaURL)URL.revokeObjectURL(mediaURL);
 video.hidden=!movie;
 if(movie){
  mediaURL=URL.createObjectURL(movie);
  video.onloadedmetadata=()=>{
   if(id!==token)return;
   const turn=(video.videoWidth>video.videoHeight)!==(W>H);
   video.style.width=turn?100*H/W+'%':'100%';video.style.height=turn?100*W/H+'%':'100%';
   video.style.transformOrigin='0 0';video.style.transform=turn?'rotate(90deg) translateY(-100%)':'none'
  };
  video.src=mediaURL;if(playing)video.play().catch(()=>{})
 }
 dim();paint();resize();
 if(movie&&!project.overlay)return;
 const bitmap=await createImageBitmap(p.png);if(id!==token){bitmap.close();return}
 const c=under.getContext('2d');c.drawImage(bitmap,0,0);bitmap.close();
 if(movie){
  const img=c.getImageData(0,0,W,H),d=img.data;
  for(let i=0;i<d.length;i+=4)if(Math.max(d[i],d[i+1],d[i+2])<=37)d[i+3]=0;
  c.putImageData(img,0,0)
 }
}
async function makePNG(s,fill){
 const [W,H]=dimensions[s],c=document.createElement('canvas');c.width=W;c.height=H;
 const g=c.getContext('2d',{alpha:false});g.fillStyle='#070e19';g.fillRect(0,0,W,H);fill(g,W,H);
 const blob=await new Promise(ok=>c.toBlob(ok));
 ensure(blob&&blob.size<=5*units,'PNG больше 5 МиБ');return blob
}
async function blank(s){
 return {layout:{seconds:true,design:{background:100,layers:[]}},png:await makePNG(s,()=>{})}
}
async function example(){
 const s='portrait',p=await blank(s);
 p.png=await makePNG(s,(g,W,H)=>{
  const grad=g.createLinearGradient(0,0,0,H);grad.addColorStop(0,'#132747');grad.addColorStop(.24,'#050e20');grad.addColorStop(1,'#090d1c');g.fillStyle=grad;g.fillRect(0,0,W,H);
  for(let n=0;n<40;n++){
   g.beginPath();
   for(let x=0;x<=W;x+=2)g.lineTo(x,320+2.6*n+Math.sin(x*.014+n*.069)*49+Math.cos(x*.023-n*.031)*16);
   g.strokeStyle='hsla('+(183+n*2)+',90%,65%,'+(1-n*.024)+')';g.lineWidth=2;g.stroke()
  }
  for(const y of [465,970,1468,1740]){g.fillStyle='#223556';g.fillRect(35,y,410,2)}
 });
 const list=p.layout.design.layers,add=(...args)=>{const l=makeLayer(...args);list.push(l);return l};
 const title=(x,y,v,color='#a5bdd6',size=30,align=0)=>add('caption',x,y,v,color,{size,align});
 title(35,78,'CJGUN   /   VECTOR','#4ceaff',32);
 add('text',33,207,'TIME','#eaf7ff',{size:86,align:0,max_width:411});
 for(let i=0;i<2;i++){
  const y=715+i*500,src=i?'GPULOAD':'CPULOAD',col=i?'#b493ff':'#46eafe';
  add('ring',240,y,src,col,{radius:193,thickness:22,segments:60});
  title(240,y-32,i?'GPU':'CPU',col,36,1);
  add('text',240,y+76,src,'#f1f7ff',{size:92,align:1,max_width:280})
 }
 title(36,1540,'RAM');add('text',442,1540,'RAMLOAD','#eef4ff',{size:45,align:2});
 add('bar',35,1568,'RAMLOAD','#46eafe',{width:410,height:16});
 title(36,1662,'VRAM');add('text',442,1662,'GPURAMLOAD','#eef4ff',{size:45,align:2});
 add('bar',35,1687,'GPURAMLOAD','#b493ff',{width:410,height:16});
 title(36,1803,'СЕТЬ   /   ПРИЁМ','#a5bdd6',26);
 const chart=add('chart',35,1826,'DOWNDSPEED','#4ceaff',{width:410,height:70});chart.plot='area';chart.weight=4;
 return {pages:{portrait:p},first:s,name:'Вектор',videos:{},overlay:false,effect:'theme'}
}
