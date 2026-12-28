'use strict';
const $=id=>document.getElementById(id);
const all=s=>Array.from(document.querySelectorAll(s));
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
all('.art').forEach((el,k)=>{
 let s='<svg viewBox="0 0 124 55" preserveAspectRatio="none" fill="none">';
 if(k===1){
  for(let i=0;i<26;i++){
   const h=Math.round(3+8*Math.sin(i/4)**2+15*Math.cos(i/3)**6);
   for(let j=0;j<h;j+=3)s+='<rect x="'+(4+i*4.5)+'" y="'+(46-j)+'" width="3" height="2" fill="currentColor" opacity="'+(.25+j/30)+'"/>';
  }
 }else{
  for(let j=0;j<21;j++){
   let d='M';
   for(let x=0;x<=126;x+=2){
    let u=j/20, y=19+j*1.52+(11*Math.sin(x/(10+k*1.6)+u*3+k)+5*Math.cos(x/6+k*2)+4*Math.sin(x/4+u*2))*(1-u*.77);
    d+=x+' '+y.toFixed(1)+' ';
   }
   s+='<path stroke="currentColor" stroke-opacity="'+(1-j/24)+'" stroke-width=".92" d="'+d+'"/>';
  }
 }
 el.innerHTML=s+'</svg>';
});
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
all('[data-output]').forEach(b=>b.onclick=()=>sendOptions({mode:b.dataset.output}));
all('[data-fps]').forEach(b=>b.onclick=()=>sendOptions({fps:Number(b.dataset.fps)}));
$('encoderChoice').onchange=e=>sendOptions({mode:e.target.value});
$('model').onchange=e=>post('compact',{enabled:e.target.value==='small'});
$('pickMovie').onclick=()=>post('chooseMovie');
$('backdrop').onchange=e=>sendOptions({background:e.target.value,mode:videoOptions(view).mode==='still'?'auto':videoOptions(view).mode});
$('transport').onclick=()=>selectTab('info');
$('showPanel').onclick=()=>selectTab('screen');
function info(s){
 const v=videoOptions(s),stream=s.stream||{},locked=!!(s.pending||s.live);
 const manual=['amd','nvidia','intel'].includes(v.mode);
 $('reconnect').hidden=!s.canReconnect;
 $('deviceChoice').hidden=v.mode==='still';
 $('encoderChoice').disabled=locked||v.mode==='still';
 $('encoderChoice').value=v.mode==='still'?'auto':v.mode;
 const deviceText=manual?$('encoderChoice').selectedOptions[0].textContent:'Авто';
 document.querySelector('[data-output=auto] small').textContent='H.264 · '+deviceText;
 $('model').value=s.compact?'small':'large';
 $('model').disabled=locked||s.scene>=4;
 $('model').title=s.scene>=4?'Для смены панели выберите встроенную тему':'Модель панели';
 $('smallHint').hidden=!s.compact;
 $('videoControls').hidden=!!s.compact;
 $('pickMovie').disabled=$('backdrop').disabled=locked;
 $('backdrop').value=v.background||'theme';
 $('movieOption').disabled=!s.hasMovie;
 put('movieHint',v.mode==='still'?'Движение доступно при выводе H.264. Выбор фона включит видео.':v.background==='movie'?'MP4 воспроизводится по кругу без звука. В окне виден статичный кадр темы.':['aurora','contour'].includes(v.background)?'Анимация видна на панели. В окне остаётся статичный фон.':'MP4 без звука, до 128 МиБ. Размер 480 × 1920 или 1920 × 480.');
 all('[data-output]').forEach(b=>{
   b.disabled=locked;b.setAttribute('aria-pressed',String(b.dataset.output===v.mode||(manual&&b.dataset.output==='auto')));
 });
 all('[data-fps]').forEach(b=>{
   b.disabled=locked||v.mode==='still';b.setAttribute('aria-pressed',String(Number(b.dataset.fps)===v.fps));
 });
 put('method',manual?'При недоступности выбранной видеокарты Display попробует CPU, затем обычные кадры.':v.mode==='still'?'Отправлять изображение при изменении показаний. Подходит для спокойных тем.':v.mode==='auto'?'Сначала проверить видеокарты. Если они не справятся, перейти на CPU, затем на обычные кадры.':'Кодировать на процессоре. При ошибке вернуться к обычным кадрам.');
 put('policy',locked?'Для изменения режима остановите вывод.':'Опрос датчиков настраивается отдельно.');
 put('actualRate',s.live&&!s.waiting&&s.actual?fmt(s.actual,' кадр/с',1):'-');
 put('usbTime',fmt(s.transfer,' мс'));
 list('details',[['Интерфейс',s.compact?'COM · 1A86 / 5722':'WinUSB · 1CBE / 0088'],['Найдено панелей',s.count??'-'],['Яркость',s.brightness+'%'],['Поворот',((s.w>s.h?90:0)+(s.flip?180:0))+'°'],['Разрешение USB',s.compact?s.w+' × '+s.h:'480 × 1920']]);
 list('cost',[['Формат',s.format],['Кодировщик',stream.encoder||'-'],['Выбор',stream.fps?(stream.cached?'Из кэша':'После проверки'):'-'],['Частота потока',stream.fps?stream.fps+' кадр/с':'-'],['Очередь панели',stream.fps?stream.depth:'-'],[s.compact?'Записано кадров':'Подтверждено кадров',s.sent],['Размер кадра',fmt(s.bytes/1024,' КиБ',1)],['Опрос датчиков',fmt(s.sampleUs/1000,' мс',2)],['Интервал опроса',s.ms+' мс'],['Подготовка кадра',fmt((stream.fps?stream.encode_us:s.us)/1000,' мс',2)]]);
 put('diagnosis',s.compact?'Поддерживается USB35INCHIPSV2. Проверяйте изображение на экране.':stream.fallback||'Частота рассчитана по ответам USB. Время отрисовки на самой панели не измеряется.');
}
function selectTab(name){
 if(name===tab)return;
 tab=name;
 all('[data-tab]').forEach(b=>{const on=tab===b.dataset.tab;b.classList.toggle('selected',on);$(b.dataset.tab).hidden=!on});
 post('inspect',{enabled:tab==='sensors'});
 if(view.seq)update(view);
}
all('[data-tab]').forEach(el=>el.onclick=()=>selectTab(el.dataset.tab));
$('edit').onclick=()=>selectTab('sensors');
let lastFrame=0,paintedSample;
function update(s){
 if(!s.seq)return;
 view=s;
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
   $('frame').src='/preview?seq='+s.seq;
   lastFrame=s.seq;
   if($('large').open)$('bigFrame').src='/frame?seq='+s.seq;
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
 $('orientation').disabled=s.scene>=4||s.pending;
 $('orientation').title=s.scene>=4?'У файла темы одна компоновка':'Ориентация для всех встроенных тем';
 $('flip').disabled=s.pending;
 $('black').disabled=s.pending||s.scene>=4||!!(s.stream?.fps&&opts.background&&opts.background!=='theme');
 $('black').title=s.scene>=4?'Только для встроенных тем':'Переключить между фоном темы и чистым чёрным';
 $('black').setAttribute('aria-pressed',String(s.scene<4&&!!s.black));
 $('large').classList.toggle('landscape',landscape&&!s.compact);
 put('angle',((landscape?90:0)+(s.flip?180:0))+'°');
 if(s.scene<4)all('.themes button:not([data-id="3"]) small').forEach(el=>text(el,s.w+' × '+s.h));
 $('rate').value=String(s.ms);
 if(document.activeElement!==$('brightness')){
  $('brightness').value=s.brightness;put('level',s.brightness+'%');
 }
 all('[data-id]').forEach(b=>b.classList.toggle('active',Number(b.dataset.id)===s.scene));
 put('startLabel',live?'Остановить':'Запустить');
 if($('start').classList.contains('stop')!==live||!$('start').firstElementChild.firstChild)$('start').firstElementChild.innerHTML=icon(live?'stop':'play');
 $('start').classList.toggle('stop',live);
 const unavailable=s.vendor||s.count!==1||s.pending;
 $('once').disabled=live||unavailable||sending;
 $('start').disabled=!live&&(unavailable||sending);
 $('load').disabled=live||s.pending||!!s.compact;
 $('apply').disabled=live||s.pending||pendingLayout;
 put('hint',live?'Остановите вывод для настройки':'Сохраняет выбор и открывает предпросмотр');
 put('note',s.note||s.stream?.fallback||(s.waiting?'Ожидание панели':'')||(s.pending?'Ожидание ответа панели':live&&s.busy&&opts.mode!=='still'&&!s.stream?.fps?'Проверка кодировщика':live?'Кадры отправляются по USB':s.vendor?'Закройте TURZX и обновите подключение':
    s.count===null?'Не удалось проверить USB':s.count===0?'Подключите панель для вывода по USB':
    s.count>1?'Оставьте подключённой одну панель':'Готово к отправке'));
 $('note').classList.toggle('warn',!!s.note||s.vendor);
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
$('large').onclose=()=>$('bigFrame').removeAttribute('src');
$('zoom').onclick=()=>{$('bigFrame').src='/frame?seq='+view.seq;$('large').showModal()};
$('close').onclick=()=>$('large').close();
$('large').onclick=e=>{if(e.target===$('large'))$('large').close()};
all('[data-id]').forEach(el=>el.onclick=()=>post('scene',{id:Number(el.dataset.id)}));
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
$('load').onclick=()=>$('file').click();
$('file').onchange=()=>{
 const file=$('file').files[0];$('file').value='';
 if(!file)return;
 if(file.size>6291456||!file.name.toLowerCase().endsWith('.cjtheme')){
  $('note').textContent='Выберите .cjtheme размером до 6 МиБ.';return
 }
 const r=new FileReader();
 r.onload=()=>post('import',{file:r.result.split(',')[1]});
 r.onerror=()=>$('note').textContent='Не удалось прочитать файл.';
 r.readAsDataURL(file);
};
function ask(cmd){
 const modal=$('confirm');modal.returnValue='';
 $('question').textContent=cmd==='once'?'Отправить один кадр?':'Включить вывод по USB?';
 $('explain').textContent=(view.compact?'3,5″ Rev A · COM. ':'')+'Тема «'+view.name+'», яркость '+view.brightness+'%, поворот '+$('angle').textContent+'. Изображение на панели изменится. '+(cmd==='once'?'После ответа USB освободится.':'Для завершения нажмите «Остановить».');
 if(cmd==='start'&&videoOptions(view).mode!=='still'){
   $('explain').textContent+=' Видео H.264 до '+videoOptions(view).fps+' кадр/с. При сбое Display вернётся к передаче кадров.';
 }
 modal.onclose=()=>{if(modal.returnValue==='send'){
   sending=true;$('start').disabled=true;$('once').disabled=true;post(cmd);
   setTimeout(()=>{sending=false;window.refresh()},1000);
 }};
 modal.showModal();
}
$('once').onclick=()=>ask('once');
$('start').onclick=()=>view.live?post('stop'):ask('start');
window.refresh();
