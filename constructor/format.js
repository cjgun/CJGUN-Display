'use strict';
const $=id=>document.getElementById(id),units=1048576,keys=['portrait','landscape'];
const titles={portrait:'Вертикальный',landscape:'Горизонтальный'},dimensions={portrait:[480,1920],landscape:[1920,480]};

const textEncoder=new TextEncoder(),encode=s=>textEncoder.encode(s),decode=b=>new TextDecoder('utf-8',{fatal:true}).decode(b);
function ensure(ok,msg='Файл темы повреждён или несовместим'){if(!ok)throw Error(msg)}
const table=Uint32Array.from({length:256},(_,i)=>{for(let k=0;k<8;k++)i=i>>>1^((i&1)?0xedb88320:0);return i});
async function crc(blob){
 const reader=blob.stream().getReader();let c=-1;
 for(;;){let {done,value}=await reader.read();if(done)break;for(const b of value)c=(c>>>8)^table[(c^b)&255]}
 return (~c)>>>0
}
const le=(n,len=4)=>Array.from({length:len},(_,i)=>(n>>>(8*i))&255),short=n=>le(n,2);
async function archive(files){
 const chunks=[],dir=[];let offset=0;
 for(const [name,blob] of files){
 const bytes=encode(name),meta=[20,0,0,0,0,0,0,0,33,0,...le(await crc(blob)),...le(blob.size),...le(blob.size),...short(bytes.length),0,0];
 const head=Uint8Array.from([80,75,3,4,...meta,...bytes]);chunks.push(head,blob);
 dir.push(80,75,1,2,20,0,...meta,...Array(10).fill(0),...le(offset),...bytes);offset+=head.length+blob.size
 }
 return new Blob([...chunks,new Uint8Array(dir),new Uint8Array([80,75,5,6,0,0,0,0,...short(files.length),...short(files.length),...le(dir.length),...le(offset),0,0])],{type:'application/zip'})
}
async function unpack(file){
 ensure(file.size<=304*units&&file.size>=22);
 const read=async(a,n)=>{ensure(a>=0&&a+n<=file.size);return new DataView(await file.slice(a,a+n).arrayBuffer())};
 const end=await read(file.size-22,22);ensure(end.getUint32(0,true)===0x06054b50);
 const count=end.getUint16(10,true);let pos=end.getUint32(16,true);ensure(count>=2&&count<=24);
 const items=new Map();
 for(let index=0;index<count;index++){
 const h=await read(pos,46),u=i=>h.getUint16(i,true),n=i=>h.getUint32(i,true);
 ensure(n(0)===0x02014b50&&[0,8].includes(u(10))&&!(u(8)&1)&&u(28)<=64);
 const name=decode((await read(pos+46,u(28))).buffer);pos+=46+u(28)+u(30)+u(32);
 ensure(!items.has(name)&&/^(assets\/(font\.ttf|([1-9]|1[0-6])\.png)|theme\.json|manifest\.json|background\.png|layouts\/(portrait|landscape)\.json|backgrounds\/(portrait|landscape)\.(png|mp4))$/.test(name));
 const size=n(24),limit=name.startsWith('assets/')?2*units:name.endsWith('mp4')?128*units:name.endsWith('png')?5*units:262144;
 ensure(size<=limit&&size>0);
 const start=n(42),local=await read(start,30);ensure(local.getUint32(0,true)===0x04034b50);
 const at=start+30+local.getUint16(26,true)+local.getUint16(28,true);
 let blob=file.slice(at,at+n(20));ensure(blob.size===n(20));
 if(u(10)===8){
 const reader=blob.stream().pipeThrough(new DecompressionStream('deflate-raw')).getReader();
 const parts=[];let total=0;
 for(;;){const {done,value}=await reader.read();if(done)break;total+=value.length;if(total>size){await reader.cancel();throw Error('Неверный размер ресурса')}parts.push(value)}
 blob=new Blob(parts)
 }
 ensure(blob.size===size&&await crc(blob)===n(16));items.set(name,blob)
 }
 return items
}
function sideOf(w,h){let s=keys.find(k=>dimensions[k][0]===w&&dimensions[k][1]===h);ensure(s,'Поддерживаются только 480×1920 и 1920×480');return s}
async function imageSide(blob){
 const v=new DataView(await blob.slice(0,33).arrayBuffer());ensure(v.getUint32(0)===0x89504e47&&v.getUint8(24)===8&&[2,6].includes(v.getUint8(25))&&!v.getUint8(28));
 const side=sideOf(v.getUint32(16),v.getUint32(20)),img=await createImageBitmap(blob);img.close();return side
}
async function movieSide(blob){
 ensure(blob.size<=128*units&&decode(await blob.slice(4,8).arrayBuffer())==='ftyp','Нужен MP4 H.264 до 128 МиБ');
 const v=document.createElement('video'),src=URL.createObjectURL(blob);v.muted=true;
 try{
 await new Promise((ok,fail)=>{const timer=setTimeout(()=>fail(Error('Не удалось прочитать видео')),8000);v.onloadeddata=()=>{clearTimeout(timer);ok()};v.onerror=()=>{clearTimeout(timer);fail(Error('Браузер не открыл MP4'))};v.src=src});
 return sideOf(v.videoWidth,v.videoHeight)
 }finally{v.removeAttribute('src');v.load();URL.revokeObjectURL(src)}
}
const integer=(n,min,max)=>Number.isInteger(n)&&n>=min&&n<=max;
const channels=a=>Array.isArray(a)&&a.length===3&&a.every(n=>integer(n,0,255));
function validateLayer(l,side){
 const [W,H]=dimensions[side],w=l.widget,k=kind(l),v=props(l);
 ensure(integer(l.opacity,0,100)&&['russo','segoe','mono','bold','custom'].includes(l.font)&&(l.font!=='custom'||k==='text')&&['line','area','bars'].includes(l.plot)&&integer(l.weight,1,12)&&[15,30,60].includes(l.span));
 ensure((l.group==null||integer(l.group,1,65535))&&(l.locked==null||typeof l.locked==='boolean'));
 ensure(l.caption==null||(k==='text'&&typeof l.caption==='string'&&[...l.caption].length<=128&&!/[\x00-\x1f]/.test(l.caption)));
 ensure(integer(w.x,0,W)&&integer(w.y,0,H)&&channels(w.color)&&typeof w.sensor==='string'&&/^[A-Za-z0-9_]{1,32}$/.test(w.sensor)&&Object.keys(w.kind).length===1);
 ensure(l.animation==null||(['pulse','blink'].includes(l.animation.mode)&&integer(l.animation.period,500,10000)));
 if(k==='graphic'){
  ensure(['box','frame','ellipse','line','image'].includes(v.shape)&&integer(v.width,1,W-w.x)&&integer(v.height,1,H-w.y));
  ensure(v.reverse==null||typeof v.reverse==='boolean');
  ensure(v.shape==='image'?integer(v.asset,1,16)&&v.gradient==null:v.asset==null&&(v.gradient==null||channels(v.gradient)))
 }else if(k==='text')ensure(integer(v.size,6,180)&&integer(v.align,0,2)&&typeof v.unit==='boolean'&&integer(v.max_width??0,0,1920));
 else if(k==='ring')ensure(integer(v.radius,2,Math.min(240,w.x,w.y,W-w.x,H-w.y))&&integer(v.thickness,1,v.radius-1)&&channels(v.track)&&integer(v.segments,0,96));
 else ensure(['bar','chart'].includes(k)&&integer(v.width,1,W-w.x)&&integer(v.height,1,H-w.y)&&(k==='chart'||channels(v.track)&&typeof v.reverse==='boolean'));
}
function slots(p){
 const used=new Set();
 for(const pg of Object.values(p.pages))for(const l of pg.layout.design.layers){
  if(l.font==='custom')used.add(0);
  if(props(l).asset)used.add(props(l).asset)
 }
 return [...used].sort((a,b)=>a-b)
}
const assetName=id=>id?'assets/'+id+'.png':'assets/font.ttf';
function verify(project){
 const sides=Object.keys(project.pages);
 ensure(sides.length>=1&&sides.length<=2&&sides.includes(project.first));
 for(const side of sides){
  ensure(keys.includes(side));const {design,seconds}=project.pages[side].layout;
  ensure(typeof seconds==='boolean'&&integer(design.background,0,100)&&Array.isArray(design.layers)&&design.layers.length<=100);
  for(const l of design.layers)validateLayer(l,side)
 }
 for(const id of slots(project))ensure(project.assets?.[id] instanceof Blob&&project.assets[id].size<=2*units,'Не найден ресурс темы')
}
async function loadProject(file){
 const files=await unpack(file),json=async name=>JSON.parse(await files.get(name).text());
 if(files.has('theme.json')){
  const t=await json('theme.json'),side=sideOf(t.width,t.height),png=files.get('background.png');
  ensure(file.size<=6*units&&t.version===1&&files.size===2&&t.widgets?.length<=100&&t.widgets.every(w=>!w.kind.graphic)&&side===await imageSide(png));
  const layout={seconds:!!t.seconds,design:{background:100,layers:t.widgets.map(widget=>style(widget))}};
  const p={pages:{[side]:{layout,png}},videos:{},first:side,name:t.name,overlay:['Пульсар','Север','Магма','Телеметрия'].includes(t.name),effect:'theme'};
  verify(p);return p
 }
 const m=await json('manifest.json'),pages={},videos={};
 ensure(m.version===2&&typeof m.name==='string'&&['theme','movie','contour','aurora'].includes(m.background??'theme')&&Array.isArray(m.layouts)&&m.layouts.length>0&&m.layouts.length<=2&&new Set(m.layouts).size===m.layouts.length);
 for(const side of m.layouts){
  ensure(keys.includes(side));const layout=await json('layouts/'+side+'.json'),png=files.get('backgrounds/'+side+'.png');
  ensure(side===await imageSide(png));pages[side]={layout,png}
 }
 for(const side of m.videos||[]){
  ensure(m.layouts.includes(side)&&!videos[side]);const video=files.get('backgrounds/'+side+'.mp4');await movieSide(video);videos[side]=video
 }
 const ids=slots({pages});
 ensure(files.size===1+2*m.layouts.length+Object.keys(videos).length+ids.length&&(m.background==='movie')===(Object.keys(videos).length>0));
 const p={pages,videos,assets:Object.fromEntries(ids.map(id=>[id,files.get(assetName(id))])),first:m.layouts[0],effect:m.background==='movie'?'theme':m.background||'theme',name:m.name,overlay:!!m.overlay};
 verify(p);await prepareAssets(p);return p
}
async function pack(p){
 verify(p);
 const name=p.name.trim();ensure(name&&[...name].length<=64&&!/[\x00-\x1f]/.test(name),'Впишите название темы');
 const layouts=[p.first,...Object.keys(p.pages).filter(s=>s!==p.first)],videos=layouts.filter(s=>p.videos[s]);
 const json=v=>new Blob([JSON.stringify(v)]);
 const files=[['manifest.json',json({version:2,name,layouts,videos,background:videos.length?'movie':p.effect,overlay:p.overlay})]];
 for(const s of layouts){
  const page=p.pages[s];ensure(json(page.layout).size<=262144,'Слишком большой макет');
  files.push(['layouts/'+s+'.json',json(page.layout)],['backgrounds/'+s+'.png',page.png]);
  if(p.videos[s])files.push(['backgrounds/'+s+'.mp4',p.videos[s]])
 }
 for(const id of slots(p))files.push([assetName(id),p.assets[id]]);
 return archive(files)
}
