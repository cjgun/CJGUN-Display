'use strict';
// Decoded resources stay out of JSON, the draft and the undo history.
const decoded=new WeakMap();
let activeFace;
async function decodeFont(blob){
 if(decoded.has(blob))return;
 const bad='Выберите статический TTF до 2 МиБ и 8192 глифов';
 ensure(blob.size<=2*units&&blob.size>=28,bad);
 const bytes=await blob.arrayBuffer(),v=new DataView(bytes);
 ensure(v.getUint32(0)===65536,bad);
 const tables=new Map();
 for(let i=0;i<v.getUint16(4);i++){
  const pos=12+i*16;ensure(pos+16<=blob.size,bad);
  const offset=v.getUint32(pos+8);ensure(offset+v.getUint32(pos+12)<=blob.size,bad);
  tables.set(String.fromCharCode(...new Uint8Array(bytes,pos,4)),offset)
 }
 ensure(tables.has('glyf')&&tables.has('maxp')&&tables.has('head')&&!tables.has('fvar'),bad);
 const head=tables.get('head'),em=v.getUint16(head+18);
 ensure(v.getUint16(tables.get('maxp')+4)<=8192&&[36,38,40,42].every(i=>Math.abs(v.getInt16(head+i))<=4*em),bad);
 const face=await new FontFace('CJTheme',bytes).load();
 decoded.set(blob,face)
}
function activateFont(blob){
 const face=decoded.get(blob);
 if(activeFace===face)return;
 if(activeFace)document.fonts.delete(activeFace);
 if(face)document.fonts.add(face);
 activeFace=face
}
async function prepareAssets(p){
 let pixels=0;
 for(const id of slots(p)){
  const blob=p.assets[id];
  if(!id){await decodeFont(blob);continue}
  const v=new DataView(await blob.slice(0,33).arrayBuffer());
  ensure(v.byteLength===33&&v.getUint32(0)===0x89504e47&&v.getUint8(24)===8&&[2,6].includes(v.getUint8(25))&&!v.getUint8(28));
  const w=v.getUint32(16),h=v.getUint32(20);pixels+=w*h;
  ensure(w&&h&&w<=1024&&h<=1024&&pixels<=4*units,'Превышен размер изображений');
  if(!decoded.has(blob))decoded.set(blob,await createImageBitmap(blob))
 }
}
async function insertImage(file,pos){
 ensure(layers().length<100,'В макете уже 100 слоёв');
 ensure(file.size<=20*units&&['image/png','image/jpeg','image/webp'].includes(file.type),'Нужен PNG, JPEG или WebP до 20 МиБ');
 const used=slots(project).filter(Boolean);
 const id=Array.from({length:16},(_,i)=>i+1).find(n=>!used.includes(n));
 ensure(id,'Уже добавлено 16 изображений');
 const img=await createImageBitmap(file),c=document.createElement('canvas');
 const scale=Math.min(1,1024/Math.max(img.width,img.height));
 c.width=Math.max(1,round(img.width*scale));c.height=Math.max(1,round(img.height*scale));
 c.getContext('2d').drawImage(img,0,0,c.width,c.height);img.close();
 const blob=await new Promise(resolve=>c.toBlob(resolve));
 ensure(blob&&blob.size<=2*units,'Изображение после обработки больше 2 МиБ');
 const assets={...project.assets,[id]:blob};
 const [W,H]=dims(),{x,y}=pos||{x:W/2,y:H/2};
 const z=Math.min(1,W*.7/c.width,H*.7/c.height),width=Math.max(1,round(c.width*z)),height=Math.max(1,round(c.height*z));
 const l=makeLayer('image',x-width/2,y-height/2,'ART','#ffffff',{asset:id,width,height});
 normalize(l);
 const pending=clone(project.pages);pending[side].layout.design.layers.push(l);
 await prepareAssets({assets,pages:pending});
 change(()=>{project.assets=assets;selected=[layers().length];layers().push(l);settings=false});
 reveal()
}

const presets=[
 ['cpu','Процессор','CPULOAD','CPU','#4fe3ff','54%'],
 ['gpu','Видеокарта','GPULOAD','GPU','#b697ff','79%'],
 ['ram','Память','RAMLOAD','RAM','#55efbd','36%'],
 ['vram','Видеопамять','GPURAMLOAD','VRAM','#ff946a','61%'],
 ['net','Загрузка сети','DOWNDSPEED','СЕТЬ','#50bfff','112'],
 ['temp','Температура','GPUTEMP','GPU','#ffbb64','55°C'],
 ['clock','Часы и дата','TIME','ВРЕМЯ','#66e4ff','18:42'],
 ['power','Мощность','GPUPWR','GPU','#ef92be','335 Вт']
];
function presetLayers(key,x,y){
 const [,,id,title,tone]=presets.find(p=>p[0]===key);
 const list=[],add=(...args)=>{const l=makeLayer(...args);list.push(l);return l};
 const txt=(sensor,dy,size,color='#eff6ff')=>add('text',x,y+dy,sensor,color,{size,max_width:350});
 if(key==='cpu'||key==='gpu'){
  add('ring',x,y,id,tone,{radius:145,thickness:15,segments:key==='cpu'?48:0});
  add('caption',x,y-18,title,tone,{size:31});txt(id,54,67)
 }else if(key==='clock'){
  txt('TIME',0,64);txt('DATE',55,32,tone)
 }else{
  add('box',x-199,y-84,'ART','#142539',{width:398,height:168,gradient:rgb('#0c1523')});
  add('box',x-198,y-84,'ART',tone,{width:5,height:168});
  add('caption',x-169,y-14,title,tone,{size:29,align:0});
  add('text',x+174,y-10,id,'#f3f8ff',{size:40,max_width:215,align:2});
  if(key==='net'||key==='power'||key==='temp'){
   const graph=add('chart',x-166,y+7,id,tone,{width:338,height:58});
   graph.plot=key==='power'?'bars':'area';graph.weight=4
  }else add('bar',x-166,y+29,id,tone,{width:338,height:18})
 }
 return list
}
for(const [key,name,,title,color,val] of presets){
 const card=document.createElement('button');card.dataset.preset=key;
 const thumb=document.createElement('div');thumb.className='thumb '+key;thumb.style.setProperty('--tone',color);
 const unit=document.createElement('span');unit.textContent=title;
 const value=document.createElement('strong');value.textContent=val;
 thumb.append(unit,value);
 const caption=document.createElement('span');caption.textContent=name;card.append(thumb,caption);
 card.onclick=()=>{
  const [W,H]=dims(),list=presetLayers(key,W/2,H/2);
  $('catalog').close();
  if(layers().length+list.length>100)return message('Недостаточно места в списке слоёв',true);
  change(()=>{
   const group=groupId();selected=[];
   for(const l of list){l.group=group;selected.push(layers().length);layers().push(l)}
   settings=false
  });reveal()
 };
 $('cards').append(card)
}
$('library').onclick=()=>$('catalog').showModal();
$('closeCatalog').onclick=()=>$('catalog').close();

// Both orientations reference the same transparent mark.
async function spectrum(){
 const c=document.createElement('canvas');c.width=152;c.height=144;
 const g=c.getContext('2d');g.scale(4,4);
 g.fillStyle='#57f1e0';g.fill(new Path2D('M1 28L14 6H21L8 28ZM12 28L25 6H32L19 28Z'));
 g.fillStyle='#ff9069';g.fill(new Path2D('M24 28L30 18L36 28Z'));
 const logo=await new Promise(resolve=>c.toBlob(resolve));
 const p={name:'Спектр',first:'portrait',assets:{1:logo},videos:{},pages:{},effect:'theme',overlay:false};
 for(const s of keys){
  const [W,H]=dimensions[s],wide=W>H;
  const pg=p.pages[s]=await blank(s);
  const a=pg.layout.design.layers,add=(...args)=>{const l=makeLayer(...args);a.push(l);return l};
  let group=0;
  function block(name,x,y){const id=++group;for(const l of presetLayers(name,x,y)){l.group=id;a.push(l)}}
  const accent='#57f1e0',orange='#ff9069',grey='#819dbb';
  add('box',0,0,'ART','#07111c',{width:W,height:H,gradient:rgb('#0e152c')}).locked=true;
  add('line',0,0,'ART',accent,{width:W,height:6,gradient:rgb(orange)}).weight=6;
  add('image',37,38,'ART',accent,{asset:1,width:76,height:72});
  add('caption',124,89,'SPECTRUM','#f3f6ff',{align:0,size:38});
  add('ellipse',wide?395:415,63,'ART',orange,{width:19,height:19}).animation={mode:'pulse',period:1800};
  if(!wide){
   block('clock',240,218);
   add('line',40,309,'ART',accent,{width:400,height:3,gradient:rgb('#ac95ff')});
   block('cpu',240,503);block('gpu',240,844);
   block('ram',240,1129);block('vram',240,1321);block('net',240,1513);block('power',240,1705);
   add('caption',240,1865,'CJGUN   /   DISPLAY',grey,{size:24});
  }else{
   block('clock',229,257);
   add('caption',229,399,'CJGUN   /   DISPLAY',grey,{size:24});
   block('cpu',598,240);block('gpu',924,240);
   block('ram',1305,140);block('vram',1305,340);block('net',1710,140);block('power',1710,340)
  }
 }
 await prepareAssets(p);verify(p);return p
}
$('spectrum').onclick=()=>run(async()=>{const p=await spectrum();change(()=>replace(p),true)});
