'use strict';
const $=id=>document.getElementById(id);
const all=s=>Array.from(document.querySelectorAll(s));
// Keep native editing actions in text fields, suppress browser commands in the desktop UI.
document.addEventListener('contextmenu',event=>{
 if(!event.target.closest('input:not([type]),input[type=text],input[type=search],input[type=number],textarea,[contenteditable=true]'))event.preventDefault()
});
const icons={
 screen:'M3 4H21V17H3ZM12 17V21M8 21H16',
 signal:'M2 12H7L10 3L14 21L17 12H22',
 usb:'M12 22V3M9 6L12 3L15 6M12 17L6 13V9M12 14L18 10V7M5 8H7V10H5ZM17 6H19V8H17Z',
 refresh:'M20 5V11H14M20 11A8 8 0 1 0 18 18',
 leaf:'M20 3C18 6 6 2 4 12C2 22 17 23 19 13Q21 8 20 3ZM3 22L14 11',
 flip:'M3 9A9 9 0 1 1 4 17M3 3V9H9',
 sun:'M16 12A4 4 0 1 1 8 12A4 4 0 1 1 16 12M12 1V4M12 20V23M1 12H4M20 12H23M4 4L6 6M18 18L20 20M4 20L6 18M18 6L20 4',
 import:'M12 16V3M7 8L12 3L17 8M3 14V21H21V14',
 play:'M6 4L19 12L6 20Z',stop:'M5 5H19V19H5Z',
 send:'M2 5H22V18H2ZM8 21H16M9 12L11 14L16 9',
 min:'M4 16H20',layers:'M2 7L12 2L22 7L12 12ZM2 12L12 17L22 12M2 17L12 22L22 17',zoom:'M3 9V3H9M15 3H21V9M21 15V21H15M9 21H3V15',sliders:'M2 7H8M12 7H22M2 17H14M18 17H22M8 4H12V10H8ZM14 14H18V20H14Z',
 check:'M4 12L9 17L20 6'
};
const icon=k=>'<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="'+icons[k]+'"/></svg>';
all('[data-icon]').forEach(i=>i.innerHTML=icon(i.dataset.icon));
all('.check').forEach(i=>i.innerHTML=icon('check'));
const text=(el,v)=>{if(el.textContent!==v)el.textContent=v};
const put=(id,v)=>text($(id),v);
const fmt=(n,u='',p=0)=>Number.isFinite(n)?Number(n.toFixed(p)).toLocaleString('ru-RU',{useGrouping:false})+u:'-';
let view={}, busy=false, again=false, sending=false,tab='screen',trail=[],prevSample,activeFilter='Все',draft=null,slot=0,metricMap={},pendingLayout=false;
const defaults=['CPULOAD','GPULOAD','GPUTEMP','GPUPWR','RAM_GB','GPURAM','DOWNDSPEED','UPSPEED'];
function post(cmd,options={}){window.ipc.postMessage(JSON.stringify({cmd,...options}))}
function list(id,rows){
 const out=$(id);
 if(!out.children.length){
   rows.forEach(([key])=>{let a=document.createElement('article');a.append(key,document.createElement('b'));out.append(a)});
 }
 rows.forEach(([,v],i)=>text(out.children[i].lastChild,v));
}
function dial(id){
 let s='<svg viewBox="0 0 200 176" font-family="Russo" text-anchor="middle" fill="#eaffff">';
 for(let j=0;j<2;j++)s+='<circle cx="100" cy="99" r="'+(96-j*17)+'" stroke="var(--accent)" fill="none" stroke-opacity=".27" stroke-dasharray="'+(j?'0':'12 3')+'"/>';
 s+='<path id="'+id+'Arc" d="M37 162 A89 89 0 1 1 163 162" fill="none" pathLength="100" stroke="#1b364c" stroke-width="10" stroke-dasharray="1.55 .45"/>';
 for(let n=0;n<=50;n++){
  let a=-135+n*5.4,r=a*Math.PI/180;
  s+='<path transform="rotate('+a+' 100 99)" d="M100 22V'+(n%5?26:31)+'" stroke="'+(n%5?'#597589':'#e2f5ff')+'" stroke-width="'+(n%5?1:1.75)+'"/>';
  if(n%5===0)s+='<text x="'+(100+59*Math.sin(r))+'" y="'+(102-59*Math.cos(r))+'" font-size="8.5" fill="#b9d1e5">'+(n*2)+'</text>';
 }
 s+='<path class="lit" d="M37 162 A89 89 0 1 1 163 162" fill="none" pathLength="100" stroke="var(--accent)" stroke-width="10" stroke-dasharray="0 100"/>';
 for(let n=1;n<50;n++)s+='<path transform="rotate('+(-135+n*5.4)+' 100 99)" d="M100 4V16" stroke="#07111d" stroke-width="1.7"/>';
 s+='<text class="number" x="100" y="109" font-size="37">-</text><text x="100" y="127" font-size="10" fill="var(--accent)">ЗАГРУЗКА %</text><text class="extra" x="100" y="161" font-size="14" fill="#e8f4ff"></text></svg>';
 const root=$(id);
 root.innerHTML=s+'<div class="rotor"><div class="needle"></div></div>';
 const lit=root.querySelector('.lit'),needle=root.querySelector('.needle'),number=root.querySelector('.number'),extra=root.querySelector('.extra');
 let last;
 return (value,detail)=>{
   const n=Math.max(0,Math.min(100,value||0));
   if(last!==n){lit.style.strokeDasharray=n+' '+(100-n);needle.style.transform='rotate('+(-135+n*2.7)+'deg)';last=n}
   needle.style.opacity=Number.isFinite(value)?1:0;
   text(number,fmt(value));text(extra,detail);
 }
}
const cpu=dial('cpu'),gpu=dial('gpu');
function memory(id,m){
 const n=m?.[1]>0?100*m[0]/m[1]:null;
 put(id+'Value',fmt(n,'%'));
 put(id+'Info',n==null?'-':fmt(m[0],'',1)+' / '+fmt(m[1],' ГБ',1));
 $(id).style.transform='scaleX('+Math.min(1,(n||0)/100)+')';
}
function graph(){
 const scale=Math.max(1,...trail.flat().filter(Number.isFinite))*1.12;
 const paths=$('traces').querySelectorAll('path');
 for(let i=0;i<2;i++){
  const points=trail.map((v,k)=>[400-(trail.length-1-k)*400/59,Number.isFinite(v[i])?110-108*v[i]/scale:null]);
  let line='',area='',start;
  points.forEach(([x,y],j)=>{
   if(y===null)return;
   const move=!j||points[j-1][1]===null;
   if(move)start=x;
   line+=(move?'M':'L')+x+' '+y;
   area+=(move?'M'+x+' 112L':'L')+x+' '+y;
   if(j===points.length-1||points[j+1][1]===null)area+='L'+x+' 112Z';
  });
  paths[i].setAttribute('d',area);paths[i+2].setAttribute('d',line);
 }
}
function dashboard(s){
 const d=s.data,g=d.gpu||{};
 cpu(d.cpu,d.uptime!=null?Math.floor(d.uptime/3600)+' ч '+Math.floor(d.uptime%3600/60)+' мин':'');
 gpu(g.load,fmt(g.temp,'°C')+'   '+fmt(g.watts,' Вт'));
 put('cpuName',(d.processor||'Процессор').replace(/AMD |Intel\(R\) | CPU.*/g,'').split(' Processor')[0].split(' 16-Core')[0]);
 put('gpuName',(g.name||'Нет данных GPU').replace('NVIDIA GeForce ',''));
 memory('ram',d.memory);memory('vram',g.memory);
 put('down',fmt(d.down,' Мбит/с',1));put('up',fmt(d.up,' Мбит/с',1));
 put('spanTime',trail.length+' / 60');
 graph();
}
const filterNames=['Все','CPU','GPU','Память','Сеть','Диски','Плата','Система'];
filterNames.forEach(group=>{
 const b=document.createElement('button');text(b,group);$('filter').append(b);
 b.onclick=()=>{activeFilter=group;rows(true)};
});
let keys='';
function rows(reset=false){
 const q=$('search').value.toLowerCase().trim();
 const entries=Object.entries(metricMap).filter(([id,m])=>m&&!id.startsWith('SLOT_')&&(activeFilter==='Все'||m.group===activeFilter)&&[m.name,id,m.group].join(' ').toLowerCase().includes(q));
 entries.sort((a,b)=>filterNames.indexOf(a[1].group)-filterNames.indexOf(b[1].group)||a[1].name.localeCompare(b[1].name,'ru'));
 const sig=entries.map(e=>e[0]).join(',');
 if(keys!==sig||reset){
  keys=sig;
  all('#filter button').forEach(b=>b.classList.toggle('selected',b.textContent===activeFilter));
  const box=$('metrics');box.replaceChildren();
  for(const [id,m] of entries){
    const row=document.createElement('button');row.dataset.key=id;
    row.append(document.createElement('span'),document.createElement('small'),document.createElement('b'));
    text(row.children[0],m.name);text(row.children[1],id);
    row.onclick=()=>{draft[slot]=id;slot=(slot+1)%8;drawSlots()};
    box.append(row);
  }
  if(!entries.length)box.textContent=activeFilter==='Плата'&&!q?'Для температур, напряжений и оборотов запустите LibreHardwareMonitor с поддержкой WMI. Показания зависят от платы.':'Датчики не найдены';
 }
 put('total',entries.filter(([,m])=>m.value!=null).length+' / '+entries.length);
 entries.forEach(([,m],i)=>{const b=$('metrics').children[i];text(b.lastChild,m.formatted);b.classList.toggle('missing',m.value==null)});
 drawSlots();
}
function drawSlots(){
 if(!draft)draft=[...(view.slots||defaults)];
 draft.forEach((id,i)=>{
  if(!$('slots').children[i]){
   const b=document.createElement('button');b.append(document.createElement('span'),document.createElement('div'),document.createElement('b'));text(b.firstChild,'0'+(i+1));b.onclick=()=>{slot=i;drawSlots()};$('slots').append(b);
  }
  const b=$('slots').children[i];b.classList.toggle('selected',slot===i);
  text(b.children[1],metricMap[id]?.name||id);
  text(b.lastChild,metricMap[id]?.formatted||'-');
 });
}
$('search').oninput=()=>rows(true);
$('reset').onclick=()=>{draft=[...defaults];slot=0;drawSlots()};
$('apply').onclick=()=>{pendingLayout=true;$('apply').disabled=true;post('layout',{slots:[...draft]})};
const videoOptions=s=>s.video||{mode:'still',fps:30};
const sendOptions=options=>post('video',{options:{...videoOptions(view),...options}});
all('[data-output]').forEach(b=>b.onclick=()=>{
 if(b.getAttribute('aria-pressed')!=='true')sendOptions({mode:b.dataset.output})
});
all('[data-fps]').forEach(b=>b.onclick=()=>sendOptions({fps:Number(b.dataset.fps)}));
$('encoderChoice').onchange=e=>sendOptions({mode:e.target.value});
$('model').onchange=e=>post('compact',{enabled:e.target.value==='small'});
$('pickMovie').onclick=()=>post('chooseMovie');
$('backdrop').onchange=e=>sendOptions({background:e.target.value,mode:videoOptions(view).mode==='still'?'auto':videoOptions(view).mode});
$('transport').onclick=()=>selectTab('info');
$('showPanel').onclick=()=>selectTab('screen');
$('stopOutput').onclick=()=>{if(view.live&&!view.pending)post('stop')};
$('diagnostics').ontoggle=()=>{if(tab==='info')info(view)};
function info(s){
 const v=videoOptions(s),stream=s.stream||{},locked=!!(s.pending||s.live);
 const still=v.mode==='still';
 $('releasePanel').hidden=!s.canReconnect;
 $('deviceChoice').hidden=document.querySelector('.cadence').hidden=still;
 $('encoderChoice').disabled=locked||still;
 $('encoderChoice').value=still?'auto':v.mode;
 $('model').value=s.compact?'small':'large';
 $('model').disabled=locked||s.scene>=4;
 $('model').title=s.scene>=4?'Для смены панели выберите встроенную тему':'Модель панели';
 $('smallHint').hidden=!s.compact;
 $('videoControls').hidden=!!s.compact;
 $('pickMovie').disabled=$('backdrop').disabled=locked;
 $('bundleOption').hidden=$('bundleOption').disabled=!s.bundled;
 $('backdrop').value=v.background||'theme';
 $('movieOption').disabled=!s.hasMovie;
 put('movieHint',still?'Выбор фона с движением включит режим «Видео».':v.background==='bundle'?'Видео встроено в тему. Отдельный файл не нужен.':v.background==='movie'?'MP4 воспроизводится по кругу без звука.':['aurora','contour'].includes(v.background)?'Для просмотра нажмите «Анимация» на вкладке «Панель».':'MP4 без звука, до 128 МиБ. Размер 480 × 1920 или 1920 × 480.');
 all('[data-output]').forEach(b=>{
   b.disabled=locked;b.setAttribute('aria-pressed',String(b.dataset.output===(still?'still':'auto')));
 });
 all('[data-fps]').forEach(b=>{
   b.disabled=locked||v.mode==='still';b.setAttribute('aria-pressed',String(Number(b.dataset.fps)===v.fps));
 });
 $('policy').parentElement.hidden=!locked&&s.scene<4;
 $('stopOutput').hidden=!s.live||!!s.pending;
 put('policy',s.pending?'Идёт обмен с панелью.':s.live?'Остановите вывод, чтобы изменить настройки изображения.':'Для смены модели выберите встроенную тему.');
 list('panelStatus',[
  ['Вывод',s.waiting?'Переподключение':s.live?'Включён':s.pending?'Обмен с панелью':'Остановлен'],
  ['Тема',s.name],['Размер макета',s.w+' × '+s.h],['Яркость',s.brightness+'%'],
  ['Поворот',((s.w>s.h?90:0)+(s.flip?180:0))+'°']
 ]);
 if(!$('diagnostics').open)return;
 put('actualRate',s.live&&!s.waiting&&s.actual?fmt(s.actual,' кадр/с',1):'-');
 put('usbTime',fmt(s.transfer,' мс'));
 list('details',[['Интерфейс',s.compact?'COM · 1A86 / 5722':'WinUSB · 1CBE / 0088'],['Найдено панелей',s.count??'-'],['Разрешение USB',s.compact?s.w+' × '+s.h:'480 × 1920']]);
 list('cost',[['Формат',s.format],['Кодировщик',stream.encoder||'-'],['Выбор',stream.fps?(stream.cached?'Из кэша':'После проверки'):'-'],['Частота потока',stream.fps?stream.fps+' кадр/с':'-'],['Очередь панели',stream.fps?stream.depth:'-'],[s.compact?'Записано кадров':'Подтверждено кадров',s.sent],['Размер кадра',fmt(s.bytes/1024,' КиБ',1)],['Опрос датчиков',fmt(s.sampleUs/1000,' мс',2)],['Интервал опроса',s.ms+' мс'],['Подготовка кадра',fmt((stream.fps?stream.encode_us:s.us)/1000,' мс',2)]]);
 put('diagnosis',s.compact?'Поддерживается USB35INCHIPSV2. Проверяйте изображение на экране.':stream.fallback||'Частота рассчитана по ответам USB. Время отрисовки на самой панели не измеряется.');
}
function selectTab(name){
 if(editing){leaveEditor(()=>selectTab(name));return}
 if(name===tab)return;
 tab=name;syncMotion();
 all('[data-tab]').forEach(b=>{const on=tab===b.dataset.tab;b.classList.toggle('selected',on);$(b.dataset.tab).hidden=!on});
 post('inspect',{enabled:tab==='sensors'});
 if(view.seq)update(view);
}
all('[data-tab]').forEach(el=>el.onclick=()=>selectTab(el.dataset.tab));
$('edit').onclick=()=>selectTab('sensors');
let lastFrame=0,paintedSample;
function update(s){
 if(!s.seq)return;
 const autoVideo=s.video?.background==='bundle'&&(view?.generation!==s.generation||view?.video?.background!=='bundle');
 view=s;syncStudio(s);syncGallery(s);syncFavorites(s);pinStatus(s);
 if(autoVideo&&!editing){playing=true;syncMotion(true)}
 if(s.data.metrics)metricMap=s.data.metrics;
 if(pendingLayout&&s.scene===3&&s.slots?.every((id,i)=>draft[i]===id)){
   pendingLayout=false;selectTab('screen');return
 }
 const d=s.data,live=s.live;
 const opts=videoOptions(s);
 put('transport',s.compact?'RGB565':s.stream?.fps?'H.264 · '+fmt(s.actual||s.stream.fps,' кадр/с',1):s.stream?.fallback?'Кадры':opts.mode==='still'?'Кадры':'H.264 · '+opts.fps);
 $('transport').classList.toggle('motion',!!s.stream?.fps);
 if(prevSample!==(s.sample??s.seq)){
  prevSample=s.sample??s.seq;
  trail.push([d.down,d.up]);if(trail.length>60)trail.shift();
 }
 if(tab==='screen'){
  if(lastFrame!==s.seq){
   $('screen').classList.toggle('vertical',s.w<s.h);
   if(!motionActive()&&!editing)$('frame').src='/preview?seq='+s.seq;
   lastFrame=s.seq;
   if(!motionActive()&&!editing&&$('large').open)$('bigFrame').src='/frame?seq='+s.seq;
  }
  if(paintedSample!==prevSample){dashboard(s);paintedSample=prevSample}
 } else if(tab==='sensors'){rows()}else info(s);
 put('time',d.time||'');
 $('startup').checked=!!s.startup;
 put('mode',s.waiting?'Переподключение USB':live?'Вывод на панель':s.pending?'Обмен с USB':s.vendor?'Запущена TURZX':s.count===1?'Панель найдена':'Предпросмотр');
 $('led').classList.toggle('on',!s.waiting&&(live||s.count===1&&!s.vendor));
 put('modelName',s.compact?'TURZX 3,5″':'TURZX 8,8″');
 $('screen').classList.toggle('smallPanel',!!s.compact);
 $('frame').classList.toggle('inverted',!!s.compact&&!!s.flip);
 $('bigFrame').classList.toggle('inverted',!!s.compact&&!!s.flip);
 put('dim',s.w+' × '+s.h);
 put('themeName',s.name);
 const landscape=s.w>s.h;
 $('orientation').value=landscape?'landscape':'portrait';
 $('orientation').disabled=(s.scene>=4&&!s.paired)||s.pending;
 $('orientation').title=s.scene>=4&&!s.paired?'У файла темы одна компоновка':'Переключить макет темы';
 $('flip').disabled=s.pending;
 $('black').disabled=s.pending||s.scene>=4||!!(s.stream?.fps&&opts.background&&opts.background!=='theme');
 $('black').title=s.scene>=4?'Только для встроенных тем':'Переключить между фоном темы и чистым чёрным';
 $('black').setAttribute('aria-pressed',String(s.scene<4&&!!s.black));
 $('large').classList.toggle('landscape',landscape&&!s.compact);
 put('angle',((landscape?90:0)+(s.flip?180:0))+'°');
 $('rate').value=String(s.ms);
 if(document.activeElement!==$('brightness')){
  $('brightness').value=s.brightness;put('level',s.brightness+'%');
 }
 put('startLabel',live?'Остановить':'Запустить');
 if($('start').classList.contains('stop')!==live||!$('start').firstElementChild.firstChild)$('start').firstElementChild.innerHTML=icon(live?'stop':'play');
 $('start').classList.toggle('stop',live);
 const unavailable=s.vendor||s.count!==1||s.pending;
 $('once').disabled=live||unavailable||sending;
 $('start').disabled=!live&&(unavailable||sending);
 $('export').disabled=live||s.pending||!!s.compact||editing;
 $('load').disabled=!!s.compact||editing;
 $('load').title=s.compact?'Для панели 3,5″ доступны только встроенные темы':'Посмотреть темы и открыть файл .cjtheme';
 $('export').title=live?'Остановите вывод для экспорта':editing?'Примените правки и выйдите из редактора':'Сохранить .cjtheme v2 с выбранным фоном и применёнными слоями';
 $('apply').disabled=live||s.pending||pendingLayout;
 put('hint',live?'Остановите вывод для настройки':'Сохраняет выбор и открывает предпросмотр');
 put('note',s.note||s.stream?.fallback||(s.waiting?'Ожидание панели':'')||(s.pending?'Ожидание ответа панели':live&&s.busy&&opts.mode!=='still'&&!s.stream?.fps?'Проверка кодировщика':live?'Кадры отправляются по USB':s.vendor?'Закройте TURZX и обновите подключение':
    s.count===null?'Не удалось проверить USB':s.count===0?'Подключите панель для вывода по USB':
    s.count>1?'Оставьте подключённой одну панель':'Готово к отправке'));
 $('note').classList.toggle('warn',!!s.note&&!s.note.endsWith('сохранена')||s.vendor);
 put('summary',s.name+'   /   '+s.format+'   ·   '+Math.round(s.bytes/1024)+' КиБ');
 put('timing','Опрос '+fmt(s.sampleUs/1000,' мс',1)+'   ·   Кадр '+fmt((s.stream?.fps?s.stream.encode_us:s.us)/1000,' мс',1)+'   ·   USB '+fmt(s.transfer,' мс')+'   ·   Отправлено '+s.sent);
}
window.refresh=async()=>{
 if(busy){again=true;return}
 busy=true;
 try{const r=await fetch('/state',{cache:'no-store'});update(await r.json())}
 catch(e){put('note','Нет связи с приложением.');console.error(e)}
 finally{busy=false;if(again){again=false;window.refresh()}}
};
$('large').onclose=()=>{$('bigFrame').removeAttribute('src');syncMotion(true)};
$('zoom').onclick=e=>{if(clipTab&&clip&&e.target.closest('#bezel'))return;if(!playing&&!editing)$('bigFrame').src='/frame?seq='+view.seq;$('large').showModal();syncMotion(true)};
$('close').onclick=()=>$('large').close();
$('large').onclick=e=>{if(e.target===$('large'))$('large').close()};
all('[data-id]').forEach(el=>el.onclick=()=>view.compact?post('scene',{id:Number(el.dataset.id)}):post('favorite',{position:Number(el.dataset.id)}));
$('rate').onchange=e=>post('rate',{ms:+e.target.value});
$('brightness').oninput=e=>$('level').textContent=e.target.value+'%';
$('brightness').onchange=e=>post('brightness',{value:+e.target.value});
$('startup').onchange=e=>post('startup',{enabled:e.target.checked});
$('reconnect').onclick=()=>post('reconnect');
$('scan').onclick=()=>post('scan');
$('orientation').onchange=e=>post('orientation',{landscape:e.target.value==='landscape'});
$('black').onclick=()=>post('black',{enabled:!view.black});
$('flip').onclick=()=>post('flip');
$('eco').onclick=()=>post('minimize');
let galleryTicket=0,pickVersion=0,awaitingFile=false;
const desktopGallery=new ThemeGallery({
 action:'Выбрать тему',
 hint:'Выберите тему и нажмите «★ В избранное».',
 blocked:()=>view.live?'Остановите вывод на панели, чтобы сменить тему или открыть файл.':view.pending?'Идёт обмен с панелью.':'',
 pick(){
  pickVersion=view.picked?.[0]||0;awaitingFile=true;
  desktopGallery.setBusy(true,'Откройте файл .cjtheme…');post('import')
 },
 apply(card,side){
  if(view.live||view.pending)throw Error('Сначала остановите вывод');
  post('useTheme',{id:card.id,landscape:side==='landscape'})
 },
 close(){galleryTicket++;awaitingFile=false;post('confirming',{enabled:false})}
});
async function galleryData(full){
 const r=await fetch(full?'/gallery?full':'/gallery',{cache:'no-store'});
 const list=await r.json();if(list.error)throw Error(list.error);
 return list
}
async function showThemes(full,id){
 const ticket=++galleryTicket;
 try{
  const {cards,skipped}=await galleryData(full);
  if(!desktopGallery.dialog.open||ticket!==galleryTicket)return;
  const selected=id??(view.scene<4?view.scene:cards.find(c=>c.name===view.name)?.id);
  desktopGallery.show(cards,selected);
  if(skipped&&!desktopGallery.options.blocked())desktopGallery.message('Пропущено файлов: '+skipped+'. Можно открыть отдельный файл вручную.')
 }catch(err){
  if(ticket===galleryTicket){desktopGallery.setBusy(false);desktopGallery.message(err.message,true)}
 }
}
function syncGallery(s){
 if(!desktopGallery.dialog.open)return;
 desktopGallery.buttons();
 if(!awaitingFile||!s.picked||s.picked[0]===pickVersion)return;
 awaitingFile=false;
 const [,id,error]=s.picked;
 if(id==null){
  desktopGallery.setBusy(false);
  desktopGallery.message(error||'Выбор файла отменён',!!error)
 }else showThemes(false,id)
}
$('load').onclick=()=>{
 post('confirming',{enabled:true});
 desktopGallery.open(view.w>view.h?'landscape':'portrait');showThemes(true)
};
const builtins=new Map();
const favoriteCards=s=>sceneTitles.map((name,i)=>{
 const f=s.compact?null:s.favorites?.[i];
 if(f&&f.builtin==null)return f;
 const id=f?.builtin??i;
 return {...builtins.get(id),name:sceneTitles[id],builtin:id}
});
const previewOf=card=>card.images?.landscape||card.images?.portrait;
let favoriteSignature='';
function syncFavorites(s){
 const cards=favoriteCards(s);
 const active=s.compact||!s.favorites?s.scene:s.activeFavorite;
 const signature=JSON.stringify([cards,active,s.pending,s.waiting,s.pinEvent?.[0]]);
 if(signature===favoriteSignature)return;
 favoriteSignature=signature;
 all('.themes [data-id]').forEach((el,i)=>{
  const card=cards[i],src=previewOf(card);
  el.classList.toggle('active',i===active);
  el.setAttribute('aria-pressed',String(i===active));
  el.disabled=!!(s.pending||s.waiting||card.missing);
  el.title=card.name+' · '+(card.missing?'Откройте галерею для замены':'Выбрать тему');
  const label=document.createElement('span'),sub=document.createElement('small');
  label.className='favoriteLabel';
  sub.textContent=(card.video?'Видео':card.builtin!=null?'Встроенная':'Из файла');
  label.append(card.name,sub);
  el.querySelector('span').replaceWith(label);
  const art=el.querySelector('.art');
  if(!src)art.replaceChildren();
  else if(art.firstChild?.getAttribute('src')!==src){
   const img=new Image();img.alt='';img.src=src;art.replaceChildren(img)
  }
 });
}
galleryData(false).then(({cards})=>{
 for(const card of cards.filter(c=>c.id<4))builtins.set(card.id,card);
 syncFavorites(view)
}).catch(()=>{});
const pinButton=document.createElement('button');
pinButton.id='pinTheme';pinButton.textContent='★ В избранное';
$('cancelTheme').before(pinButton);
let pinPending=null;
new MutationObserver(()=>pinStatus(view)).observe($('applyTheme'),{attributes:true,attributeFilter:['disabled']});
function pinStatus(s){
 if(pinPending!==null&&s.pinEvent&&s.pinEvent[0]!==pinPending){
  pinPending=null;
  if(desktopGallery.dialog.open){
   desktopGallery.setBusy(false);
   desktopGallery.message(s.pinEvent[1]||'Избранное сохранено. Выберите ещё тему или включите автосмену.',!!s.pinEvent[1])
  }
 }
 pinButton.disabled=$('applyTheme').disabled||pinPending!==null
}
pinButton.onclick=()=>{
 const card=desktopGallery.card;
 if(!card||pinButton.disabled||$('applyTheme').disabled||view.live||view.pending)return;
 put('pinTitle','Куда поставить «'+card.name+'»?');
 $('pinPlaces').replaceChildren(...favoriteCards(view).map((old,i)=>{
  const b=document.createElement('button'),title=document.createElement('span');
  b.type='button';title.textContent=(i+1)+' · '+old.name;b.title=title.textContent;
  const src=previewOf(old);
  if(src){const img=new Image();img.src=src;img.alt='';b.append(img)}
  b.append(title);
  b.onclick=()=>{
   if(pinPending!==null)return;
   pinPending=view.pinEvent?.[0]||0;
   $('pinDialog').close();
   desktopGallery.setBusy(true,'Сохраняю избранное…');
   pinButton.disabled=true;
   post('pin',{position:i,id:card.id})
  };
  return b
 }));
 $('pinDialog').showModal()
};
$('export').onclick=()=>post('export');
function ask(cmd){
 const approved=view.scene;post('confirming',{enabled:true});
 const modal=$('confirm');modal.returnValue='';
 $('question').textContent=cmd==='once'?'Отправить один кадр?':'Включить вывод по USB?';
 $('explain').textContent=(view.compact?'3,5″ Rev A · COM. ':'')+'Тема «'+view.name+'», яркость '+view.brightness+'%, поворот '+$('angle').textContent+'. Изображение на панели изменится. '+(cmd==='once'?'После ответа USB освободится.':'Для завершения нажмите «Остановить».');
 if(cmd==='start'&&videoOptions(view).mode!=='still'){
   $('explain').textContent+=' Видео H.264 до '+videoOptions(view).fps+' кадр/с. При сбое Display вернётся к передаче кадров.';
 }
 modal.onclose=()=>{post('confirming',{enabled:false});if(modal.returnValue==='send'&&view.scene===approved){
   sending=true;$('start').disabled=true;$('once').disabled=true;post(cmd);
   setTimeout(()=>{sending=false;window.refresh()},1000);
 }};
 modal.showModal();
}
$('once').onclick=()=>ask('once');
$('start').onclick=()=>view.live?post('stop'):ask('start');


// A single request at a time. Dropping the WebView releases the preview process.
let editing=false,playing=false,previousPlay=false,motionToken=0,motionTimer,frameCounter=0;
let layout=null,loaded=null,selection=0,editKey='',savedRevision=-1,unsaved=false,saving=false;
const effectName={theme:'Из темы',contour:'Контур',aurora:'Сияние',movie:'MP4',bundle:'Видео из темы'};
const motionActive=()=>playing&&tab==='screen'&&!view.compact&&!document.hidden;
function syncMotion(force=false){
 const token=++motionToken;
 clearTimeout(motionTimer);
 const enabled=motionActive();
 $('motion').setAttribute('aria-pressed',String(enabled));
 put('motion',enabled?'Ⅱ Пауза':'▶ Анимация');
 $('motionLabel').classList.remove('warn');
 put('motionLabel',clip?'Видеофон':effectName[view.video?.background||'theme']);
 if(view.compact||tab!=='screen'||document.hidden)return;
 if(!enabled&&(!editing||!force)){
   if(!editing&&view.seq){$('frame').src='/preview?seq='+view.seq;if($('large').open)$('bigFrame').src='/frame?seq='+view.seq}
   return
 }
 const next=()=>{
   if(token!==motionToken)return;
   const full=$('large').open;
   const frame=full?$('bigFrame'):$('frame'),start=performance.now();
   frame.onload=()=>{
      if(token!==motionToken||!enabled)return;
      motionTimer=setTimeout(next,Math.max(1,1000/(view.video?.fps||30)-(performance.now()-start)));
   };
   frame.onerror=()=>{
     if(token!==motionToken)return;
     frame.onerror=null;frame.onload=null;playing=false;syncMotion();
     frame.src=(full?'/frame':'/preview')+'?seq='+view.seq;
     put('motionLabel','Ошибка просмотра');$('motionLabel').classList.add('warn')
   };
   frame.src='/motion?full='+Number(full)+'&i='+(++frameCounter)
 };
 next()
}
$('motion').onclick=()=>{playing=!playing;syncMotion()};
document.addEventListener('visibilitychange',()=>syncMotion(true));
const sceneTitles=['Магма','Север','Пульсар','Телеметрия'];
const cycleDefaults={enabled:false,scenes:[0,1,2,3],seconds:60};
const galleryCycle=document.createElement('button');
galleryCycle.id='galleryCycle';
$('pickTheme').before(galleryCycle);
put('cancelTheme','Закрыть');
function cycleSelection(){
 return all('#rotation input:checked').map(i=>+i.value)
}
function validateCycle(){
 const count=cycleSelection().length;
 const error=count<2?'Отметьте хотя бы две темы.':!$('seconds').validity.valid?'Введите целое число от 5 до 3600 секунд.':'';
 put('cycleCount','Выбрано '+count+' из 4');
 $('cycleApply').disabled=!!error;
 $('cycleNote').classList.toggle('warn',!!error);
 put('cycleNote',error||(view.compact?'Для панели 3,5″ используются встроенные темы.':'Замена карточки через «Галерея» → «★ В избранное». В редакторе таймер на паузе.'));
}
$('cycleDialog').oninput=validateCycle;
$('cycle').onclick=galleryCycle.onclick=()=>{
 const c=view.cycle||cycleDefaults;
 $('seconds').value=c.seconds;$('cycleEnabled').checked=c.enabled;
 $('rotation').replaceChildren(...favoriteCards(view).map(({name},i)=>{
    const row=document.createElement('label'),check=document.createElement('input');
    check.type='checkbox';check.checked=c.scenes.includes(i);check.value=i;
    const image=document.querySelector('[data-id="'+i+'"] .art img');
    if(image)row.append(image.cloneNode());
    const title=document.createElement('span');title.className='favoriteName';title.textContent=(i+1)+' · '+name;row.title=name;
    row.append(check,title);return row
 }));
 put('cycleApply',desktopGallery.dialog.open?'Сохранить и закрыть галерею':'Сохранить');
 validateCycle();
 $('cycleDialog').dataset.origin=desktopGallery.dialog.open?'gallery':'panel';
 if(!desktopGallery.dialog.open)post('confirming',{enabled:true});
 $('cycleDialog').showModal()
};
$('cycleDialog').onclose=()=>{
 if($('cycleDialog').dataset.origin==='panel')post('confirming',{enabled:false})
};
$('cycleApply').onclick=()=>{
 validateCycle();
 if($('cycleApply').disabled)return;
 post('cycle',{cycle:{enabled:$('cycleEnabled').checked,seconds:+$('seconds').value,scenes:cycleSelection()}});
 $('cycleDialog').close();
 if(desktopGallery.dialog.open)desktopGallery.dialog.close()
};
function editorMode(on){
 editing=on;editKey='';layout=null;unsaved=false;saving=false;
 clearTimeout(clipTimer);clip=null;clipId=0;clipEvent=0;clipBusy=false;clipPanel(false);showCrop();
 put('clipMessage','');
 $('screen').classList.toggle('editing',on);
 all('.layerStack,.inspector').forEach(el=>el.hidden=!on);
 $('studio').setAttribute('aria-pressed',String(on));
 document.querySelector('[data-tab=screen]').classList.toggle('selected',!on);
 post('editing',{enabled:on});
 $('outline').hidden=true;
 if(on){previousPlay=playing;playing=true;put('dirtyLabel','Загрузка слоёв')}
 else{playing=previousPlay;lastFrame=0}
 syncMotion(true)
}
function leaveEditor(next){
 const finish=()=>{editorMode(false);next()};
 if(saving||clipBusy)return;
 if(!unsaved&&!clip){finish();return}
 $('discard').onclose=()=>{if($('discard').returnValue==='leave')finish()};
 $('discard').returnValue='';$('discard').showModal()
}
$('studio').onclick=()=>{
 if(editing){leaveEditor(()=>{});return}
 selectTab('screen');editorMode(true)
};
function syncStudio(s){
 put('signalState',editing?'РЕДАКТОР':s.waiting?'ПАУЗА':s.live?'USB LIVE':'ОБЗОР');
 $('studio').disabled=!!(s.compact||s.pending);
 $('studio').title=s.compact?'Редактор доступен на панели 8,8″':'Редактор темы';
 $('motion').hidden=!!s.compact;$('motionLabel').hidden=!!s.compact;
 if(s.compact&&playing){playing=false;syncMotion()}
 const cycle=s.cycle||cycleDefaults;
 $('cycle').classList.toggle('active',cycle.enabled);
 const label=!cycle.enabled?'Автосмена':'Автосмена · '+cycle.scenes.length;
 put('cycle',label);
 text(galleryCycle,label);
 galleryCycle.title=$('cycle').title=cycle.enabled?'Каждые '+cycle.seconds+' с':'Настроить смену избранных тем';
 if(!playing&&!editing&&!$('motionLabel').classList.contains('warn'))put('motionLabel',effectName[s.video?.background||'theme']);
 const state=s.editor;
 if(!editing||!state)return;
 syncClip(state);
 if(state.key!==editKey||state.revision!==savedRevision){
    const same=state.key===editKey;
    editKey=state.key;savedRevision=state.revision;
    loaded=structuredClone(state.design||state.base);layout=structuredClone(loaded);
    selection=same?Math.min(selection,layout.layers.length-1):layout.layers.length-1;
    unsaved=false;saving=false;drawEditor();
    syncMotion(true)
 }else if(saving&&/Не удалось|Проверьте/.test(s.note)){saving=false;updateDirty()}
}
const sensors={TIME:'Время',DATE:'Дата',DAY:'День недели',CPULOAD:'Загрузка CPU',GPULOAD:'Загрузка GPU',RAMLOAD:'ОЗУ',GPURAMLOAD:'Видеопамять',GPUTEMP:'Температура GPU',GPUPWR:'Мощность GPU',GPUCLOCK:'Частота GPU',GPUFAN:'Вентилятор GPU',RAM_GB:'Занято ОЗУ',GPURAM:'Занято VRAM',DOWNDSPEED:'Приём',UPSPEED:'Передача',CPUMODEL:'Процессор',GPUMODEL:'Видеокарта'};
for(let i=0;i<8;i++){sensors['SLOT_'+i]='Датчик '+(i+1);sensors['CAP_'+i]='Подпись '+(i+1)}
const kindNames={graphic:'Графика',text:'Текст',chart:'График',ring:'Кольцо',bar:'Полоса'};
const hex=c=>'#'+c.map(n=>n.toString(16).padStart(2,'0')).join('');
const rgb=s=>s.slice(1).match(/../g).map(x=>parseInt(x,16));
const typeOfLayer=l=>Object.keys(l.widget.kind)[0];
const currentLayer=()=>layout?.layers[selection];
const labelFor=l=>({image:'Картинка',line:'Линия',box:'Прямоугольник',frame:'Рамка',ellipse:'Эллипс'})[l.widget.kind.graphic?.shape]||l.caption||sensors[l.widget.sensor]||l.widget.sensor;
function drawStack(){
 const list=$('layerList'),scroll=list.scrollTop;
 put('layerCount',layout.layers.length);
 list.replaceChildren(...layout.layers.map((l,i)=>{
   const row=document.createElement('div'),select=document.createElement('button'),show=document.createElement('input');
   row.classList.toggle('current',i===selection);row.classList.toggle('muted',!l.opacity);
   row.style.setProperty('--tone',hex(l.widget.color));
   const hint=document.createElement('small');text(hint,kindNames[typeOfLayer(l)]+' · '+l.opacity+'%');
   select.append(labelFor(l),hint);select.title=l.widget.sensor;
   select.onclick=()=>{selection=i;drawEditor()};
   show.type='checkbox';show.checked=l.opacity>0;show.setAttribute('aria-label','Показать '+labelFor(l));
   show.onchange=()=>{l.opacity=show.checked?100:0;selection=i;changed();drawEditor()};
   row.append(select,show);return row
 }).reverse());
 list.scrollTop=scroll;
 $('above').disabled=selection<0||selection>=layout.layers.length-1;
 $('below').disabled=selection<=0;
 $('addLayer').disabled=layout.layers.length>=100;
 $('copyLayer').disabled=$('addLayer').disabled||selection<0;
 $('removeLayer').disabled=selection<0
}
function updateDirty(){
 unsaved=JSON.stringify(loaded)!==JSON.stringify(layout);
 put('dirtyLabel',saving?'Сохранение':unsaved?'Черновик · только в окне':'Слои сохранены');
 $('dirtyLabel').classList.toggle('changed',unsaved);
 put('saveDesign',clip?'К видеофону':'Применить');
 $('saveDesign').disabled=(!unsaved&&!clip)||saving;
 $('revert').disabled=!unsaved||saving;
 document.querySelector('.inspector .fields').inert=saving;
 document.querySelector('.layerStack').inert=saving;
 $('restore').disabled=saving
}
function changed(){
 outline();updateDirty();post('draft',{design:layout});
 if(!playing)setTimeout(()=>{if(editing&&!playing)syncMotion(true)},45)
}
function drawEditor(){
 if(!layout)return;
 drawStack();updateDirty();
 $('bgAlpha').value=layout.background;put('bgValue',layout.background+'%');
 const l=currentLayer();document.querySelector('.inspector .fields').hidden=!l;outline();
 put('propertyTitle',l?kindNames[typeOfLayer(l)]:'Нет слоёв');
 if(!l)return;
 const w=l.widget,kind=typeOfLayer(l),props=w.kind[kind];
 all('[data-for]').forEach(label=>label.hidden=!label.dataset.for.split(' ').includes(kind));
 $('source').closest('label').hidden=kind==='graphic';
 $('color').closest('label').hidden=props.shape==='image';
 $('font').querySelector('[value=custom]').disabled=![layout,loaded].some(d=>d?.layers.some(row=>row.font==='custom'));
 const options={...sensors};if(kind==='text')options.TEXT='Своя надпись';if(!options[w.sensor])options[w.sensor]=w.sensor;
 if(kind!=='text')for(const id of Object.keys(options))if(id!==w.sensor&&/^(CAP_|TIME|DAY|DATE|CPUMODEL|GPUMODEL)/.test(id))delete options[id];
 $('source').replaceChildren(...Object.entries(options).map(([id,label])=>new Option(label,id)));
 $('captionRow').hidden=l.caption==null;$('caption').value=l.caption||'';
 const values={source:l.caption!=null?'TEXT':w.sensor,posX:w.x,posY:w.y,alpha:l.opacity,color:hex(w.color),font:l.font,plot:l.plot,span:l.span,weight:l.weight,...props};
 if(props.track)values.track=hex(props.track);
 for(const [id,value] of Object.entries(values))if($(id))$(id).value=typeof value==='boolean'?Number(value):value;
 put('alphaValue',l.opacity+'%');limits()
}
function limits(){
 const l=currentLayer(),w=l.widget,k=w.kind[typeOfLayer(l)],r=k.radius||0;
 const bound=(id,min,max)=>{$(id).min=min;$(id).max=Math.max(min,max)};
 bound('posX',r,view.w-(k.width||r||1));bound('posY',r,view.h-(k.height||r||1));
 bound('width',1,view.w-w.x);bound('height',1,view.h-w.y);
 bound('radius',2,Math.min(240,w.x,w.y,view.w-w.x,view.h-w.y));bound('thickness',1,r-1)
}
function editField(input){
 const l=currentLayer();if(!l)return;
 const w=l.widget,k=w.kind[typeOfLayer(l)],id=input.id;
 let v=input.value;
 if(input.type==='number'){
  v=Math.max(+input.min,Math.min(+input.max,Math.round(+v||0)));input.value=v
 }
 if(id==='source'){
  w.sensor=v;
  if(v==='TEXT')l.caption=l.caption??'Надпись';else delete l.caption;
  $('captionRow').hidden=v!=='TEXT';$('caption').value=l.caption||''
 }else if(id==='caption'){l.caption=v;drawStack()}
 else if(id==='color')w.color=rgb(v);
 else if(id==='track')k.track=rgb(v);
 else if(id==='alpha'){l.opacity=+v;put('alphaValue',v+'%')}
 else if(id==='posX'||id==='posY')w[id==='posX'?'x':'y']=v;
 else if(id==='font'||id==='plot')l[id]=v;
 else if(id==='span'||id==='weight')l[id]=+v;
 else if(id==='reverse'||id==='unit')k[id]=v==='1';
 else k[id]=+v;
 if(k.thickness>=k.radius){k.thickness=k.radius-1;$('thickness').value=k.thickness}
 limits();if(['alpha','source','color'].includes(id))drawStack();changed()
}
all('.inspector input,.inspector select').forEach(input=>{
 const action=()=>editField(input);
 if(input.type==='range'||input.type==='color')input.oninput=action;
 else input.onchange=action
});
$('bgAlpha').oninput=e=>{if(layout){layout.background=+e.target.value;put('bgValue',layout.background+'%');changed()}};
function mutate(change){
 if(!layout||saving)return;
 change(layout.layers);drawEditor();changed();
 document.querySelector('#layerList .current')?.scrollIntoView({block:'nearest'})
}
for(const [id,delta] of [['above',1],['below',-1]])$(id).onclick=()=>mutate(layers=>{
 const [item]=layers.splice(selection,1);selection+=delta;layers.splice(selection,0,item)
});
$('copyLayer').onclick=()=>mutate(layers=>{const copy=structuredClone(currentLayer());layers.splice(++selection,0,copy)});
$('removeLayer').onclick=()=>mutate(layers=>{layers.splice(selection,1);selection=Math.min(selection,layers.length-1)});
$('addLayer').onclick=()=>$('newLayer').showModal();
$('insertLayer').onclick=()=>mutate(layers=>{
 const kind=$('kind').value,track=[26,43,59];
 const props={text:{size:52,align:1,unit:true,max_width:400},chart:{width:320,height:100},bar:{width:320,height:18,track,reverse:false},ring:{radius:95,thickness:9,segments:32,track}}[kind];
 const x=view.w/2-(props.width||0)/2,y=view.h/2-(props.height||0)/2;
 layers.push({widget:{sensor:'CPULOAD',x,y,color:[41,227,255],kind:{[kind]:props}},opacity:100,font:'russo',plot:'line',weight:3,span:60});
 selection=layers.length-1
});
$('restore').onclick=()=>mutate(()=>{layout=structuredClone(view.editor.base);selection=layout.layers.length-1});
$('revert').onclick=()=>mutate(()=>{layout=structuredClone(loaded);selection=layout.layers.length-1});
$('saveDesign').onclick=()=>{if(clip){clipPanel(true);return}saving=true;updateDirty();post('saveDesign',{key:editKey,design:layout})};
// The native worker owns video paths. This draft never changes the USB stream.
let clip=null,clipId=0,clipEvent=0,clipBusy=false,clipTab=false,clipPan=null,clipTimer;
const fitHints={cover:'Заполняет весь экран, обрезая края.',contain:'Весь кадр с чёрными полями.',blur:'Весь кадр на размытой копии видео.',stretch:'Заполняет экран с изменением пропорций.'};
function clipPanel(on){
 clipTab=on;
 $('screen').classList.toggle('clipping',on);
 $('clipTab').setAttribute('aria-pressed',String(on));
 $('layersTab').setAttribute('aria-pressed',String(!on));
 for(const id of ['clipSource','clipControls','clipActions'])$(id).hidden=!on;
 if(layout)outline();
 clipButtons()
}
let resumeClip=false;
function clipError(){
 if(!clip)return '';
 const {start,end,speed}=clip.edit;
 if(!$('clipStart').value||!$('clipEnd').value||start<0||end>clip.info.duration||end-start<100)return 'Проверьте границы. Минимум 0,1 с.';
 return end-start>180000*speed?'Сократите результат до 180 с.':''
}
function clipButtons(){
 const locked=!!(view.live||view.pending||clipBusy||saving||!layout),error=clipError();
 $('clipStop').hidden=!view.live;
 $('clipOpen').disabled=locked;
 $('clipReset').disabled=locked||!clip;
 $('clipFields').disabled=locked||!clip;
 $('clipMeta').hidden=!clip;
 $('clipMeta').inert=locked;
 $('layersTab').disabled=clipBusy;
 $('clipButtons').hidden=clipBusy;
 $('clipCancel').hidden=!clipBusy;
 $('eco').disabled=clipBusy;
 $('clipProgress').hidden=!clipBusy;
 all('[data-clip]').forEach(b=>b.disabled=locked||!!error||(!clip&&b.dataset.clip!=='theme'));
 put('clipIntro',view.live?'Остановите вывод перед заменой фона.':clip?'Выберите другой MP4 для замены.':'Откройте MP4 с кодеком H.264. Размер подстроится под панель.');
 put('clipLength',error||(!clip?'':'Итог · '+fmt((clip.edit.end-clip.edit.start)/clip.edit.speed/1000,' с',2)+' · '+videoOptions(view).fps+' кадр/с'));
 $('clipLength').classList.toggle('invalid',!!error);
 $('screen').classList.toggle('panning',clipTab&&!!clip&&!locked);
}
function showCrop(){
 const e=clip?.edit;
 all('[data-fit]').forEach(b=>b.setAttribute('aria-pressed',String(b.dataset.fit===(e?.fit||'cover'))));
 put('fitText',fitHints[e?.fit||'cover']);
 $('clipTurn').value=e?.turn||0;
 $('clipZoom').value=Math.round(100*(e?.zoom||1));
 $('clipLight').value=e?.brightness??100;
 put('zoomValue',$('clipZoom').value+'%');put('lightValue',$('clipLight').value+'%');
 clipButtons()
}
function previewCrop(){
 showCrop();clearTimeout(clipTimer);
 if(clipError())return;
 clipTimer=setTimeout(()=>{
   if(!editing||clipBusy)return;
   post('clipPreview',{edit:clip?.edit||null});
   if(!playing)syncMotion(true)
 },32)
}
function centerCrop(){Object.assign(clip.edit,{x:0,y:0,zoom:1})}
function syncClip(state){
 const [id,message]=state.event||[0,''];
 if(id!==clipEvent){
   clipEvent=id;
   put('clipMessage',message);
   if(state.clip&&clipId!==state.clip.id){
    clipId=state.clip.id;
    const {info,name}=state.clip;
    clip={info,edit:{fit:'cover',turn:info.turn,zoom:1,x:0,y:0,start:0,end:Math.min(info.duration,180000),speed:1,brightness:100}};
    put('clipFile',name);put('clipSize',info.width+' × '+info.height+' · '+fmt(info.duration/1000,' с',2));
    $('clipStart').value=0;$('clipEnd').value=clip.edit.end/1000;
    $('clipStart').max=$('clipEnd').max=info.duration/1000;$('clipSpeed').value=1;
    post('clipPreview',{edit:clip.edit});
    playing=true;syncMotion(true);showCrop();
    put('clipMessage',info.duration>180000?'Выбраны первые 180 с. Измените границы слева.':'«Применить» откроет копию темы с новым фоном.')
   }else if(!state.clip&&clip){
    clip=null;clipId=0;showCrop();playing=true;syncMotion(true)
   }
 }
 const active=state.progress!=null;
 if(active!==clipBusy){
   clipBusy=active;$('motion').disabled=active;
   if(active){resumeClip=playing;playing=false;syncMotion()}
   else if(resumeClip){playing=true;syncMotion(true)}
 }
 if(clipBusy){
   $('clipProgress').value=state.progress;
   put('clipMessage','Обработка видео · '+state.progress+'%')
 }
 if(clipTab)clipButtons()
}
$('layersTab').onclick=()=>{clipPanel(false);updateDirty()};
$('clipTab').onclick=()=>clipPanel(true);
$('clipStop').onclick=()=>{if(view.live)post('stop')};
$('clipOpen').onclick=()=>{put('clipMessage','Выберите файл MP4…');post('clipPick')};
$('clipCancel').onclick=()=>post('clipCancel');
$('clipClear').onclick=()=>{clip=null;put('clipMessage','Новый ролик убран');previewCrop()};
$('clipReset').onclick=()=>{
 centerCrop();Object.assign(clip.edit,{turn:clip.info.turn,fit:'cover',brightness:100});previewCrop()
};
all('[data-fit]').forEach(b=>b.onclick=()=>{clip.edit.fit=b.dataset.fit;centerCrop();previewCrop()});
for(const id of ['clipStart','clipEnd','clipSpeed','clipLight','clipTurn','clipZoom']){
 $(id).oninput=()=>{
   if(!clip)return;
   if(id==='clipTurn')centerCrop();
   Object.assign(clip.edit,{start:Math.round(1000*$('clipStart').value),end:Math.round(1000*$('clipEnd').value),
      speed:+$('clipSpeed').value,brightness:+$('clipLight').value,turn:+$('clipTurn').value});
   if(id==='clipZoom')clip.edit.zoom=+$('clipZoom').value/100;
   previewCrop()
 }
}
all('[data-clip]').forEach(b=>b.onclick=()=>{
 if(!layout||clipError()||clipBusy)return;
 clearTimeout(clipTimer);
 if(clip)post('clipPreview',{edit:clip.edit});
 put('clipMessage','Подготовка…');
 post('clipSave',{key:editKey,design:layout,edit:clip?.edit||null,action:b.dataset.clip})
});
$('bezel').addEventListener('wheel',e=>{
 if(!$('screen').classList.contains('panning'))return;
 e.preventDefault();clip.edit.zoom=Math.min(4,Math.max(1,clip.edit.zoom-Math.sign(e.deltaY)*0.1));previewCrop()
},{passive:false});
$('bezel').onpointerdown=e=>{
 if(e.button!==0||!$('screen').classList.contains('panning'))return;
 const {info,edit}=clip,rect=$('bezel').getBoundingClientRect();
 const [w,h]=edit.turn%2?[info.height,info.width]:[info.width,info.height];
 const s=edit.fit==='cover'?Math.max(view.w/w,view.h/h):Math.min(view.w/w,view.h/h);
 const range=(dim,src,px)=>Math.abs(dim-(edit.fit==='stretch'?dim:src*s)*edit.zoom)*px/dim/2;
 clipPan={x:edit.x,y:edit.y,sx:e.clientX,sy:e.clientY,dx:range(view.w,w,rect.width),dy:range(view.h,h,rect.height)};
 e.currentTarget.setPointerCapture(e.pointerId);e.preventDefault()
};
$('bezel').onpointermove=e=>{
 if(!clipPan||!clip||!e.currentTarget.hasPointerCapture(e.pointerId))return;
 const d=clipPan,sign=view.flip?-1:1;
 const move=(v,delta,range)=>range<0.5?0:Math.min(1,Math.max(-1,v+sign*delta/range));
 clip.edit.x=move(d.x,e.clientX-d.sx,d.dx);clip.edit.y=move(d.y,e.clientY-d.sy,d.dy);
 previewCrop()
};
$('bezel').onlostpointercapture=()=>{clipPan=null};
showCrop();
window.refresh();

function outline(){
 const el=$('outline'),l=currentLayer();
 el.hidden=!editing||clipTab||!l||!l.opacity;
 if(el.hidden)return;
 const w=l.widget,k=w.kind[typeOfLayer(l)];
 let x=w.x,y=w.y,width=k.width,height=k.height;
 if(k.radius){width=height=2*k.radius;x-=k.radius;y-=k.radius}
 if(k.size){
  width=Math.min(k.max_width||view.w,k.size*(l.caption?l.caption.length*.63:({TIME:4.7,DATE:6,DAY:6.5}[w.sensor]||3.3)));
  height=k.size*1.04;x-=width*k.align/2;y-=k.size*.84
 }
 width=Math.min(view.w,Math.max(14,width));height=Math.min(view.h,Math.max(14,height));
 x=Math.max(0,Math.min(view.w-width,x));y=Math.max(0,Math.min(view.h-height,y));
 if(view.flip){x=view.w-x-width;y=view.h-y-height}
 Object.assign(el.style,{left:100*x/view.w+'%',top:100*y/view.h+'%',width:100*width/view.w+'%',height:100*height/view.h+'%'})
}
let drag=null;
$('outline').onclick=e=>e.stopPropagation();
$('outline').onpointerdown=e=>{
 if(saving||e.button!==0||!currentLayer())return;
 const w=currentLayer().widget;
 drag={w,x:w.x,y:w.y,startX:e.clientX,startY:e.clientY,rect:$('bezel').getBoundingClientRect()};
 e.currentTarget.setPointerCapture(e.pointerId);e.preventDefault()
};
$('outline').onpointermove=e=>{
 if(!drag||!e.currentTarget.hasPointerCapture(e.pointerId))return;
 const scale=view.flip?-1:1;
 const move=(id,v)=>Math.min(+$(id).max,Math.max(+$(id).min,Math.round(v)));
 $('posX').value=drag.w.x=move('posX',drag.x+scale*(e.clientX-drag.startX)*view.w/drag.rect.width);
 $('posY').value=drag.w.y=move('posY',drag.y+scale*(e.clientY-drag.startY)*view.h/drag.rect.height);
 limits();changed()
};
$('outline').onlostpointercapture=()=>{drag=null};
