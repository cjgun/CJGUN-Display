'use strict';
const icons={
 spark:'M10 3L12.5 9.5L19 12L12.5 14.5L10 21L7.5 14.5L1 12L7.5 9.5ZM19 2V8M16 5H22',shuffle:'M3 6H5C11 6 13 18 18 18H21M17 14L21 18L17 22M3 18H5C11 18 13 6 18 6H21M17 2L21 6L17 10',
 box:'M3 5H21V19H3ZM4 7L6 5M3 13L11 5M3 19L17 5M9 19L21 7M15 19L21 13',frame:'M3 5H21V19H3Z',ellipse:'M2 12A10 7 0 1 0 22 12A10 7 0 1 0 2 12',line:'M4 20L20 4',
 plus:'M12 5V19M5 12H19',minus:'M5 12H19',folder:'M2 19V5H9L12 8H22V19Z M3 11H22',undo:'M8 5L3 10L8 15M4 10H15A6 6 0 0 1 15 22',redo:'M16 5L21 10L16 15M20 10H9A6 6 0 0 0 9 22',download:'M12 3V15M7 10L12 15L17 10M4 15V20H20V15',
 text:'M4 7V4H20V7M12 4V20M8 20H16',sensor:'M2 12H7L10 3L14 21L17 12H22',ring:'M12 3A9 9 0 1 0 21 12M12 7A5 5 0 1 0 17 12M15 5L18 2M19 9L22 7',bar:'M3 8H21V16H3ZM7 8V16M11 8V16M15 8V16',chart:'M3 4V20H21M6 15L10 10L14 13L21 5',image:'M3 4H21V20H3ZM3 17L9 11L13 15L16 12L21 17M15 8h1',
 group:'M3 3H21V21H3ZM7 7H13V13H7ZM11 13V17H17V11H13',split:'M3 3H11V11H3ZM13 13H21V21H13ZM16 4H20V8M8 20H4V16',up:'M5 15L12 8L19 15',down:'M5 9L12 16L19 9',copy:'M8 8H20V21H8ZM4 16H3V3H15V4',trash:'M3 6H21M9 6V3H15V6M5 6L6 21H18L19 6M10 10V17M14 10V17',
 portrait:'M7 2H17V22H7Z',landscape:'M2 7H22V17H2Z',grid:'M3 3H21V21H3ZM9 3V21M15 3V21M3 9H21M3 15H21',snap:'M4 4H9V13A3 3 0 0 0 15 13V4H20V13A8 8 0 0 1 4 13ZM4 8H9M15 8H20',help:'M12 2A10 10 0 1 1 11.99 2M9 9A3 3 0 1 1 14 11L12 13V14M12 17v.1',
 play:'M6 3L21 12L6 21Z',pause:'M8 5V19M16 5V19',fit:'M3 9V3H9M15 3H21V9M21 15V21H15M3 15V21H9',layers:'M2 7L12 2L22 7L12 12ZM2 12L12 17L22 12M2 17L12 22L22 17',
 eye:'M2 12Q12 -2 22 12Q12 26 2 12ZM9 12A3 3 0 1 1 15 12A3 3 0 1 1 9 12',off:'M3 3L21 21M2 12Q12 -2 22 12Q12 26 2 12Z',lock:'M5 10H19V21H5ZM8 10V7A4 4 0 0 1 16 7V10M12 14V17',unlock:'M5 10H19V21H5ZM8 10V7A4 4 0 0 1 16 7',
 left:'M4 3V21M8 7H20V10H8ZM8 14H15V17H8Z',middle:'M12 2V22M3 7H21V10H3ZM7 14H17V17H7Z',right:'M20 3V21M4 7H16V10H4ZM9 14H16V17H9Z',top:'M3 4H21M7 8H10V19H7ZM14 8H17V14H14Z',center:'M2 12H22M7 3H10V21H7ZM14 7H17V17H14Z',bottom:'M3 20H21M7 5H10V16H7ZM14 9H17V16H14Z'
};
const svg=k=>'<svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.8"><path d="'+icons[k]+'"/></svg>';
document.querySelectorAll('[data-i]').forEach(el=>{
 if(!el.textContent)el.setAttribute('aria-label',el.title);
 el.insertAdjacentHTML('afterbegin',svg(el.dataset.i))
});
const clone=structuredClone;
let project,side='portrait',selected=[],drag=null,busy=false,historyBack=[],historyNext=[],clipboard=[],settings=false,pan=false;
const current=()=>layers()[selected[0]],allMovable=()=>selected.length>0&&selected.every(i=>!layers()[i].locked);
function snapshot(){
 const state=clone({project,side,selected,settings});
 // Keep immutable Blobs as cache keys across edits and undo.
 state.project.assets={...project.assets};return state
}
function message(s,bad=false){$('status').textContent=s;$('status').classList.toggle('bad',bad)}
function transaction(s=snapshot()){
 historyBack.push(s);if(historyBack.length>50)historyBack.shift();historyNext=[];
}
function historyStep(redo){
 const from=redo?historyNext:historyBack,to=redo?historyBack:historyNext;
 if(!from.length||drag||busy)return;
 to.push(snapshot());({project,side,selected,settings}=from.pop());refresh(true);message(redo?'Вернул действие':'Действие отменено')
}
let store,draftTimer,clipboardAssets={};
function copySelection(){
 clipboard=clone(chosen());clipboardAssets={...project.assets}
}
function pasteSelection(){
 if(clipboard.some(l=>{
  const id=l.font==='custom'?0:props(l).asset;
  return id!=null&&clipboardAssets[id]!==project.assets?.[id]
 }))return message('Ресурс изменился. Скопируйте слой заново.',true);
 duplicate(clipboard)
}
const dbKey='workspace',storageKey='CJGUN-Constructor-12';
function access(mode,act){
 return new Promise((ok,fail)=>{
 const tx=store.transaction('draft',mode),req=act(tx.objectStore('draft'));
 tx.oncomplete=()=>ok(req.result);tx.onabort=tx.onerror=()=>fail(tx.error)
 })
}
async function restore(){
 try{
 store=await new Promise((ok,fail)=>{
 const req=indexedDB.open(storageKey,1);req.onupgradeneeded=()=>req.result.createObjectStore('draft');
 req.onsuccess=()=>ok(req.result);req.onerror=()=>fail(req.error)
 });
 const data=await access('readonly',s=>s.get(dbKey));
 if(data){verify(data.project);await prepareAssets(data.project);project=data.project;side=project.pages[data.side]?data.side:project.first;$('draft').textContent='Черновик восстановлен'}
 }catch{$('draft').textContent='Черновик недоступен'}
}
async function persist(){
 clearTimeout(draftTimer);draftTimer=0;if(!store||!project)return;
 try{
 const assets=Object.fromEntries(slots(project).map(id=>[id,project.assets[id]]));
 await access('readwrite',s=>s.put({project:{...project,assets},side},dbKey));$('draft').textContent='Сохранено локально'}
 catch{$('draft').textContent='Черновик не сохранён · экспортируйте файл'}
}
function schedule(){
 if(!store)return;
 $('draft').textContent='Сохранение…';clearTimeout(draftTimer);draftTimer=setTimeout(persist,380)
}
window.onpagehide=()=>{if(draftTimer)persist()};
function controls(){
 $('undo').disabled=!historyBack.length;$('redo').disabled=!historyNext.length;
 const move=allMovable(),ids=new Set(selected);
 $('up').disabled=!move||!selected.some(i=>i+1<layers().length&&!ids.has(i+1));
 $('down').disabled=!move||!selected.some(i=>i>0&&!ids.has(i-1));
 $('group').disabled=!move||selected.length<2;$('split').disabled=!move||!selected.some(i=>layers()[i].group);
 $('remove').disabled=!move;$('copy').disabled=!selected.length||selected.length+layers().length>100;
 for(const el of document.querySelectorAll('[data-add]'))el.disabled=layers().length>=100;
 $('count').textContent=layers().length;
 for(const k of keys){
  $(k).classList.toggle('active',side===k);$(k).classList.toggle('missing',!project.pages[k]);
  $(k).title=project.pages[k]?titles[k]+' макет':'Добавить пустой макет'
 }
 $('dimensions').textContent=dims().join(' × ');$('name').value=project.name;
 $('props').classList.toggle('active',!settings);$('page').classList.toggle('active',settings);
 $('fields').hidden=settings;$('settings').hidden=!settings;
 $('first').replaceChildren(...keys.filter(k=>project.pages[k]).map(k=>new Option(titles[k],k)));
 $('first').value=project.first;$('dropPage').disabled=$('first').disabled=Object.keys(project.pages).length<2;
 $('seconds').checked=page().layout.seconds;$('brightness').value=design().background;
 $('overlay').checked=project.overlay;
 const movie=project.videos[side],any=Object.keys(project.videos).length>0;
 $('clearMovie').disabled=!movie;$('clip').textContent=movie?'MP4 · '+(movie.size/units).toFixed(1)+' МиБ':any?'Ролик из второго макета':'H.264 · до 128 МиБ';
 $('effect').value=any?'movie':project.effect;$('effect').disabled=any;
 $('effect').querySelector('[value=movie]').disabled=!any
}
function refresh(full=false,save=true){
 selected=selected.filter(i=>i>=0&&i<layers().length);
 if(full){activateFont(project.assets?.[0]);manual=null;backdrop().catch(e=>message(e.message,true));$('viewport').scrollTo(0,0)}
 controls();stack();inspect();paint();drawOutline();if(save)schedule()
}
function change(fn,full=false){transaction();fn();refresh(full)}
function setSelection(i,extend=false){
 const l=layers()[i],ids=l?.group?layers().flatMap((a,n)=>a.group===l.group?[n]:[]):[i];
 selected=!extend?ids:selected.includes(i)?selected.filter(v=>!ids.includes(v)):[...new Set([...ids,...selected])];
 settings=false;controls();stack();inspect();drawOutline()
}
function iconButton(i,title,callback){
 const b=document.createElement('button');b.innerHTML=svg(i);b.title=title;b.setAttribute('aria-label',title);b.onclick=callback;return b
}
function stack(){
 const box=$('stack'),scroll=box.scrollTop;box.replaceChildren();
 if(!layers().length){const msg=document.createElement('p');msg.textContent='Выберите элемент сверху или перетащите его на холст.';box.append(msg)}
 layers().forEach((l,i)=>{
 const el=document.createElement('div');el.className='layer'+(selected.includes(i)?' selected':'')+(l.opacity?'':' muted');el.dataset.index=i;el.style.setProperty('--tone',hex(l.widget.color));
 const type=displayType(l);
 const item=iconButton(({caption:'text',text:'sensor'})[type]||type,types[type]+' · '+label(l),e=>setSelection(i,e.shiftKey||e.ctrlKey||e.metaKey));
 const title=document.createElement('span');title.textContent=(l.group?'['+l.group+'] ':'')+(label(l)||'Пустая надпись');
 item.className='item';item.append(title);
 const lock=iconButton(l.locked?'lock':'unlock',l.locked?'Разблокировать':'Заблокировать',()=>change(()=>{if(l.locked)delete l.locked;else l.locked=true}));
 lock.className='lock';lock.setAttribute('aria-pressed',String(!!l.locked));
 const show=iconButton(l.opacity?'eye':'off',l.opacity?'Скрыть':'Показать',()=>change(()=>l.opacity=l.opacity?0:100));show.disabled=!!l.locked;
 el.append(item,lock,show);box.prepend(el)
 });
 box.scrollTop=scroll
}
function reveal(){document.querySelector('.layer.selected')?.scrollIntoView({block:'nearest'})}
function groupId(){
 const taken=new Set(layers().map(l=>l.group));let id=1;while(taken.has(id))id++;return id
}
function moveZ(dir){
 if(!allMovable())return;
 change(()=>{
 const chosen=new Set(selected.map(i=>layers()[i])),a=layers();
 for(let i=dir>0?a.length-2:1;i>=0&&i<a.length;i-=dir){
  if(chosen.has(a[i])&&!chosen.has(a[i+dir]))[a[i],a[i+dir]]=[a[i+dir],a[i]]
 }
 selected=a.flatMap((l,i)=>chosen.has(l)?[i]:[])
 });reveal()
}
function duplicate(list){
 if(list.some(l=>props(l).asset&&!project.assets?.[props(l).asset]||l.font==='custom'&&!project.assets?.[0]))return message('Вставьте слой в исходную тему',true);
 if(!list.length||layers().length+list.length>100)return;
 change(()=>{
 const groups=new Map();selected=[];
 for(const l of clone(list)){
  if(l.group){if(!groups.has(l.group))groups.set(l.group,groupId());l.group=groups.get(l.group)}
  delete l.locked;l.widget.x+=12;l.widget.y+=12;normalize(l,true);
  selected.push(layers().length);layers().push(l)
 }
 settings=false
 });reveal()
}
const chosen=()=>layers().filter((l,i)=>selected.includes(i));
function remove(){
 if(!allMovable())return;
 change(()=>{design().layers=layers().filter((l,i)=>!selected.includes(i));selected=[]})
}
function insert(type,point){
 if(layers().length>=100)return;
 change(()=>{
 const [W,H]=dims(),n=layers().length;
 const {x,y}=point||{x:W/2,y:H/2+((n%7)-3)*20};
 const l=makeLayer(type,x,y),k=props(l);
 if(k.width){l.widget.x-=k.width/2;l.widget.y-=k.height/2}
 if(k.size)l.widget.y+=k.size*.35;
 normalize(l,true);layers().push(l);selected=[n];settings=false
 });reveal()
}
function align(how){
 if(!allMovable())return;
 const [W,H]=dims(),boxes=chosen().map(bounds);
 const lo=axis=>Math.min(...boxes.map(b=>b[axis])),hi=(axis,len)=>Math.max(...boxes.map(b=>b[axis]+b[len]));
 const [x,y,r,b]=boxes.length===1?[0,0,W,H]:[lo('x'),lo('y'),hi('x','w'),hi('y','h')];
 change(()=>chosen().forEach((l,i)=>{
 const a=boxes[i],w=l.widget;
 w.x+=({left:x-a.x,middle:(x+r-a.w)/2-a.x,right:r-a.w-a.x})[how]??0;
 w.y+=({top:y-a.y,center:(y+b-a.h)/2-a.y,bottom:b-a.h-a.y})[how]??0;normalize(l,true)
 }))
}
function inspect(){
 const box=$('fields');box.replaceChildren();if(settings)return;
 function section(s){const h=document.createElement('h2');h.textContent=s;box.append(h)}
 function hint(s){const p=document.createElement('p');p.textContent=s;box.append(p)}
 if(!selected.length){section('Холст');hint('Нажмите на слой или выберите его в списке. Ctrl + щелчок добавит объект к выделению.');return}
 if(!allMovable()){
  section('Заблокировано');hint('Снимите замок в списке слоёв, чтобы изменить выделение.');return
 }
 section(selected.length===1?types[displayType(current())]:selected.length+' слоёв');
 const tools=document.createElement('div');tools.className='alignbar';
 ['left','middle','right','top','center','bottom'].forEach((k,i)=>tools.append(iconButton(k,['Влево','По центру X','Вправо','Вверх','По центру Y','Вниз'][i],()=>align(k))));
 box.append(tools);
 if(selected.length>1){hint('Перетаскивайте объекты вместе. Ctrl+G объединяет их в группу.');return}
 const l=current(),w=l.widget,k=props(l),type=kind(l);
 let form;
 const pair=()=>{form=document.createElement('div');form.className='pair';box.append(form)};pair();
 function input(id,label,object,key,config={}){
 const row=document.createElement('label');row.textContent=label;if(config.full)row.className='full';
 const f=document.createElement(config.values?'select':'input');f.id='prop-'+id;
 if(config.values)f.replaceChildren(...Object.entries(config.values).map(([v,n])=>new Option(n,v)));
 else f.type=config.type||'number';
 const old=object[key],number=typeof old==='number'||(!config.values&&f.type==='number');
 if(f.type==='checkbox'){row.className='check';f.checked=old}
 else f.value=config.type==='color'?hex(old):old??0;
 if(config.min!=null){f.min=config.min;f.max=config.max}
 if(config.type==='text')f.maxLength=128;
 let before;
 const update=()=>{
 if(!before)before=snapshot();
 object[key]=f.type==='checkbox'?f.checked:f.type==='color'?rgb(f.value):number?clamp(round(Number(f.value)),config.min??0,config.max??1920):f.value;
 normalize(l,true);paint();drawOutline();stack();
 };
 if(f.type==='range'||f.type==='color'||f.type==='text')f.oninput=update;
 f.onchange=()=>{update();transaction(before);before=null;refresh()};
 row.append(f);form.append(row)
 }
 if(l.caption!=null)input('caption','Текст',l,'caption',{full:true,type:'text'});
 else if(!k.shape){
 const values=Object.fromEntries(Object.entries(sources).filter(([id])=>type==='text'||!(/^(CAP_|TIME|DAY|DATE|CPUMODEL|GPUMODEL)/.test(id))));
 if(!Object.hasOwn(values,w.sensor))values[w.sensor]=w.sensor;
 input('sensor','Источник',w,'sensor',{full:true,values})
 }
 const [W,H]=dims();
 input('x','X, px',w,'x',{min:0,max:W});input('y','Y, px',w,'y',{min:0,max:H});
 if(k.width){input('width','Ширина',k,'width',{min:1,max:W});input('height','Высота',k,'height',{min:1,max:H})}
 if(k.radius){
 input('radius','Радиус',k,'radius',{min:2,max:240});input('thickness','Толщина',k,'thickness',{min:1,max:239});
 input('segments','Сегменты · 0 для сплошного',k,'segments',{full:true,min:0,max:96})
 }
 if(k.size){
 input('size','Размер',k,'size',{min:6,max:180});input('limit','Лимит ширины',k,'max_width',{min:0,max:1920});
 input('font','Шрифт',l,'font',{full:true,values:{russo:'Russo One',segoe:'Segoe UI',mono:'Consolas',bold:'Arial Bold',...(project.assets?.[0]?{custom:'Из темы · TTF'}:{})}});
 const button=document.createElement('button');button.id='typeface';button.className='full';
 button.textContent=project.assets?.[0]?'Заменить TTF в теме':'Загрузить свой TTF';
 button.onclick=()=>$('typeFile').click();form.append(button);
 const note=document.createElement('small');note.className='full';note.textContent='Один TTF на тему, до 2 МиБ. Файл шрифта войдёт в экспорт.';form.append(note);
 input('align','Привязка',k,'align',{values:{0:'Слева',1:'Центр',2:'Справа'}});
 if(l.caption==null)input('unit','Единицы',k,'unit',{type:'checkbox'})
 }
 if(type==='chart'){
 input('plot','График',l,'plot',{full:true,values:{line:'Линия',area:'Заливка',bars:'Столбцы'}});
 input('weight','Толщина',l,'weight',{min:1,max:12});input('span','Отсчёты',l,'span',{values:{15:'15',30:'30',60:'60'}})
 }
 if(type==='bar')input('reverse','Обратная шкала',k,'reverse',{type:'checkbox',full:true});
 section('Оформление');pair();
 if(k.shape!=='image')input('color','Цвет',w,'color',{type:'color',full:!k.track&&!k.gradient});
 if(k.shape&&k.shape!=='image'){
  if(k.gradient)input('gradient','Второй цвет',k,'gradient',{type:'color'});
  const toggle=document.createElement('button');toggle.className='full';toggle.id='gradient';
  toggle.textContent=k.gradient?'Убрать градиент':'Добавить градиент';
  toggle.onclick=()=>change(()=>{if(k.gradient)delete k.gradient;else k.gradient=[154,91,255]});form.append(toggle);
  if(['frame','line'].includes(k.shape))input('weight','Толщина',l,'weight',{min:1,max:12});
  if(k.shape==='line')input('reverse','Наклон',k,'reverse',{type:'checkbox'})
 }
 if(k.track)input('track','Подложка',k,'track',{type:'color'});
 input('opacity','Непрозрачность · '+l.opacity+'%',l,'opacity',{min:0,max:100,type:'range',full:true});
 section('Анимация');pair();
 const row=document.createElement('label');row.className='full';row.textContent='Режим';
 const menu=document.createElement('select');menu.id='motion';
 menu.append(new Option('Без анимации','none'),new Option('Пульсация','pulse'),new Option('Мигание','blink'));
 menu.value=l.animation?.mode||'none';menu.onchange=()=>change(()=>{
  if(menu.value==='none')delete l.animation;
  else l.animation={mode:menu.value,period:l.animation?.period||2000}
 });
 row.append(menu);form.append(row);
 if(l.animation)input('period','Период, мс',l.animation,'period',{full:true,min:500,max:10000})
}
const handles=['nw','ne','se','sw'];
function drawOutline(){
 const target=$('selection');
 const visible=selected.filter(i=>layers()[i]?.opacity);
 const key=visible.join('-')+'*'+(allMovable()&&visible.length===1);
 if(target.dataset.key!==key){
  target.dataset.key=key;target.replaceChildren();
  visible.forEach(i=>{
   const el=document.createElement('div');el.className='outline';target.append(el);
   if(visible.length===1&&allMovable())for(const h of handles){
    const grip=document.createElement('i');grip.className='handle';grip.dataset.handle=h;
    Object.assign(grip.style,{left:h[1]==='e'?'100%':'0%',top:h[0]==='s'?'100%':'0%',cursor:h+'-resize'});el.append(grip)
   }
  })
 }
 visible.forEach((i,n)=>{
  const el=target.children[n],b=bounds(layers()[i]);
  el.classList.toggle('fixed',!!layers()[i].locked);
  Object.assign(el.style,{left:b.x*zoom+'px',top:b.y*zoom+'px',width:b.w*zoom+'px',height:b.h*zoom+'px'})
 })
}
function point(e){const r=board.getBoundingClientRect();return {x:(e.clientX-r.left)/zoom,y:(e.clientY-r.top)/zoom}}
function hit(p){
 for(let i=layers().length-1;i>=0;i--){
  const l=layers()[i];if(!l.opacity||l.locked)continue;
  const b=bounds(l),k=props(l),tol=3/zoom;
  if(k.radius){
   const r=Math.hypot(p.x-l.widget.x,p.y-l.widget.y);
   if(r<=k.radius+tol&&r>=k.radius-k.thickness-tol)return i
  }else if(p.x>=b.x-tol&&p.y>=b.y-tol&&p.x<=b.x+b.w+tol&&p.y<=b.y+b.h+tol)return i
 }
 return -1
}
function slide(list,dx,dy){
 const [W,H]=dims(),boxes=list.map(bounds);
 const limit=(v,min,max)=>clamp(round(v),Math.min(0,Math.ceil(min)),Math.max(0,Math.floor(max)));
 dx=limit(dx,-Math.min(...boxes.map(b=>b.x)),W-Math.max(...boxes.map(b=>b.x+b.w)));
 dy=limit(dy,-Math.min(...boxes.map(b=>b.y)),H-Math.max(...boxes.map(b=>b.y+b.h)));
 list.forEach((src,n)=>{
  const l=layers()[selected[n]];l.widget.x=src.widget.x+dx;l.widget.y=src.widget.y+dy;normalize(l)
 })
}
function stretch(l,src,h,dx,dy){
 const b=bounds(src),k=props(l),w=l.widget,e=h[1]==='e',s=h[0]==='s';
 const width=Math.max(2,b.w+(e?dx:-dx)),height=Math.max(2,b.h+(s?dy:-dy));
 if(k.radius){
  k.radius=clamp(round(Math.max(width,height)/2),2,240);
  k.thickness=Math.min(k.radius-1,props(src).thickness);
  w.x=b.x+(e?k.radius:b.w-k.radius);w.y=b.y+(s?k.radius:b.h-k.radius)
 }else if(k.size){
  const ratio=Math.abs(dx/b.w)>Math.abs(dy/b.h)?width/b.w:height/b.h;
  k.size=clamp(round(textInfo(src).px*ratio),6,180);
  if(k.max_width)k.max_width=clamp(round(b.w*ratio),6,dims()[0]);
  const next=bounds(l);w.x=b.x+(e?0:b.w-next.w)+next.w*k.align/2;w.y=b.y+(s?0:b.h-next.h)+next.h*.8
 }else{
  k.width=width;k.height=height;w.x=b.x+(e?0:b.w-width);w.y=b.y+(s?0:b.h-height)
 }
 normalize(l,true)
}
board.onpointerdown=e=>{
 if(drag||busy||pan||e.button!==0)return;
 const start=point(e),handle=e.target.dataset.handle,i=hit(start);
 if(!handle){
  if(i<0){selected=[];refresh(false,false);return}
  if(e.ctrlKey||e.shiftKey||e.metaKey){setSelection(i,true);return}
  if(!selected.includes(i))setSelection(i)
 }
 if(!allMovable())return;
 drag={handle,start,id:e.pointerId,original:selected.map(i=>clone(layers()[i])),before:snapshot()};
 board.setPointerCapture(e.pointerId)
};
board.onpointermove=e=>{
 if(!drag){board.style.cursor=pan?'grab':hit(point(e))>=0?'move':'default';return}
 if(drag.id!==e.pointerId)return;
 const p=point(e),step=n=>snapping&&!e.altKey?round(n/10)*10:round(n),o=drag.original[0].widget;
 const dx=step(o.x+p.x-drag.start.x)-o.x,dy=step(o.y+p.y-drag.start.y)-o.y;
 if(drag.handle)stretch(current(),drag.original[0],drag.handle,dx,dy);
 else slide(drag.original,dx,dy);
 drag.changed=true;paint();drawOutline();
 const w=current().widget;
 for(const [key,n] of Object.entries({x:w.x,y:w.y,...props(current())})){
  const input=$('prop-'+key);if(input&&typeof n==='number')input.value=n
 }
};
function finishDrag(cancel){
 if(!drag)return;
 const d=drag;drag=null;
 if(cancel)project=d.before.project;
 else if(d.changed)transaction(d.before);
 refresh(false,d.changed&&!cancel)
}
board.onlostpointercapture=()=>finishDrag(false);
board.onpointercancel=()=>finishDrag(true);
const viewport=$('viewport');
viewport.addEventListener('pointerdown',e=>{
 if(!pan&&e.button!==1)return;
 e.preventDefault();e.stopPropagation();viewport.setPointerCapture(e.pointerId);
 const x=viewport.scrollLeft+e.clientX,y=viewport.scrollTop+e.clientY;
 viewport.onpointermove=ev=>viewport.scrollTo(x-ev.clientX,y-ev.clientY);
 viewport.onlostpointercapture=()=>viewport.onpointermove=null
},true);
viewport.onwheel=e=>{if(e.ctrlKey){e.preventDefault();adjustZoom(e.deltaY<0?1.2:1/1.2)}};
for(const b of document.querySelectorAll('[data-add]')){
 b.draggable=true;b.onclick=()=>insert(b.dataset.add);
 b.ondragstart=e=>e.dataTransfer.setData('application/x-cjgun',b.dataset.add)
}
board.ondragover=e=>e.preventDefault();
board.ondrop=e=>{
 e.preventDefault();const type=e.dataTransfer.getData('application/x-cjgun');
 if(e.dataTransfer.files[0]){const file=e.dataTransfer.files[0],pos=point(e);run(()=>insertImage(file,pos))}
 else if(type!=='image'&&Object.hasOwn(types,type))insert(type,point(e))
};
$('undo').onclick=()=>historyStep(false);$('redo').onclick=()=>historyStep(true);
$('up').onclick=()=>moveZ(1);$('down').onclick=()=>moveZ(-1);
$('remove').onclick=remove;$('copy').onclick=()=>duplicate(chosen());
$('group').onclick=()=>change(()=>{const id=groupId();for(const l of chosen())l.group=id});
$('split').onclick=()=>change(()=>{for(const l of chosen())delete l.group});
$('props').onclick=()=>{settings=false;controls();inspect()};
$('back').onclick=$('page').onclick=()=>{settings=true;controls();$('settings').scrollIntoView({block:'nearest'})};
$('grid').onclick=()=>{$('mesh').hidden=!(showMesh=!showMesh);$('grid').setAttribute('aria-pressed',String(showMesh))};
$('snap').onclick=()=>{$('snap').setAttribute('aria-pressed',String(snapping=!snapping))};
$('play').onclick=()=>{
 playing=!playing;
 $('play').innerHTML=svg(playing?'pause':'play');$('play').title=playing?'Пауза':'Продолжить';
 if(!video.hidden){if(playing)video.play().catch(()=>{});else video.pause()}
};
$('fit').onclick=$('scale').onclick=()=>adjustZoom(0);
$('in').onclick=()=>adjustZoom(1.25);$('out').onclick=()=>adjustZoom(.8);
$('help').onclick=()=>$('guide').showModal();
new ResizeObserver(resize).observe(viewport);
function replace(p,s=p.first){
 clipboard=[];clipboardAssets={};project=p;side=s;selected=[];settings=false;
}
async function run(fn){
 if(busy||drag)return;
 busy=true;document.querySelector('main').inert=true;document.querySelector('header').inert=true;
 try{await fn()}catch(err){message(err.message||'Ошибка чтения файла',true)}
 finally{busy=false;document.querySelector('main').inert=false;document.querySelector('header').inert=false}
}
$('new').onclick=()=>run(async()=>{
 const p=await blank(side);
 change(()=>replace({pages:{[side]:p},first:side,videos:{},overlay:false,effect:'theme',name:'Моя тема'}),true);
 message('Чистый холст. Перетащите первый элемент.')
});
$('template').onclick=()=>run(async()=>{const p=await example();change(()=>replace(p),true)});
for(const s of keys)$(s).onclick=()=>run(async()=>{
 if(s===side)return;
 if(!project.pages[s]){
  const p=await blank(s);
  change(()=>{project.pages[s]=p;side=s;selected=[]},true);
  message('Добавлен независимый макет. Вторую ориентацию можно убрать в разделе «Макет».')
 }else{side=s;selected=[];refresh(true)}
});
$('dropPage').onclick=()=>change(()=>{
 delete project.pages[side];delete project.videos[side];side=project.first=Object.keys(project.pages)[0];selected=[]
},true);
$('name').onchange=e=>change(()=>project.name=e.target.value);
$('first').onchange=e=>change(()=>project.first=e.target.value);
$('seconds').onchange=e=>change(()=>page().layout.seconds=e.target.checked);
$('brightness').oninput=e=>under.style.opacity=+e.target.value/100;
$('brightness').onchange=e=>{change(()=>design().background=+e.target.value);dim()};
$('overlay').onchange=e=>change(()=>project.overlay=e.target.checked,true);
$('effect').onchange=e=>{change(()=>project.effect=e.target.value);message('Процедурные эффекты видны в CJGUN Display.')};
$('solid').onchange=e=>run(async()=>{
 const color=e.target.value,png=await makePNG(side,(c,w,h)=>{c.fillStyle=color;c.fillRect(0,0,w,h)});
 change(()=>{page().png=png;project.overlay=false},true)
});
let merging=false;
$('open').onclick=()=>{merging=false;$('file').click()};
$('merge').onclick=()=>{merging=true;$('file').click()};
$('picture').onclick=()=>$('imageFile').click();
$('movie').onclick=()=>$('movieFile').click();
$('clearMovie').onclick=()=>change(()=>{delete project.videos[side];project.effect='theme'},true);
function fileChoice(id,handler){
 $(id).onchange=e=>{
  const file=e.target.files[0];e.target.value='';if(!file)return;
  run(async()=>{message('Чтение файла…');await handler(file);message('Файл загружен. Исходник останется без изменений.')})
 }
}
fileChoice('file',async file=>{
 const merge=merging;merging=false;const p=await loadProject(file);
 if(merge){
  ensure(Object.keys(p.pages).length===1&&!Object.keys(p.videos).length&&!slots(p).length,'Добавьте одиночный статичный макет');
  change(()=>{side=p.first;project.pages[side]=p.pages[side];selected=[];settings=true},true)
 }else change(()=>replace(p),true)
});
$('logo').onclick=()=>$('logoFile').click();
fileChoice('logoFile',file=>insertImage(file));
fileChoice('typeFile',async file=>{
 ensure(current()&&kind(current())==='text');
 await decodeFont(file);
 change(()=>{project.assets??={};project.assets[0]=file;current().font='custom';activateFont(file)})
});
fileChoice('movieFile',async file=>{
 ensure(side===await movieSide(file),'Проверьте ориентацию видео');
 change(()=>{project.videos[side]=file;project.effect='theme'},true)
});
fileChoice('imageFile',async file=>{
 ensure(file.size<=20*units&&['image/jpeg','image/webp','image/png'].includes(file.type),'Выберите PNG, JPEG или WebP до 20 МиБ');
 const image=await createImageBitmap(file);
 const blob=await makePNG(side,(g,W,H)=>{
  const z=Math.max(W/image.width,H/image.height),w=image.width*z,h=image.height*z;
  g.drawImage(image,(W-w)/2,(H-h)/2,w,h)
 });image.close();change(()=>page().png=blob,true)
});
$('save').onclick=()=>run(async()=>{
 message('Сохранение .cjtheme…');const blob=await pack(project);
 const a=document.createElement('a');a.href=URL.createObjectURL(blob);a.download=project.name.replace(/[\\/:*?"<>|]/g,'_')+'.cjtheme';a.click();setTimeout(()=>URL.revokeObjectURL(a.href),60000);
 message('Готово · '+(blob.size/units).toFixed(2)+' МиБ · открывается в Display Alpha.12')
});
document.addEventListener('keydown',e=>{
 if(!project||busy||$('guide').open||$('catalog').open||$('generator').open)return;
 const mod=e.ctrlKey||e.metaKey;
 if(drag){if(e.key==='Escape')finishDrag(true);return}
 if(mod&&e.code==='KeyS'){e.preventDefault();e.target.blur();$('save').click();return}
 if(e.target.matches('input,select,textarea'))return;
 const actions={KeyZ:()=>historyStep(e.shiftKey),KeyY:()=>historyStep(true),KeyG:()=>$(e.shiftKey?'split':'group').click(),KeyD:()=>duplicate(chosen()),KeyC:copySelection,KeyV:pasteSelection,KeyA:()=>{selected=layers().flatMap((l,i)=>l.locked?[]:[i]);settings=false;refresh(false,false)}};
 if(mod&&actions[e.code]){e.preventDefault();actions[e.code]();return}
 if(e.code==='Space'){pan=true;e.preventDefault()}
 if(e.code==='Delete'||e.code==='Backspace'){e.preventDefault();remove()}
 if(e.key==='Escape'){selected=[];refresh(false,false)}
 if(e.code.startsWith('Arrow')&&allMovable()){
  e.preventDefault();const d=e.shiftKey?10:1,dx=({ArrowLeft:-d,ArrowRight:d})[e.code]||0,dy=({ArrowUp:-d,ArrowDown:d})[e.code]||0;
  change(()=>slide(selected.map(i=>clone(layers()[i])),dx,dy))
 }
});
document.onkeyup=e=>{if(e.code==='Space')pan=false};
window.onblur=()=>pan=false;
async function start(){
 await document.fonts.load('36px Russo').catch(()=>{});await restore();
 if(!project){project=await example();selected=[5]}
 refresh(true,false);message('Демо-данные · Ctrl для выделения нескольких слоёв · ? для справки');
 setInterval(()=>paintLoop(performance.now()),85)
}
run(start)
